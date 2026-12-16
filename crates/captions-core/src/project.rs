//! Project model (cues + style + clip mapping), presets and user config.

use crate::style::{Color, Style};
use crate::templates;
use crate::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Per-word entrance animation override.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum WordAnim {
    BlurIn,
    SlideUp,
    ZoomPunch,
    Fade,
}

impl WordAnim {
    pub fn label(self) -> &'static str {
        match self {
            Self::BlurIn => "Blur In",
            Self::SlideUp => "Slide Up",
            Self::ZoomPunch => "Zoom Punch",
            Self::Fade => "Fade",
        }
    }
}

/// Optional per-word typographic, color, layout, and animation overrides.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WordStyleOverride {
    pub font_family: Option<String>,
    pub bold: Option<bool>,
    pub scale: Option<f32>,
    pub color: Option<Color>,
    pub rot_deg: Option<f32>,
    pub dx: f32,
    pub dy: f32,
    pub break_before: bool,
    pub glow: Option<f32>,
    pub anim: Option<WordAnim>,
    /// Optional Cadence template ID applied exclusively to this single word.
    #[serde(default)]
    pub template: Option<String>,
}

impl WordStyleOverride {
    pub fn is_empty(&self) -> bool {
        self.font_family.is_none()
            && self.bold.is_none()
            && self.scale.is_none()
            && self.color.is_none()
            && self.rot_deg.is_none()
            && self.dx == 0.0
            && self.dy == 0.0
            && !self.break_before
            && self.glow.is_none()
            && self.anim.is_none()
            && self.template.is_none()
    }
}

/// Exact spoken timing and optional per-word style override, relative to the cue's start (in seconds).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CueWord {
    pub word: String,
    pub start: f32,
    pub end: f32,
    /// Optional visual emphasis flag for mixed-typography viral templates.
    #[serde(default)]
    pub emphasis: bool,
    /// Optional per-word typography, color, position, and animation overrides.
    #[serde(default)]
    pub style: WordStyleOverride,
    /// Optional full `Style` override giving a single word complete parity with cues and global style.
    #[serde(default)]
    pub full_style: Option<Style>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Cue {
    pub id: u64,
    pub start: f64,
    pub end: f64,
    pub text: String,
    /// Per-cue template override (partial edits).
    #[serde(default)]
    pub template: Option<String>,
    /// Per-cue style override.
    #[serde(default)]
    pub style: Option<Style>,
    /// Optional word-level spoken timings (relative to `cue.start`), e.g. from Whisper transcription.
    #[serde(default)]
    pub words: Vec<CueWord>,
}

impl Cue {
    pub fn duration(&self) -> f64 {
        (self.end - self.start).max(0.1)
    }

    /// Ensure `self.words` has one entry per whitespace-delimited word in `self.text`,
    /// preserving existing timings and per-word style overrides wherever possible.
    pub fn ensure_words(&mut self) {
        let raw: Vec<String> = self
            .text
            .split_whitespace()
            .map(|w| {
                if w.len() >= 3 && w.starts_with('*') && w.ends_with('*') {
                    w[1..w.len() - 1].to_string()
                } else {
                    w.to_string()
                }
            })
            .collect();
        if raw.is_empty() {
            self.words.clear();
            return;
        }
        let dur = self.duration() as f32;
        if self.words.len() == raw.len() {
            for (cw, txt) in self.words.iter_mut().zip(raw.into_iter()) {
                cw.word = txt;
            }
            return;
        }
        let n = raw.len() as f32;
        let old = std::mem::take(&mut self.words);
        for (i, txt) in raw.into_iter().enumerate() {
            if let Some(prev) = old.get(i) {
                let mut cw = prev.clone();
                cw.word = txt;
                self.words.push(cw);
            } else {
                let start = (i as f32 / n) * dur;
                let end = ((i + 1) as f32 / n) * dur;
                self.words.push(CueWord {
                    word: txt,
                    start,
                    end,
                    emphasis: false,
                    style: WordStyleOverride::default(),
                    full_style: None,
                });
            }
        }
    }
}

