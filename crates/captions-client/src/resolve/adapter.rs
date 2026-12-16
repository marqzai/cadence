use super::{
    detect_resolve_env, ensure_resolve_bridge_installed, resolve_bridge_alive, resolve_bridge_dir,
    ResolveEnvironment, ResolveStatus, ResolveTransport, RESOLVE_BRIDGE_PY,
};
use crate::adapter::{EditorAdapter, EditorTargetIdentity, PlaceClipRequest, PlacedClip};
use crate::{AudioTrackInfo, ClientError, Result, SequenceInfo, TimelineAudioClip, TrackInfo};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static BRIDGE_LOCK: Mutex<()> = Mutex::new(());
static BRIDGE_REQ_SEQ: AtomicU64 = AtomicU64::new(1);

/// Live connector for DaVinci Resolve (Free via internal Lua Bridge, Studio via Scripting API).
#[derive(Clone, Debug)]
pub struct ResolveStudioAdapter {
    env: ResolveEnvironment,
    bridge_dir: PathBuf,
    transport: ResolveTransport,
}

impl ResolveStudioAdapter {
    /// Create a connector using auto-detected Resolve environment and bridge directory.
    pub fn auto() -> Self {
        Self {
            env: detect_resolve_env(),
            bridge_dir: resolve_bridge_dir(),
            transport: ResolveTransport::Auto,
        }
    }

    /// Create a connector pinned to the Studio Python Scripting API with an explicit environment.
    pub fn with_env(env: ResolveEnvironment) -> Self {
        Self {
            env,
            bridge_dir: resolve_bridge_dir(),
            transport: ResolveTransport::StudioApi,
        }
    }

    /// Create a connector pinned to a specific Lua Bridge IPC directory (useful for tests).
    pub fn with_bridge_dir(bridge_dir: PathBuf) -> Self {
        Self {
            env: detect_resolve_env(),
            bridge_dir,
            transport: ResolveTransport::LuaBridge,
        }
    }

    /// Active transport mode.
    pub fn transport(&self) -> ResolveTransport {
        self.transport
    }

    /// Connect automatically to DaVinci Resolve:
    /// 1. Ensures `Cadence Bridge.lua` is installed in Resolve's scripts folder.
    /// 2. If the in-app Lua bridge is running (Free or Studio), connects to it immediately.
    /// 3. Otherwise tries the external Studio Python Scripting API.
    pub fn connect() -> Result<Self> {
        let installed_ok = ensure_resolve_bridge_installed().is_ok();
        let mut adapter = Self::auto();

        // 1. Prefer active in-app Lua bridge (works on Resolve Free & Studio).
        if resolve_bridge_alive(&adapter.bridge_dir) {
            adapter.transport = ResolveTransport::LuaBridge;
            let status = adapter.ping();
            if status.connected {
                return Ok(adapter);
            }
        }

        // 2. Fallback to external Studio Python Scripting API.
        adapter.transport = ResolveTransport::StudioApi;
        let status = adapter.ping();
        if status.connected {
            return Ok(adapter);
        }

        // 3. Neither responded — guide the user clearly.
        let hint = if installed_ok {
            "DaVinci Resolve did not respond. The bridge was installed automatically: in Resolve, open Workspace → Scripts → Cadence Bridge (works on Free and Studio). On Studio, you can also enable External scripting: Local."
        } else {
            "DaVinci Resolve did not respond. In Resolve Free, open Workspace → Scripts → Cadence Bridge. In Resolve Studio, enable External scripting: Local under Preferences → System → General."
        };
        Err(ClientError::Remote(hint.into()))
    }

    pub fn environment(&self) -> &ResolveEnvironment {
        &self.env
    }

