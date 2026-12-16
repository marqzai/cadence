//! Own client for the FilmCraft / EffectCraft Control Protocol (TCP JSON-line),
//! plus unified `EditorAdapter` abstraction and DaVinci Resolve Studio live connector.

pub mod adapter;
pub mod resolve;

pub use adapter::{EditorAdapter, EditorTargetIdentity, PlaceClipRequest, PlacedClip};
pub use resolve::{
    detect_resolve_env, ensure_resolve_bridge_installed, is_resolve_bridge_installed,
    resolve_bridge_alive, resolve_bridge_dir, resolve_scripts_utility_dir, ResolveBatchSyncItem,
    ResolveBatchSyncResult, ResolveEnvironment, ResolveStatus, ResolveStudioAdapter,
    ResolveTransport,
};

use serde::Serialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const TICKS_PER_SECOND: f64 = 254_016_000_000.0;
const MAX_LINE: usize = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("cannot connect to {0} on port {1}: {2}")]
    Connect(&'static str, u16, std::io::Error),
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("request too large ({0} bytes)")]
    TooLarge(usize),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("editor error: {0}")]
    Remote(String),
    #[error("connection closed")]
    Closed,
    #[error("unknown outcome: the command may have been applied; inspect the editor before retrying")]
    OutcomeUnknown,
    #[error("unexpected response: {0}")]
    Unexpected(String),
}

pub type Result<T> = std::result::Result<T, ClientError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Editor {
    FilmCraft,
    EffectCraft,
}

impl Editor {
    pub fn name(self) -> &'static str {
        match self {
            Editor::FilmCraft => "FilmCraft",
            Editor::EffectCraft => "EffectCraft",
        }
    }
    pub fn default_port(self) -> u16 {
        match self {
            Editor::FilmCraft => 9886,
            Editor::EffectCraft => 9877,
        }
    }
    pub fn flatpak_id(self) -> &'static str {
        match self {
            Editor::FilmCraft => "ai.storyteller.filmcraft",
            Editor::EffectCraft => "ai.storyteller.effectcraft",
        }
    }
    pub fn token_env(self) -> &'static str {
        match self {
            Editor::FilmCraft => "FILMCRAFT_CONTROL_TOKEN",
            Editor::EffectCraft => "EFFECTCRAFT_CONTROL_TOKEN",
        }
    }
}

pub fn port_open(port: u16) -> bool {
    ("127.0.0.1", port)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .map(|a| TcpStream::connect_timeout(&a, Duration::from_millis(300)).is_ok())
        .unwrap_or(false)
}