/// Where a rendered cue ended up in an editor.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ClipRef {
    pub editor: String,
    pub item: Value,
    pub clip: Value,
    pub hash: String,
    pub path: String,
    pub track: String,
    pub start: f64,
    /// Cue start at insertion, used to apply later timing edits relative to the original placement.
    #[serde(default)]
    pub source_start: Option<f64>,
    /// Editor sequence/composition identity at insertion (absent in older projects).
    #[serde(default)]
    pub target_id: Option<Value>,
    #[serde(default)]
    pub editor_project_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub template: String,
    pub style: Style,
    pub cues: Vec<Cue>,
    pub clips: BTreeMap<u64, ClipRef>,
    pub editor_clips: BTreeMap<String, BTreeMap<u64, ClipRef>>,
    pub next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        let def = &templates::all()[0];
        Self { template: def.id.to_string(), style: def.default_style(), cues: vec![], clips: BTreeMap::new(), editor_clips: BTreeMap::new(), next_id: 1 }
    }
}

/// Default maximum empty gap (in seconds) between consecutive cues that `bridge_gaps` will close
/// by extending the previous cue's end and pulling the next cue's start to their midpoint.
pub const DEFAULT_MAX_GAP_BRIDGE_SEC: f64 = 4.0;

impl Project {
    pub fn add_cue(&mut self, start: f64, end: f64, text: &str) -> u64 {
        self.add_cue_with_words(start, end, text, Vec::new())
    }

    pub fn add_cue_with_words(&mut self, start: f64, end: f64, text: &str, words: Vec<CueWord>) -> u64 {
        let mut id = self.next_id.max(1);
        while self.cues.iter().any(|cue| cue.id == id)
            || self.clips.contains_key(&id)
            || self.editor_clips.values().any(|clips| clips.contains_key(&id))
        {
            id = id.wrapping_add(1).max(1);
        }
        self.next_id = id.wrapping_add(1).max(1);
        self.cues.push(Cue { id, start, end, text: text.to_string(), template: None, style: None, words });
        id
    }

    pub fn import_srt(&mut self, srt: &str) -> Result<usize, CoreError> {
        let cues = crate::srt::parse(srt)?;
        let n = cues.len();
        for c in cues {
            self.add_cue(c.start, c.end, &c.text);
        }
        Ok(n)
    }