    /// Probe whether DaVinci Resolve is running and reachable via Lua Bridge or Studio API.
    pub fn ping(&mut self) -> ResolveStatus {
        match self.call("ping", json!({})) {
            Ok(v) => {
                let via = if v["bridge"].as_str() == Some("lua") || self.transport == ResolveTransport::LuaBridge {
                    " (via Bridge)"
                } else {
                    ""
                };
                ResolveStatus {
                    connected: true,
                    version: v["version"].as_str().map(String::from),
                    product: v["product"].as_str().map(String::from),
                    project_name: v["project_name"].as_str().map(String::from),
                    timeline_name: v["timeline_name"].as_str().map(String::from),
                    message: format!(
                        "Connected to {} {}{}",
                        v["product"].as_str().unwrap_or("DaVinci Resolve"),
                        v["version"].as_str().unwrap_or(""),
                        via,
                    )
                    .trim()
                    .to_string(),
                }
            }
            Err(e) => ResolveStatus {
                connected: false,
                version: None,
                product: None,
                project_name: None,
                timeline_name: None,
                message: e.to_string(),
            },
        }
    }

    fn call(&mut self, cmd: &str, params: Value) -> Result<Value> {
        match self.transport {
            ResolveTransport::LuaBridge => self.call_lua_bridge(cmd, params),
            ResolveTransport::StudioApi => self.call_studio_python(cmd, params),
            ResolveTransport::Auto => {
                if resolve_bridge_alive(&self.bridge_dir) {
                    if let Ok(v) = self.call_lua_bridge(cmd, params.clone()) {
                        self.transport = ResolveTransport::LuaBridge;
                        return Ok(v);
                    }
                }
                let res = self.call_studio_python(cmd, params)?;
                self.transport = ResolveTransport::StudioApi;
                Ok(res)
            }
        }
    }

    fn call_lua_bridge(&self, cmd: &str, params: Value) -> Result<Value> {
        let _guard = BRIDGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(&self.bridge_dir)?;

        let seq = BRIDGE_REQ_SEQ.fetch_add(1, Ordering::Relaxed);
        let req_id = format!("{}_{}", std::process::id(), seq);
        let req_tmp = self.bridge_dir.join("req.tmp");
        let req_path = self.bridge_dir.join("req.json");
        let res_path = self.bridge_dir.join(format!("res_{req_id}.json"));

        let _ = std::fs::remove_file(&res_path);

        let payload = serde_json::to_vec(&json!({
            "id": req_id,
            "cmd": cmd,
            "params": params,
        }))?;
        std::fs::write(&req_tmp, &payload)?;
        std::fs::rename(&req_tmp, &req_path)?;

        let timeout = if cmd == "ping" {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(20)
        };
        let deadline = Instant::now() + timeout;

        loop {
            if res_path.exists() {
                let raw = std::fs::read_to_string(&res_path)?;
                let _ = std::fs::remove_file(&res_path);
                let reply: Value = serde_json::from_str(&raw).map_err(|e| {
                    ClientError::Unexpected(format!("invalid response from Resolve Lua bridge: {e} ({raw})"))
                })?;
                if reply["ok"].as_bool() == Some(true) {
                    return Ok(reply.get("result").cloned().unwrap_or(Value::Null));
                }
                return Err(ClientError::Remote(
                    reply["error"]
                        .as_str()
                        .unwrap_or("unknown error in DaVinci Resolve Lua bridge")
                        .to_string(),
                ));
            }
            if Instant::now() >= deadline {
                let _ = std::fs::remove_file(&req_path);
                return Err(ClientError::Remote(
                    "Timed out waiting for Cadence Bridge in DaVinci Resolve. Verify that Workspace → Scripts → Cadence Bridge is open.".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn call_studio_python(&mut self, cmd: &str, params: Value) -> Result<Value> {
        let mut command = if self.env.use_flatpak_host {
            let mut c = Command::new("flatpak-spawn");
            c.arg("--host");
            if !self.env.is_builtin_python {
                if let Some(ref api) = self.env.script_api {
                    c.arg(format!("--env=RESOLVE_SCRIPT_API={}", api.display()));
                }
                if let Some(ref lib) = self.env.script_lib {
                    c.arg(format!("--env=RESOLVE_SCRIPT_LIB={}", lib.display()));
                }
                if let Some(ref pp) = self.env.python_path {
                    c.arg(format!("--env=PYTHONPATH={}", pp.display()));
                }
            }
            c.arg(&self.env.python_bin);
            c
        } else {
            let mut c = Command::new(&self.env.python_bin);
            if !self.env.is_builtin_python {
                if let Some(ref api) = self.env.script_api {
                    c.env("RESOLVE_SCRIPT_API", api);
                }
                if let Some(ref lib) = self.env.script_lib {
                    c.env("RESOLVE_SCRIPT_LIB", lib);
                }
                if let Some(ref pp) = self.env.python_path {
                    let existing = std::env::var("PYTHONPATH").unwrap_or_default();
                    let sep = if cfg!(windows) { ";" } else { ":" };
                    let combined = if existing.is_empty() {
                        pp.to_string_lossy().into_owned()
                    } else {
                        format!("{existing}{sep}{}", pp.display())
                    };
                    c.env("PYTHONPATH", combined);
                }
            }
            c
        };

        let mut child = command
            .args(["-c", RESOLVE_BRIDGE_PY])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                ClientError::Remote(format!(
                    "failed to start DaVinci Resolve Python interpreter ({}): {e}",
                    self.env.python_bin.display()
                ))
            })?;

        let payload = serde_json::to_vec(&json!({ "cmd": cmd, "params": params }))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(&payload)?;
        }

        let output = child.wait_with_output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let last_line = stdout.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
        if last_line.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(ClientError::Remote(if stderr.trim().is_empty() {
                format!("DaVinci Resolve bridge exited without a response (code {:?})", output.status.code())
            } else {
                stderr.trim().to_string()
            }));
        }

        let reply: Value = serde_json::from_str(last_line)
            .map_err(|e| ClientError::Unexpected(format!("invalid response from Resolve bridge: {e} ({last_line})")))?;
        if reply["ok"].as_bool() == Some(true) {
            Ok(reply.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(ClientError::Remote(
                reply["error"].as_str().unwrap_or("unknown error in DaVinci Resolve").to_string(),
            ))
        }
    }
}

/// Single clip entry for batched import + replace + placement in DaVinci Resolve.
#[derive(Clone, Debug)]
pub struct ResolveBatchSyncItem {
    pub path: PathBuf,
    pub track: Value,
    pub start: f64,
    pub duration: f64,
    pub old_clip: Option<Value>,
}

/// Result for a single clip placed via `ResolveStudioAdapter::batch_sync_clips`.
#[derive(Clone, Debug)]
pub struct ResolveBatchSyncResult {
    pub item_id: Value,
    pub clip_id: Value,
    pub track: Value,
    pub start: f64,
}

pub(super) fn parse_inspect_value(v: &Value) -> (SequenceInfo, EditorTargetIdentity) {
    let tracks = v["tracks"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|t| TrackInfo {
                    id: t["id"].clone(),
                    name: t["name"].as_str().unwrap_or("").to_string(),
                    clips: t["clips"].as_u64().unwrap_or(0) as usize,
                })
                .collect()
        })
        .unwrap_or_default();