/// 64-char hex token from the OS RNG.
pub fn generate_token() -> std::io::Result<String> {
    use std::io::Read;
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Start the editor Flatpak with its control channel open.
pub fn launch_editor(editor: Editor, port: u16, token: &str) -> std::io::Result<std::process::Child> {
    let sandboxed = std::path::Path::new("/.flatpak-info").exists();
    let mut command = if sandboxed {
        let mut command = Command::new("flatpak-spawn");
        command.args(["--host", "flatpak"]);
        command
    } else {
        Command::new("flatpak")
    };
    command.arg("run")
        .arg(format!("--env={}={}", editor.token_env(), token))
        // let the sandboxed editor read the rendered clips
        .arg(if sandboxed { "--filesystem=~/.local/share/cadence:ro" } else { "--filesystem=xdg-data/cadence:ro" })
        .arg(editor.flatpak_id())
        .arg("--control")
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

#[derive(Clone, Copy, PartialEq)]
enum Auth {
    None,
    PerFrame,
}

pub struct ControlClient {
    editor: Editor,
    reader: BufReader<TcpStream>,
    next_id: u64,
    token: Option<String>,
    auth: Auth,
    usable: bool,
}

impl ControlClient {
    pub fn connect(editor: Editor, port: u16, token: Option<&str>) -> Result<Self> {
        Self::connect_addr(editor, ("127.0.0.1", port), token)
    }

    pub fn connect_addr(editor: Editor, addr: impl ToSocketAddrs, token: Option<&str>) -> Result<Self> {
        let addr = addr.to_socket_addrs()?.next().ok_or_else(|| ClientError::Unexpected("no address".into()))?;
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
            .map_err(|e| ClientError::Connect(editor.name(), addr.port(), e))?;
        stream.set_read_timeout(Some(Duration::from_secs(60)))?;
        stream.set_nodelay(true).ok();
        let token = token.map(str::trim).filter(|t| !t.is_empty()).map(String::from);
        let mut c = Self { editor, reader: BufReader::new(stream), next_id: 1, token, auth: Auth::None, usable: true };
        c.handshake(addr)?;
        Ok(c)
    }

    pub fn editor(&self) -> Editor {
        self.editor
    }

    fn handshake(&mut self, addr: std::net::SocketAddr) -> Result<()> {
        if let Some(token) = self.token.clone() {
            let reconnect = |c: &mut Self| -> Result<()> {
                // legacy servers (e.g. FilmCraft 0.21.1) do not know `auth`: they reject it and close
                // the connection, and expect the token on every frame instead
                let s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
                s.set_read_timeout(Some(Duration::from_secs(60)))?;
                s.set_nodelay(true).ok();
                c.reader = BufReader::new(s);
                c.auth = Auth::PerFrame;
                Ok(())
            };
            match self.raw("auth", json!({ "token": token }), false) {
                Ok(_) => {}
                Err(ClientError::Remote(m)) => {
                    let l = m.to_lowercase();
                    if l.contains("unknown method") || l.contains("already authenticated") {
                    } else {
                        reconnect(self)?;
                    }
                }
                Err(ClientError::Closed) | Err(ClientError::OutcomeUnknown) => reconnect(self)?,
                Err(e) => return Err(e),
            }
        }
        for attempt in 0..80 {
            match self.raw("engine.commands", json!({}), true) {
                Ok(_) => return Ok(()),
                Err(ClientError::Remote(m)) if m.to_lowercase().contains("still starting") && attempt < 79 => {
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(ClientError::Remote(m)) if m.to_lowercase().contains("authentication failed") => return Err(ClientError::Auth(m)),
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }

    fn raw(&mut self, method: &str, params: Value, with_token: bool) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let mut frame = json!({ "id": id, "method": method, "params": params });
        if with_token && self.auth == Auth::PerFrame {
            if let Some(t) = &self.token {
                frame["token"] = json!(t);
            }
        }
        let mut line = serde_json::to_vec(&frame)?;
        if line.len() > MAX_LINE {
            return Err(ClientError::TooLarge(line.len()));
        }
        line.push(b'\n');
        self.reader.get_mut().write_all(&line).map_err(|_| ClientError::OutcomeUnknown)?;
        let mut buf = Vec::new();
        let n = self.reader.by_ref().take((MAX_LINE + 1) as u64).read_until(b'\n', &mut buf).map_err(|_| ClientError::OutcomeUnknown)?;
        if n == 0 {
            return Err(if method == "auth" { ClientError::Closed } else { ClientError::OutcomeUnknown });
        }
        let invalid = || if method == "auth" { ClientError::Unexpected("invalid authentication response".into()) } else { ClientError::OutcomeUnknown };
        if n > MAX_LINE || buf.last() != Some(&b'\n') {
            return Err(invalid());
        }
        let reply: Value = serde_json::from_slice(&buf).map_err(|_| invalid())?;
        // FilmCraft 0.21 rejects unauthenticated frames before copying their request id.
        if method == "auth" && reply.get("id").is_none() && reply["ok"].as_bool() == Some(false) {
            if let Some(message) = reply["error"].as_str().filter(|m| m.to_lowercase().contains("control authentication failed")) {
                return Err(ClientError::Remote(message.to_string()));
            }
        }
        if reply["id"].as_u64() != Some(id) {
            return Err(invalid());
        }
        match reply["ok"].as_bool() {
            Some(true) => Ok(reply.get("result").cloned().unwrap_or(Value::Null)),
            Some(false) => Err(ClientError::Remote(reply["error"].as_str().unwrap_or("unknown error").to_string())),
            None => Err(invalid()),
        }
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        if !self.usable {
            return Err(ClientError::Closed);
        }
        let result = self.raw(method, params, true);
        if matches!(result, Err(ClientError::OutcomeUnknown)) {
            self.usable = false;
        }
        result
    }

    pub fn execute(&mut self, command: &str, params: Value) -> Result<Value> {
        self.request("engine.execute", json!({ "command": command, "params": params }))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TrackInfo {
    pub id: Value,
    pub name: String,
    pub clips: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TimelineAudioClip {
    pub name: String,
    pub path: String,
    pub timeline_start: f64,
    pub source_in: f64,
    pub duration: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AudioTrackInfo {
    pub id: Value,
    pub name: String,
    pub clips: Vec<TimelineAudioClip>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SequenceInfo {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub playhead: f64,
    /// FilmCraft / Resolve: video tracks. EffectCraft: empty (layers stack in one comp).
    pub tracks: Vec<TrackInfo>,
    /// FilmCraft / Resolve: audio tracks in the active sequence. EffectCraft: audio-capable layers in the active comp.
    pub audio_tracks: Vec<AudioTrackInfo>,
}

fn collect_media_paths(v: &Value, map: &mut std::collections::HashMap<String, String>) {
    match v {
        Value::Object(obj) => {
            if let Some(id) = obj.get("id").filter(|id| !id.is_null()) {
                let path = ["path", "filePath", "file_path", "sourcePath", "source_path", "file", "mediaPath", "media_path"]
                    .iter()
                    .find_map(|k| obj.get(*k).and_then(Value::as_str))
                    .filter(|s| !s.trim().is_empty());
                if let Some(p) = path {
                    if let Ok(key) = serde_json::to_string(id) {
                        map.insert(key, p.to_string());
                    }
                }
            }
            for child in obj.values() {
                collect_media_paths(child, map);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_media_paths(item, map);
            }
        }
        _ => {}
    }
}

fn to_seconds(v: &Value, keys_sec: &[&str], keys_ticks: &[&str]) -> f64 {
    for k in keys_sec {
        if let Some(n) = v.get(*k).and_then(Value::as_f64) {
            return if n.abs() > 1_000_000.0 { n / TICKS_PER_SECOND } else { n };
        }
    }
    for k in keys_ticks {
        if let Some(n) = v.get(*k).and_then(Value::as_f64) {
            return if n.abs() > 10_000.0 { n / TICKS_PER_SECOND } else { n };
        }
    }
    0.0
}

fn extract_filmcraft_metadata_path(meta: &Value) -> Option<String> {
    if let Some(fields) = meta.get("fields").and_then(Value::as_array) {
        for f in fields {
            let name = f.get("name").and_then(Value::as_str).unwrap_or("");
            if name.eq_ignore_ascii_case("File Path") || name.eq_ignore_ascii_case("Path") {
                if let Some(val) = f.get("value").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                    return Some(val.to_string());
                }
            }
        }
    }
    ["path", "filePath", "file_path"]
        .iter()
        .find_map(|k| meta.get(*k).and_then(Value::as_str))
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
}

fn lookup_path(item: &Value, media_map: &std::collections::HashMap<String, String>) -> Option<String> {
    for k in ["path", "filePath", "file_path", "sourcePath", "source_path", "file"] {
        if let Some(s) = item.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            return Some(s.to_string());
        }
    }
    for k in ["item", "itemId", "item_id", "source", "sourceId", "media", "footage"] {
        if let Some(id) = item.get(k).filter(|id| !id.is_null()) {
            if let Ok(key) = serde_json::to_string(id) {
                if let Some(p) = media_map.get(&key) {
                    return Some(p.clone());
                }
            }
        }
    }
    None
}

fn parse_dim(v: &Value) -> Option<u32> {
    if let Some(n) = v.as_u64() {
        return (n > 0).then_some(n as u32);
    }
    if let Some(f) = v.as_f64() {
        return (f.is_finite() && f >= 1.0).then_some(f.round() as u32);
    }
    if let Some(s) = v.as_str() {
        if let Ok(f) = s.trim().parse::<f64>() {
            return (f.is_finite() && f >= 1.0).then_some(f.round() as u32);
        }
    }
    None
}

fn is_vertical_flag(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64().map_or(false, |x| x != 0) || n.as_f64().map_or(false, |x| x != 0.0),
        Value::String(s) => matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "vertical" | "portrait"
        ),
        _ => false,
    }
}

fn extract_resolution(primary: &Value, fallback: &Value) -> (u32, u32) {
    let mut width = parse_dim(&primary["width"])
        .or_else(|| parse_dim(&fallback["width"]))
        .unwrap_or(1920);
    let mut height = parse_dim(&primary["height"])
        .or_else(|| parse_dim(&fallback["height"]))
        .unwrap_or(1080);
    let vertical = [
        &primary["useVerticalResolution"],
        &primary["vertical"],
        &primary["orientation"],
        &fallback["useVerticalResolution"],
        &fallback["vertical"],
        &fallback["orientation"],
    ]
    .iter()
    .any(|v| is_vertical_flag(v));
    if vertical && width > height {
        std::mem::swap(&mut width, &mut height);
    }
    (width, height)
}

fn first_id(v: &Value, keys: &[&str]) -> Option<Value> {
    for k in keys {
        match &v[*k] {
            Value::Array(a) if !a.is_empty() => return Some(a[0].clone()),
            Value::Null | Value::Array(_) => {}
            other => return Some(other.clone()),
        }
    }
    None
}

impl ControlClient {
    pub fn sequence_info(&mut self) -> Result<SequenceInfo> {
        match self.editor {
            Editor::FilmCraft => {
                let v = self.execute("sequence.inspect", json!({}))?;
                let s = &v["settings"];
                let fps = match (s["frame_rate"]["num"].as_f64(), s["frame_rate"]["den"].as_f64()) {
                    (Some(n), Some(d)) if d > 0.0 => n / d,
                    _ => 30.0,
                };
                let tracks = v["video"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|t| TrackInfo {
                                id: t["id"].clone(),
                                name: t["name"].as_str().unwrap_or("").to_string(),
                                clips: t["items"].as_array().map_or(0, |i| i.len()),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut media_map = std::collections::HashMap::new();
                if let Ok(proj) = self.execute("project.inspect", json!({})) {
                    collect_media_paths(&proj, &mut media_map);
                }
                // FilmCraft `sequence.inspect` and `project.inspect` omit file paths on items;
                // resolve each unique referenced `item` ID via `metadata.get` -> `fields["File Path"]`.
                if let Some(audio_arr) = v["audio"].as_array() {
                    let mut queried = std::collections::HashSet::new();
                    for track in audio_arr {
                        if let Some(items) = track["items"].as_array() {
                            for it in items {
                                if let Some(item_id) = it.get("item").filter(|id| !id.is_null()) {
                                    if let Ok(key) = serde_json::to_string(item_id) {
                                        if !media_map.contains_key(&key) && queried.insert(key.clone()) {
                                            if let Ok(meta) = self.execute("metadata.get", json!({ "item": item_id })) {
                                                if let Some(p) = extract_filmcraft_metadata_path(&meta) {
                                                    media_map.insert(key, p);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let audio_tracks = v["audio"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .enumerate()
                            .map(|(idx, t)| {
                                let track_name = t["name"]
                                    .as_str()
                                    .filter(|s| !s.trim().is_empty())
                                    .map(String::from)
                                    .unwrap_or_else(|| format!("A{}", idx + 1));
                                let clips = t["items"]
                                    .as_array()
                                    .map(|items| {
                                        items
                                            .iter()
                                            .filter_map(|it| {
                                                let path = lookup_path(it, &media_map)?;
                                                let name = it["name"].as_str().unwrap_or("clip").to_string();
                                                let timeline_start = to_seconds(it, &["startSeconds", "start_seconds", "seconds", "timelineStart"], &["start", "position", "timeline_start"]).max(0.0);
                                                let source_in = to_seconds(it, &["inSeconds", "sourceInSeconds", "mediaStartSeconds"], &["sourceIn", "source_in", "in", "mediaStart", "media_start"]).max(0.0);
                                                let mut duration = to_seconds(it, &["durationSeconds", "duration_seconds"], &["duration", "length"]).max(0.0);
                                                if duration <= 0.0 {
                                                    let end = to_seconds(it, &["endSeconds", "end_seconds"], &["end", "out"]);
                                                    if end > timeline_start {
                                                        duration = end - timeline_start;
                                                    }
                                                }
                                                Some(TimelineAudioClip { name, path, timeline_start, source_in, duration })
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                AudioTrackInfo { id: t["id"].clone(), name: track_name, clips }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let (width, height) = extract_resolution(s, &v);
                Ok(SequenceInfo {
                    width,
                    height,
                    fps,
                    playhead: v["playhead"].as_f64().unwrap_or(0.0) / TICKS_PER_SECOND,
                    tracks,
                    audio_tracks,
                })
            }
            Editor::EffectCraft => {
                let v = self.execute("comp.info", json!({}))?;
                let c = if v["activeComp"].is_object() { &v["activeComp"] } else { &v };
                let mut media_by_id = std::collections::HashMap::new();
                let mut media_by_name = std::collections::HashMap::new();
                let mut audio_items_fallback: Vec<(Value, String, String, f64)> = Vec::new();
                if let Ok(proj) = self.execute("project.summary", json!({})) {
                    collect_media_paths(&proj, &mut media_by_id);
                    // EffectCraft `project.summary` omits `path` and `comp.info` omits source item IDs;
                    // query `item.metadata` for every Audio/Footage project item to get real paths & `hasAudio`.
                    if let Some(items) = proj["items"].as_array() {
                        for it in items {
                            let ty = it["type"].as_str().unwrap_or("");
                            if matches!(ty, "Folder" | "Solid" | "Composition" | "Adjustment") {
                                continue;
                            }
                            let Some(item_id) = it.get("id").filter(|id| !id.is_null()) else { continue };
                            if let Ok(meta) = self.execute("item.metadata", json!({ "item": item_id })) {
                                let info = if meta["item"].is_object() { &meta["item"] } else { &meta };
                                if info.get("hasAudio").and_then(Value::as_bool) == Some(false) {
                                    continue;
                                }
                                let Some(path) = info
                                    .get("path")
                                    .and_then(Value::as_str)
                                    .filter(|s| !s.trim().is_empty())
                                else {
                                    continue;
                                };
                                if let Ok(key) = serde_json::to_string(item_id) {
                                    media_by_id.insert(key, path.to_string());
                                }
                                let name = info
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .or_else(|| it.get("name").and_then(Value::as_str))
                                    .unwrap_or("")
                                    .to_string();
                                if !name.is_empty() {
                                    media_by_name.insert(name.clone(), path.to_string());
                                    media_by_name.insert(name.to_lowercase(), path.to_string());
                                }
                                let dur = info
                                    .get("duration")
                                    .and_then(Value::as_f64)
                                    .or_else(|| it.get("duration").and_then(Value::as_f64))
                                    .unwrap_or(0.0);
                                audio_items_fallback.push((item_id.clone(), name, path.to_string(), dur));
                            }
                        }
                    }
                }
                let mut audio_tracks: Vec<AudioTrackInfo> = c["layers"]
                    .as_array()
                    .map(|layers| {
                        layers
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, l)| {
                                let ty = l["type"].as_str().unwrap_or("");
                                if matches!(ty, "Text" | "Shape" | "Camera" | "Light" | "Null" | "Solid") {
                                    return None;
                                }
                                if l.get("hasAudio").and_then(Value::as_bool) == Some(false)
                                    || l.get("switches").and_then(|sw| sw.get("audio")).and_then(Value::as_bool) == Some(false)
                                {
                                    return None;
                                }
                                let layer_name = l["name"]
                                    .as_str()
                                    .filter(|s| !s.trim().is_empty())
                                    .map(String::from)
                                    .unwrap_or_else(|| format!("Layer {}", idx + 1));
                                let path = lookup_path(l, &media_by_id)
                                    .or_else(|| media_by_name.get(&layer_name).cloned())
                                    .or_else(|| media_by_name.get(&layer_name.to_lowercase()).cloned())?;
                                let start_time = to_seconds(l, &["startTime", "start_time", "start"], &[]).max(0.0);
                                let in_point = to_seconds(l, &["inPoint", "in_point", "in"], &[]).max(start_time);
                                let out_point = to_seconds(l, &["outPoint", "out_point", "out"], &[]);
                                let source_in = (in_point - start_time).max(0.0);
                                let duration = if out_point > in_point { out_point - in_point } else { 0.0 };
                                Some(AudioTrackInfo {
                                    id: l["id"].clone(),
                                    name: format!("L{} · {layer_name}", idx + 1),
                                    clips: vec![TimelineAudioClip {
                                        name: layer_name,
                                        path,
                                        timeline_start: in_point,
                                        source_in,
                                        duration,
                                    }],
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                // If no audio layer was matched on the active comp (e.g. audio imported in Project panel
                // or layer was renamed), surface audio-capable project items directly as selectable tracks.
                if audio_tracks.is_empty() {
                    for (id, name, path, dur) in audio_items_fallback {
                        let label = if name.is_empty() { "Project audio".to_string() } else { name };
                        audio_tracks.push(AudioTrackInfo {
                            id,
                            name: format!("Project · {label}"),
                            clips: vec![TimelineAudioClip {
                                name: label,
                                path,
                                timeline_start: 0.0,
                                source_in: 0.0,
                                duration: dur,
                            }],
                        });
                    }
                }
                let (width, height) = extract_resolution(c, &v);
                Ok(SequenceInfo {
                    width,
                    height,
                    fps: c["frameRate"].as_f64().unwrap_or(30.0),
                    playhead: c["time"].as_f64().unwrap_or(0.0),
                    tracks: vec![],
                    audio_tracks,
                })
            }
        }
    }

    /// Lightweight sequence inspection without querying per-item audio metadata (ideal for timeline push).
    pub fn sequence_info_from_timeline(editor: Editor, timeline: &Value) -> SequenceInfo {
        match editor {
            Editor::FilmCraft => {
                let s = &timeline["settings"];
                let fps = match (s["frame_rate"]["num"].as_f64(), s["frame_rate"]["den"].as_f64()) {
                    (Some(n), Some(d)) if d > 0.0 => n / d,
                    _ => 30.0,
                };
                let tracks = timeline["video"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|t| TrackInfo {
                                id: t["id"].clone(),
                                name: t["name"].as_str().unwrap_or("").to_string(),
                                clips: t["items"].as_array().map_or(0, |i| i.len()),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let (width, height) = extract_resolution(s, timeline);
                SequenceInfo {
                    width,
                    height,
                    fps,
                    playhead: timeline["playhead"].as_f64().unwrap_or(0.0) / TICKS_PER_SECOND,
                    tracks,
                    audio_tracks: Vec::new(),
                }
            }
            Editor::EffectCraft => {
                let c = if timeline["activeComp"].is_object() { &timeline["activeComp"] } else { timeline };
                let (width, height) = extract_resolution(c, timeline);
                SequenceInfo {
                    width,
                    height,
                    fps: c["frameRate"].as_f64().unwrap_or(30.0),
                    playhead: c["time"].as_f64().unwrap_or(0.0),
                    tracks: Vec::new(),
                    audio_tracks: Vec::new(),
                }
            }
        }
    }

    /// Create `n` empty video tracks (FilmCraft) and return the id of the last one.
    pub fn add_video_track(&mut self) -> Result<Value> {
        if self.editor != Editor::FilmCraft {
            return Err(ClientError::Unexpected("EffectCraft has no tracks".into()));
        }
        self.execute("sequence.addTracks", json!({ "video": 1 }))?;
        let v = self.execute("sequence.inspect", json!({}))?;
        let info = Self::sequence_info_from_timeline(Editor::FilmCraft, &v);
        info.tracks.last().map(|t| t.id.clone()).ok_or_else(|| ClientError::Unexpected("no video track after addTracks".into()))
    }

    /// Import a media file and return its item id. EffectCraft footage is interpreted as straight alpha.
    pub fn import_media(&mut self, path: &str) -> Result<Value> {
        let r = self.execute("file.import", json!({ "paths": [path] }))?;
        if let Some(errs) = r["errors"].as_array() {
            if let Some(e) = errs.first() {
                return Err(ClientError::Remote(e.to_string()));
            }
        }
        let item = first_id(&r, &["items", "item"]).ok_or_else(|| ClientError::Unexpected(format!("import returned {r}")))?;
        if self.editor == Editor::EffectCraft {
            self.execute("file.interpretFootage", json!({ "item": item, "alpha": "straight" }))?;
        }
        Ok(item)
    }

    /// Put an imported item on the timeline at `start` seconds. `track` is a FilmCraft track id / name
    /// ("V2") and ignored by EffectCraft (new layer on top of the comp). Returns the clip / layer id.
    pub fn place_clip(&mut self, item: &Value, track: &Value, start: f64) -> Result<Value> {
        let r = match self.editor {
            Editor::FilmCraft => self.execute(
                "timeline.place",
                json!({ "item": item, "track": track, "seconds": start, "insert": false, "audio": false }),
            )?,
            Editor::EffectCraft => self.execute("layer.addItem", json!({ "item": item, "time": start, "index": 1 }))?,
        };
        first_id(&r, &["clips", "clip", "layer", "layers"]).ok_or(ClientError::OutcomeUnknown)
    }

    pub fn delete_clip(&mut self, clip: &Value) -> Result<()> {
        match self.editor {
            Editor::FilmCraft => self.execute("timeline.delete", json!({ "clips": [clip] }))?,
            Editor::EffectCraft => self.execute("edit.clear", json!({ "layers": [clip] }))?,
        };
        Ok(())
    }

    /// EffectCraft: create and open a composition when the project has none.
    pub fn create_comp(&mut self, width: u32, height: u32, fps: f64, duration: f64) -> Result<()> {
        self.execute(
            "comp.new",
            json!({ "name": "Cadence", "width": width, "height": height, "frameRate": fps, "duration": duration.max(1.0) }),
        )?;
        Ok(())
    }

    pub fn set_playhead(&mut self, seconds: f64) -> Result<()> {
        match self.editor {
            Editor::FilmCraft => self.execute("playhead.set", json!({ "seconds": seconds }))?,
            Editor::EffectCraft => self.execute("comp.setTime", json!({ "time": seconds }))?,
        };
        Ok(())
    }
}

impl EditorAdapter for ControlClient {
    fn id(&self) -> &'static str {
        match self.editor {
            Editor::FilmCraft => "filmcraft",
            Editor::EffectCraft => "effectcraft",
        }
    }

    fn display_name(&self) -> &'static str {
        self.editor.name()
    }

    fn inspect_sequence(&mut self) -> Result<SequenceInfo> {
        self.sequence_info()
    }

    fn target_identity(&mut self) -> Result<EditorTargetIdentity> {
        let timeline = self.execute(
            if self.editor == Editor::FilmCraft { "sequence.inspect" } else { "comp.info" },
            json!({}),
        )?;
        let current = if timeline["activeComp"].is_object() { &timeline["activeComp"] } else { &timeline };
        let target_id = current
            .get("id")
            .filter(|v| !v.is_null())
            .cloned()
            .ok_or_else(|| ClientError::Unexpected("editor did not report the active timeline identifier".into()))?;
        let project = self.execute(
            if self.editor == Editor::FilmCraft { "project.inspect" } else { "project.summary" },
            json!({}),
        )?;
        let project_path = project["path"].as_str().map(str::to_owned);
        Ok(EditorTargetIdentity { target_id, project_path })
    }

    fn add_video_track(&mut self) -> Result<Value> {
        ControlClient::add_video_track(self)
    }

    fn import_clip(&mut self, path: &Path) -> Result<Value> {
        self.import_media(&path.to_string_lossy())
    }

    fn place_clip(&mut self, req: PlaceClipRequest) -> Result<PlacedClip> {
        let clip_id = ControlClient::place_clip(self, &req.item_id, &req.track, req.start)?;
        Ok(PlacedClip { clip_id, track: req.track, start: req.start })
    }

    fn remove_clip(&mut self, clip_id: &Value) -> Result<()> {
        self.delete_clip(clip_id)
    }

    fn set_playhead(&mut self, seconds: f64) -> Result<()> {
        ControlClient::set_playhead(self, seconds)
    }
}

#[cfg(test)]
mod tests;