    /// Close empty gaps (`<= max_gap_sec`) between consecutive cues by meeting at the midpoint:
    /// `prev.end = mid` and `next.start = mid`. Adjusts `next.words` relative timings so subsequent
    /// words stay synced while the first word appears at the new cue start.
    /// Returns the number of gaps closed.
    pub fn bridge_gaps(&mut self, max_gap_sec: f64) -> usize {
        if self.cues.len() < 2 || !max_gap_sec.is_finite() || max_gap_sec <= 0.0 {
            return 0;
        }
        let mut order: Vec<usize> = (0..self.cues.len()).collect();
        order.sort_by(|&a, &b| {
            self.cues[a]
                .start
                .partial_cmp(&self.cues[b].start)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    self.cues[a]
                        .end
                        .partial_cmp(&self.cues[b].end)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        let mut bridged = 0usize;
        for pair in order.windows(2) {
            let (ia, ib) = (pair[0], pair[1]);
            let end_a = self.cues[ia].end;
            let start_b = self.cues[ib].start;
            let gap = start_b - end_a;
            if gap > 1e-4 && gap <= max_gap_sec {
                let mid = (end_a + start_b) * 0.5;
                let shift = (start_b - mid) as f32;
                self.cues[ia].end = mid;
                let next = &mut self.cues[ib];
                next.start = mid;
                for (wi, w) in next.words.iter_mut().enumerate() {
                    w.end += shift;
                    if wi == 0 {
                        w.start = 0.0;
                    } else {
                        w.start += shift;
                    }
                }
                bridged += 1;
            }
        }
        bridged
    }

    /// Apply the full SRT editor while keeping identities for unambiguous surviving cues.
    pub fn replace_srt(&mut self, srt: &str) -> Result<usize, CoreError> {
        let incoming = crate::srt::parse(srt)?;
        let old = std::mem::take(&mut self.cues);
        let mut used = vec![false; old.len()];
        let mut matches = vec![None; incoming.len()];
        for exact in [true, false] {
            for (i, c) in incoming.iter().enumerate().filter(|(i, _)| matches[*i].is_none()).map(|(i, c)| (i, c.clone())).collect::<Vec<_>>() {
                let same = |start: f64, text: &str| (start - c.start).abs() < 0.001 && (!exact || text == c.text);
                let candidates: Vec<_> = old.iter().enumerate().filter(|(n, o)| !used[*n] && same(o.start, &o.text)).map(|(n, _)| n).collect();
                let incoming_count = incoming.iter().enumerate().filter(|(n, other)| matches[*n].is_none() && same(other.start, &other.text)).count();
                if candidates.len() == 1 && incoming_count == 1 {
                    matches[i] = Some(candidates[0]);
                    used[candidates[0]] = true;
                }
            }
        }
        // When the number of cues is unchanged, an unmatched cue at the same position is an edit.
        if incoming.len() == old.len() {
            for i in 0..incoming.len() {
                let old_unique = old.iter().filter(|o| (o.start - old[i].start).abs() < 0.001).count() == 1;
                let new_unique = incoming.iter().filter(|c| (c.start - incoming[i].start).abs() < 0.001).count() == 1;
                if matches[i].is_none() && !used[i] && old_unique && new_unique {
                    matches[i] = Some(i);
                    used[i] = true;
                }
            }
        }
        let removed_with_clips = old.iter().enumerate().filter(|(i, cue)| !used[*i] &&
            (self.clips.contains_key(&cue.id) || self.editor_clips.values().any(|clips| clips.contains_key(&cue.id)))).count();
        for (c, matched) in incoming.into_iter().zip(matches) {
            if let Some(i) = matched {
                let mut cue = old[i].clone();
                cue.start = c.start;
                cue.end = c.end;
                cue.text = c.text;
                self.cues.push(cue);
            } else {
                self.add_cue(c.start, c.end, &c.text);
            }
        }
        Ok(removed_with_clips)
    }

    pub fn clip(&self, editor: &str, id: u64) -> Option<&ClipRef> {
        self.editor_clips.get(editor).and_then(|clips| clips.get(&id))
            .or_else(|| self.clips.get(&id).filter(|clip| clip.editor == editor))
    }

    pub fn insert_clip(&mut self, id: u64, clip: ClipRef) {
        if let Some(old) = self.clips.remove(&id) {
            self.editor_clips.entry(old.editor.clone()).or_default().insert(id, old);
        }
        self.editor_clips.entry(clip.editor.clone()).or_default().insert(id, clip);
    }

    pub fn remove_clip(&mut self, editor: &str, id: u64) {
        if self.clips.get(&id).is_some_and(|clip| clip.editor == editor) {
            self.clips.remove(&id);
        }
        if let Some(clips) = self.editor_clips.get_mut(editor) {
            clips.remove(&id);
        }
    }

    pub fn export_srt(&self) -> String {
        let cues: Vec<_> =
            self.cues.iter().map(|c| crate::srt::SrtCue { start: c.start, end: c.end, text: c.text.clone() }).collect();
        crate::srt::write(&cues)
    }

    /// Resolve template + style for a cue (cue override, else project default).
    pub fn resolve(&self, cue: &Cue) -> (&'static templates::TemplateDef, Style) {
        let id = cue.template.as_deref().unwrap_or(&self.template);
        let def = templates::find(id).unwrap_or(&templates::all()[0]);
        let style = cue.style.clone().unwrap_or_else(|| self.style.clone());
        (def, style)
    }

    /// Apply template/style to every cue (clears overrides).
    pub fn apply_to_all(&mut self, template: &str, style: &Style) {
        self.template = template.to_string();
        self.style = style.clone();
        for c in &mut self.cues {
            c.template = None;
            c.style = None;
        }
    }

    pub fn cue_hash(&self, cue: &Cue, w: u32, h: u32, fps: f32) -> String {
        let (def, style) = self.resolve(cue);
        // Bump when rendering changes so old cached clips are not reused.
        let key = serde_json::json!([10, def.id, style, cue.text, cue.words, (cue.duration() * 1000.0).round(), w, h, fps]);
        format!("{:016x}", fnv1a(key.to_string().as_bytes()))
    }

    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        write_atomic(path, &serde_json::to_vec_pretty(self)?, false)
    }

    pub fn load(path: &Path) -> Result<Project, CoreError> {
        let mut project: Project = serde_json::from_slice(&std::fs::read(path)?)?;
        let mut ids = BTreeSet::new();
        for cue in &project.cues {
            if !ids.insert(cue.id) {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("duplicate cue id: {}", cue.id)).into());
            }
        }
        ids.extend(project.clips.keys().copied());
        for clips in project.editor_clips.values() {
            ids.extend(clips.keys().copied());
        }
        if let Some(next) = ids.last().and_then(|id| id.checked_add(1)) {
            project.next_id = project.next_id.max(next);
        }
        Ok(project)
    }
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    pub template: String,
    pub style: Style,
}