    let audio_tracks = v["audio_tracks"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|t| {
                    let clips = t["clips"]
                        .as_array()
                        .map(|items| {
                            items
                                .iter()
                                .map(|c| TimelineAudioClip {
                                    name: c["name"].as_str().unwrap_or("clip").to_string(),
                                    path: c["path"].as_str().unwrap_or("").to_string(),
                                    timeline_start: c["timeline_start"].as_f64().unwrap_or(0.0),
                                    source_in: c["source_in"].as_f64().unwrap_or(0.0),
                                    duration: c["duration"].as_f64().unwrap_or(0.0),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    AudioTrackInfo {
                        id: t["id"].clone(),
                        name: t["name"].as_str().unwrap_or("A1").to_string(),
                        clips,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let (width, height) = crate::extract_resolution(v, v);
    let seq = SequenceInfo {
        width,
        height,
        fps: v["fps"].as_f64().unwrap_or(30.0),
        playhead: v["playhead"].as_f64().unwrap_or(0.0),
        tracks,
        audio_tracks,
    };
    let target_id = v.get("timeline_id").cloned().unwrap_or_else(|| v["timeline_name"].clone());
    let project_path = v["project_name"].as_str().map(String::from);
    (seq, EditorTargetIdentity { target_id, project_path })
}

impl ResolveStudioAdapter {
    /// Inspect both sequence metadata and target identity in a single round-trip.
    pub fn inspect_sequence_and_identity(&mut self) -> Result<(SequenceInfo, EditorTargetIdentity)> {
        let v = self.call("inspect", json!({}))?;
        Ok(parse_inspect_value(&v))
    }

    /// Import, replace old clips, and place all items in a single Resolve round-trip when supported,
    /// falling back transparently to per-clip operations on legacy bridges.
    pub fn batch_sync_clips(&mut self, items: &[ResolveBatchSyncItem]) -> Result<Vec<ResolveBatchSyncResult>> {
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let payload: Vec<Value> = items
            .iter()
            .map(|it| {
                let track_num = it
                    .track
                    .as_u64()
                    .or_else(|| it.track.as_str().and_then(|s| s.trim_start_matches(['V', 'v']).parse::<u64>().ok()))
                    .unwrap_or(1);
                let mut obj = json!({
                    "path": it.path.to_string_lossy(),
                    "track": track_num,
                    "start": it.start,
                    "duration": it.duration,
                });
                if let Some(ref old) = it.old_clip {
                    obj["old_clip"] = old.clone();
                }
                obj
            })
            .collect();

        match self.call("batch_sync", json!({ "clips": payload })) {
            Ok(v) => {
                if let Some(arr) = v["results"].as_array() {
                    if arr.len() == items.len() {
                        let out = arr
                            .iter()
                            .zip(items.iter())
                            .map(|(r, req)| ResolveBatchSyncResult {
                                item_id: r["item"].clone(),
                                clip_id: r["clip"].clone(),
                                track: r["track"].clone(),
                                start: r["start"].as_f64().unwrap_or(req.start),
                            })
                            .collect();
                        return Ok(out);
                    }
                }
                Err(ClientError::Unexpected(format!("batch_sync returned an unexpected response: {v}")))
            }
            Err(ClientError::Remote(msg))
                if msg.to_lowercase().contains("unknown") =>
            {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    let item_id = self.import_clip(&it.path)?;
                    if let Some(ref old) = it.old_clip {
                        let _ = self.remove_clip(old);
                    }
                    let placed = self.place_clip(PlaceClipRequest {
                        item_id: item_id.clone(),
                        track: it.track.clone(),
                        start: it.start,
                        duration: it.duration,
                    })?;
                    out.push(ResolveBatchSyncResult {
                        item_id,
                        clip_id: placed.clip_id,
                        track: placed.track,
                        start: placed.start,
                    });
                }
                Ok(out)
            }
            Err(e) => Err(e),
        }
    }
}

impl EditorAdapter for ResolveStudioAdapter {
    fn id(&self) -> &'static str {
        "resolve"
    }

    fn display_name(&self) -> &'static str {
        "DaVinci Resolve"
    }

    fn inspect_sequence(&mut self) -> Result<SequenceInfo> {
        let (seq, _) = self.inspect_sequence_and_identity()?;
        Ok(seq)
    }

    fn target_identity(&mut self) -> Result<EditorTargetIdentity> {
        let (_, ident) = self.inspect_sequence_and_identity()?;
        Ok(ident)
    }

    fn add_video_track(&mut self) -> Result<Value> {
        let v = self.call("add_track", json!({}))?;
        Ok(v["track"].clone())
    }

    fn import_clip(&mut self, path: &Path) -> Result<Value> {
        let v = self.call("import", json!({ "path": path.to_string_lossy() }))?;
        Ok(v["item"].clone())
    }

    fn place_clip(&mut self, req: PlaceClipRequest) -> Result<PlacedClip> {
        let track_num = req
            .track
            .as_u64()
            .or_else(|| req.track.as_str().and_then(|s| s.trim_start_matches(['V', 'v']).parse::<u64>().ok()))
            .unwrap_or(1);
        let v = self.call(
            "place",
            json!({
                "item": req.item_id,
                "track": track_num,
                "start": req.start,
                "duration": req.duration,
            }),
        )?;
        Ok(PlacedClip {
            clip_id: v["clip"].clone(),
            track: v["track"].clone(),
            start: v["start"].as_f64().unwrap_or(req.start),
        })
    }

    fn remove_clip(&mut self, clip_id: &Value) -> Result<()> {
        self.call("delete", json!({ "clip": clip_id }))?;
        Ok(())
    }

    fn set_playhead(&mut self, seconds: f64) -> Result<()> {
        self.call("set_playhead", json!({ "seconds": seconds }))?;
        Ok(())
    }
}