pub const DEFAULT_UNDO_LIMIT: usize = 120;
pub const MIN_UNDO_LIMIT: usize = 5;
pub const MAX_UNDO_LIMIT: usize = 1000;

fn default_undo_limit() -> usize {
    DEFAULT_UNDO_LIMIT
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AiModelTier {
    Light,
    #[default]
    Balanced,
    Accurate,
}

impl AiModelTier {
    pub const ALL: [Self; 3] = [Self::Light, Self::Balanced, Self::Accurate];

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Balanced => "Balanced",
            Self::Accurate => "Accurate",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Light => "Light — Qwen2.5 1.5B (Q4)",
            Self::Balanced => "Balanced — Qwen2.5 3B (Q4)",
            Self::Accurate => "Accurate — Qwen2.5 7B (Q4)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Light => "Fast on any CPU and machines with 4–8 GB of RAM.",
            Self::Balanced => "Great balance of creativity and speed on CPU or GPU.",
            Self::Accurate => "Maximum editorial quality for 12+ GB of RAM or a dedicated GPU.",
        }
    }

    pub fn filename(self) -> &'static str {
        match self {
            Self::Light => "qwen2.5-1.5b-instruct-q4_k_m.gguf",
            Self::Balanced => "qwen2.5-3b-instruct-q4_k_m.gguf",
            Self::Accurate => "Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        }
    }

    pub fn download_url(self) -> &'static str {
        match self {
            Self::Light => "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
            Self::Balanced => "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf",
            Self::Accurate => "https://huggingface.co/bartowski/Qwen2.5-7B-Instruct-GGUF/resolve/main/Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        }
    }

    pub fn approx_size_mb(self) -> u64 {
        match self {
            Self::Light => 1020,
            Self::Balanced => 2050,
            Self::Accurate => 4680,
        }
    }

    pub fn approx_size_label(self) -> &'static str {
        match self {
            Self::Light => "~1.0 GB",
            Self::Balanced => "~2.0 GB",
            Self::Accurate => "~4.7 GB",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiAccelMode {
    #[default]
    Auto,
    CpuOnly,
    VulkanGpu,
}

impl AiAccelMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::CpuOnly, Self::VulkanGpu];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (GPU/CPU)",
            Self::CpuOnly => "CPU Only",
            Self::VulkanGpu => "GPU (Vulkan)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Pt,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::En, Self::Pt];

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Pt => "pt",
        }
    }

    pub fn native_label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Pt => "Português",
        }
    }

    /// Parse a POSIX / BCP-47 locale string (e.g. `pt_BR.UTF-8`, `pt-PT`, `en_US.UTF-8`).
    pub fn from_locale(locale: &str) -> Self {
        let primary = locale
            .trim()
            .split(':')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if primary == "pt" || primary.starts_with("pt_") || primary.starts_with("pt-") {
            Self::Pt
        } else {
            Self::En
        }
    }

    /// Detect the user's preferred language from the OS environment variables.
    /// Defaults to English when no Portuguese locale is detected.
    pub fn detect_system() -> Self {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
            if let Ok(val) = std::env::var(key) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return Self::from_locale(trimmed);
                }
            }
        }
        Self::En
    }
}

impl Default for Language {
    fn default() -> Self {
        Self::detect_system()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(default = "Language::detect_system")]
    pub language: Language,
    pub favorites: BTreeSet<String>,
    pub last_template: Option<String>,
    pub last_font: Option<String>,
    pub filmcraft_port: Option<u16>,
    pub filmcraft_token: Option<String>,
    pub effectcraft_port: Option<u16>,
    pub effectcraft_token: Option<String>,
    pub track: Option<String>,
    pub light_mode: bool,
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
    #[serde(default = "default_undo_limit")]
    pub undo_limit: usize,
    pub ai_onboarding_dismissed: bool,
    pub ai_model_tier: AiModelTier,
    pub ai_accel: AiAccelMode,
    pub ai_allow_system_fonts: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::detect_system(),
            favorites: BTreeSet::new(),
            last_template: None,
            last_font: None,
            filmcraft_port: None,
            filmcraft_token: None,
            effectcraft_port: None,
            effectcraft_token: None,
            track: None,
            light_mode: false,
            reduce_motion: false,
            reduce_transparency: false,
            undo_limit: DEFAULT_UNDO_LIMIT,
            ai_onboarding_dismissed: false,
            ai_model_tier: AiModelTier::Balanced,
            ai_accel: AiAccelMode::Auto,
            ai_allow_system_fonts: false,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("cadence")
}

pub fn data_dir() -> PathBuf {
    if Path::new("/.flatpak-info").exists() {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local/share/cadence");
        }
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("cadence")
}

impl Config {
    pub fn load_from(dir: &Path) -> Config {
        let mut cfg: Config = std::fs::read(dir.join("config.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        cfg.undo_limit = cfg.undo_limit.clamp(MIN_UNDO_LIMIT, MAX_UNDO_LIMIT);
        cfg
    }
    pub fn save_to(&self, dir: &Path) -> Result<(), CoreError> {
        let bytes = serde_json::to_vec_pretty(self)?;
        std::fs::create_dir_all(dir)?;
        write_atomic(&dir.join("config.json"), &bytes, true)
    }
}

fn write_atomic(path: &Path, bytes: &[u8], private: bool) -> Result<(), CoreError> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    #[cfg(unix)]
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temp = parent.join(format!(".cadence-{}-{}.tmp", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
    let result = (|| -> Result<(), CoreError> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(if private { 0o600 } else { std::fs::metadata(path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o666) });
        #[cfg(not(unix))]
        let _ = private;
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() { let _ = std::fs::remove_file(&temp); }
    result
}

fn safe_name(name: &str) -> String {
    let mut result = String::new();
    for c in name.trim().chars() {
        let c = if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' };
        if result.len() + c.len_utf8() > 100 { break; }
        result.push(c);
    }
    result.trim().to_string()
}

fn preset_path(dir: &Path, name: &str) -> Result<Option<PathBuf>, CoreError> {
    let entries = match std::fs::read_dir(dir.join("presets")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") { continue; }
        let bytes = std::fs::read(&path)?;
        if serde_json::from_slice::<Preset>(&bytes).ok().is_some_and(|preset| preset.name == name) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

fn validate_preset(preset: &Preset) -> Result<(), CoreError> {
    if preset.name.trim().is_empty() || templates::find(&preset.template).is_none() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "preset requires a name and a valid template").into());
    }
    Ok(())
}

pub fn unique_preset_name(presets: &[Preset], base: &str, suffix: &str) -> String {
    let mut index = 1usize;
    loop {
        let name = if index == 1 { format!("{base} ({suffix})") } else { format!("{base} ({suffix} {index})") };
        if presets.iter().all(|preset| preset.name != name) { return name; }
        index += 1;
    }
}

pub fn list_presets(dir: &Path) -> Vec<Preset> {
    let mut out: Vec<Preset> = std::fs::read_dir(dir.join("presets"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .filter_map(|e| std::fs::read(e.path()).ok())
        .filter_map(|b| serde_json::from_slice(&b).ok())
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn save_preset(dir: &Path, preset: &Preset) -> Result<(), CoreError> {
    use std::io::Write;
    validate_preset(preset)?;
    let d = dir.join("presets");
    std::fs::create_dir_all(&d)?;
    let bytes = serde_json::to_vec_pretty(preset)?;
    if let Some(path) = preset_path(dir, &preset.name)? {
        write_atomic(&path, &bytes, false)?;
        return Ok(());
    }
    let base = safe_name(&preset.name);
    for index in 1u64.. {
        let file = if index == 1 { format!("{base}.json") } else { format!("{base}-{index}.json") };
        let path = d.join(file);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(&bytes).and_then(|_| f.sync_all()) {
                    drop(f);
                    let _ = std::fs::remove_file(path);
                    return Err(e.into());
                }
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

pub fn delete_preset(dir: &Path, name: &str) -> Result<(), CoreError> {
    if let Some(p) = preset_path(dir, name)? {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

pub fn export_preset(preset: &Preset, path: &Path) -> Result<(), CoreError> {
    std::fs::write(path, serde_json::to_vec_pretty(preset)?)?;
    Ok(())
}

pub fn import_preset(path: &Path) -> Result<Preset, CoreError> {
    let preset = serde_json::from_slice(&std::fs::read(path)?)?;
    validate_preset(&preset)?;
    Ok(preset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cc-test-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn clip(editor: &str, id: u64) -> ClipRef {
        ClipRef { editor: editor.into(), item: id.into(), clip: id.into(), hash: "hash".into(), path: "clip.mov".into(), track: "1".into(), start: 5.0, source_start: Some(1.0), target_id: None, editor_project_path: None }
    }

    #[test]
    fn full_srt_edit_keeps_cue_identity_style_and_editor_clips() {
        let mut p = Project::default();
        let a = p.add_cue(1.0, 2.0, "first");
        let b = p.add_cue(3.0, 4.0, "second");
        p.cues[0].template = Some("wave".into());
        p.clips.insert(a, clip("FilmCraft", 10));
        p.insert_clip(a, clip("EffectCraft", 20));
        assert_eq!(p.replace_srt("1\n00:00:01,500 --> 00:00:02,500\nedited\n\n2\n00:00:03,000 --> 00:00:04,000\nsecond\n").unwrap(), 0);
        assert_eq!(p.cues.iter().map(|c| c.id).collect::<Vec<_>>(), [a, b]);
        assert_eq!(p.cues[0].template.as_deref(), Some("wave"));
        assert_eq!(p.clip("FilmCraft", a).unwrap().clip, 10);
        assert_eq!(p.clip("EffectCraft", a).unwrap().clip, 20);
        let path = tmp("edit").join("project.ccproj");
        p.save(&path).unwrap();
        let loaded = Project::load(&path).unwrap();
        assert_eq!(loaded.clip("FilmCraft", a).unwrap().clip, 10);
        assert_eq!(loaded.clip("EffectCraft", a).unwrap().clip, 20);
    }

    #[test]
    fn ambiguous_srt_edits_do_not_reattach_existing_clips() {
        let mut p = Project::default();
        let a = p.add_cue(1.0, 2.0, "one");
        p.add_cue(1.0, 2.0, "two");
        p.insert_clip(a, clip("FilmCraft", 10));
        let srt = "1\n00:00:01,000 --> 00:00:02,000\nnew\n\n2\n00:00:01,000 --> 00:00:02,000\nother\n";
        assert_eq!(p.replace_srt(srt).unwrap(), 1);
        assert!(p.cues.iter().all(|cue| cue.id != a));
        assert_eq!(p.clip("FilmCraft", a).unwrap().clip, 10);
    }

    #[test]
    fn project_roundtrip_and_srt() {
        let mut p = Project::default();
        assert_eq!(p.import_srt("1\n00:00:01,000 --> 00:00:02,000\nHi\n").unwrap(), 1);
        let d = tmp("proj");
        p.save(&d.join("a.ccproj")).unwrap();
        let q = Project::load(&d.join("a.ccproj")).unwrap();
        assert_eq!(q.cues, p.cues);
        assert!(q.export_srt().contains("Hi"));
    }

    #[test]
    fn old_project_cannot_reuse_cue_or_orphaned_clip_ids() {
        let mut p = Project::default();
        p.add_cue(0.0, 1.0, "original");
        p.insert_clip(10, clip("FilmCraft", 42));
        p.clips.insert(12, clip("EffectCraft", 43));
        let mut json = serde_json::to_value(&p).unwrap();
        json.as_object_mut().unwrap().remove("next_id");
        let path = tmp("old-id").join("project.ccproj");
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        let mut loaded = Project::load(&path).unwrap();
        assert_eq!(loaded.add_cue(1.0, 2.0, "new"), 13);
        assert!(loaded.clip("FilmCraft", 13).is_none());
        loaded.next_id = 10;
        assert_eq!(loaded.add_cue(2.0, 3.0, "another"), 11);
        assert_eq!(loaded.add_cue(3.0, 4.0, "third"), 14);
    }

    #[test]
    fn duplicate_cue_ids_are_rejected_on_load() {
        let mut p = Project::default();
        p.add_cue(0.0, 1.0, "one");
        p.cues.push(p.cues[0].clone());
        let path = tmp("duplicate-id").join("project.ccproj");
        std::fs::write(&path, serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(Project::load(&path).unwrap_err().to_string().contains("duplicate"));
    }

    #[test]
    fn allocation_wraps_without_reusing_existing_ids() {
        let mut p = Project::default();
        p.add_cue(0.0, 1.0, "one");
        p.next_id = u64::MAX;
        assert_eq!(p.add_cue(1.0, 2.0, "max"), u64::MAX);
        assert_eq!(p.add_cue(2.0, 3.0, "next"), 2);
    }

    #[test]
    fn presets_roundtrip() {
        let d = tmp("preset");
        let pr = Preset { name: "My preset".into(), template: "wave".into(), style: Style::default() };
        save_preset(&d, &pr).unwrap();
        assert_eq!(list_presets(&d), vec![pr.clone()]);
        let f = d.join("x.json");
        export_preset(&pr, &f).unwrap();
        assert_eq!(import_preset(&f).unwrap(), pr);
        delete_preset(&d, "My preset").unwrap();
        assert!(list_presets(&d).is_empty());
    }

    #[test]
    fn preset_names_with_same_filename_do_not_overwrite_each_other() {
        let d = tmp("preset-collision");
        let first = Preset { name: "A/B".into(), template: "wave".into(), style: Style::default() };
        let second = Preset { name: "A?B".into(), template: "typewriter".into(), style: Style::default() };
        save_preset(&d, &first).unwrap();
        save_preset(&d, &second).unwrap();
        assert_eq!(list_presets(&d).len(), 2);
        let mut updated = first.clone();
        updated.style.size = 180.0;
        save_preset(&d, &updated).unwrap();
        let saved = list_presets(&d);
        assert!(saved.contains(&updated));
        assert!(saved.contains(&second));
        delete_preset(&d, &first.name).unwrap();
        assert_eq!(list_presets(&d), vec![second]);
    }

    #[test]
    fn preset_copies_and_imports_get_distinct_names() {
        let base = Preset { name: "Title".into(), template: "wave".into(), style: Style::default() };
        let mut presets = vec![base.clone()];
        let first = unique_preset_name(&presets, &base.name, "copy");
        assert_eq!(first, "Title (copy)");
        presets.push(Preset { name: first, ..base.clone() });
        assert_eq!(unique_preset_name(&presets, &base.name, "copy"), "Title (copy 2)");
        assert_eq!(unique_preset_name(&presets, &base.name, "imported"), "Title (imported)");
        let d = tmp("preset-invalid");
        let invalid = Preset { template: "missing".into(), ..base };
        let f = d.join("invalid.json");
        std::fs::write(&f, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(import_preset(&f).is_err());
        assert!(save_preset(&d, &invalid).is_err());
    }

    #[test]
    fn hash_changes_with_text_and_style() {
        let mut p = Project::default();
        p.add_cue(0.0, 2.0, "a");
        let c1 = p.cues[0].clone();
        let h1 = p.cue_hash(&c1, 1920, 1080, 30.0);
        let mut c2 = c1.clone();
        c2.text = "b".into();
        assert_ne!(h1, p.cue_hash(&c2, 1920, 1080, 30.0));
        assert_eq!(h1, p.cue_hash(&c1, 1920, 1080, 30.0));
    }

    #[test]
    fn config_roundtrip() {
        let d = tmp("cfg");
        let mut c = Config::default();
        c.favorites.insert("wave".into());
        c.last_font = Some("Poppins".into());
        c.save_to(&d).unwrap();
        assert!(Config::load_from(&d).favorites.contains("wave"));
        assert_eq!(Config::load_from(&d).last_font.as_deref(), Some("Poppins"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = d.join("config.json");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            c.save_to(&d).unwrap();
            assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn bridge_gaps_splits_empty_intervals_at_midpoint() {
        let mut p = Project::default();
        p.add_cue_with_words(
            0.0,
            1.0,
            "hello",
            vec![CueWord { word: "hello".into(), start: 0.0, end: 1.0, emphasis: false, style: Default::default(), full_style: None }],
        );
        p.add_cue_with_words(
            3.0,
            4.0,
            "world again",
            vec![
                CueWord { word: "world".into(), start: 0.0, end: 0.4, emphasis: false, style: Default::default(), full_style: None },
                CueWord { word: "again".into(), start: 0.5, end: 1.0, emphasis: false, style: Default::default(), full_style: None },
            ],
        );
        // Large silence (> 4s) should not be bridged
        p.add_cue(12.0, 13.0, "later");

        let closed = p.bridge_gaps(DEFAULT_MAX_GAP_BRIDGE_SEC);
        assert_eq!(closed, 1);
        assert!((p.cues[0].start - 0.0).abs() < 1e-6);
        assert!((p.cues[0].end - 2.0).abs() < 1e-6);
        assert!((p.cues[1].start - 2.0).abs() < 1e-6);
        assert!((p.cues[1].end - 4.0).abs() < 1e-6);
        // First word starts at new cue start (0.0); second word shifts by +1.0s to stay synced at 3.5s absolute
        assert!((p.cues[1].words[0].start - 0.0).abs() < 1e-5);
        assert!((p.cues[1].words[0].end - 1.4).abs() < 1e-5);
        assert!((p.cues[1].words[1].start - 1.5).abs() < 1e-5);
        assert!((p.cues[1].words[1].end - 2.0).abs() < 1e-5);
        // Distant cue remains untouched
        assert!((p.cues[2].start - 12.0).abs() < 1e-6);
    }

    #[test]
    fn language_from_locale_parses_portuguese_and_defaults_to_english() {
        assert_eq!(Language::from_locale("pt_BR.UTF-8"), Language::Pt);
        assert_eq!(Language::from_locale("pt-PT"), Language::Pt);
        assert_eq!(Language::from_locale("pt"), Language::Pt);
        assert_eq!(Language::from_locale("en_US.UTF-8"), Language::En);
        assert_eq!(Language::from_locale("C"), Language::En);
        assert_eq!(Language::from_locale("fr_FR"), Language::En);
    }

    #[test]
    fn config_language_serialization_roundtrip() {
        let mut cfg = Config::default();
        cfg.language = Language::Pt;
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("\"language\":\"pt\""));
        let decoded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.language, Language::Pt);

        cfg.language = Language::En;
        let json_en = serde_json::to_string(&cfg).unwrap();
        assert!(json_en.contains("\"language\":\"en\""));
        let decoded_en: Config = serde_json::from_str(&json_en).unwrap();
        assert_eq!(decoded_en.language, Language::En);
    }
}
