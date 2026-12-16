//! Local word-level audio transcription engine (faster-whisper via host Python venv)
//! with JSON transcript history persistence and flexible cue grouping.

use captions_client::AudioTrackInfo;
use captions_core::project::CueWord;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhisperModel {
    Light,
    Balanced,
    Accurate,
}

impl WhisperModel {
    pub const ALL: [Self; 3] = [Self::Light, Self::Balanced, Self::Accurate];

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Light => "Light - faster-whisper-small",
            Self::Balanced => "Balanced - faster-whisper-medium",
            Self::Accurate => "Accurate - faster-whisper-large-v3",
        }
    }

    pub fn model_id(self) -> &'static str {
        match self {
            Self::Light => "small",
            Self::Balanced => "medium",
            Self::Accurate => "large-v3",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CueGrouping {
    WordByWord,
    ShortPhrases,
    Segments,
}

impl CueGrouping {
    pub fn label(self) -> &'static str {
        match self {
            Self::WordByWord => "Word",
            Self::ShortPhrases => "Phrases",
            Self::Segments => "Blocks",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WordTiming {
    pub word: String,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub probability: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TranscriptSegment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<WordTiming>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TranscriptRecord {
    pub id: String,
    pub created_at: String,
    pub audio_path: String,
    pub audio_name: String,
    pub model_tier: String,
    pub model_id: String,
    pub language: String,
    pub duration: f64,
    pub segments: Vec<TranscriptSegment>,
}

impl TranscriptRecord {
    pub fn total_words(&self) -> usize {
        self.segments.iter().map(|s| s.words.len()).sum()
    }

    pub fn all_words(&self) -> Vec<&WordTiming> {
        self.segments.iter().flat_map(|s| s.words.iter()).collect()
    }
}

#[derive(Deserialize)]
struct WorkerOutput {
    language: String,
    duration: f64,
    segments: Vec<TranscriptSegment>,
}

pub fn history_dir() -> PathBuf {
    captions_core::project::data_dir().join("transcripts")
}

pub fn list_history(dir: &Path) -> Vec<TranscriptRecord> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut records = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(rec) = serde_json::from_slice::<TranscriptRecord>(&bytes) {
                records.push(rec);
            }
        }
    }
    // Newest first (IDs start with epoch millis)
    records.sort_by(|a, b| b.id.cmp(&a.id));
    records
}

pub fn save_history(dir: &Path, record: &TranscriptRecord) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", record.id));
    let bytes = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

pub fn delete_history(dir: &Path, id: &str) -> Result<(), String> {
    let path = dir.join(format!("{id}.json"));
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Cue generated from a transcript, carrying exact per-word spoken timings relative to `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<CueWord>,
}

/// Convert a word-timed transcript into `TimedCue`s with exact per-word relative timestamps.
pub fn timed_cues_from_transcript(record: &TranscriptRecord, grouping: CueGrouping) -> Vec<TimedCue> {
    let mut cues = match grouping {
        CueGrouping::WordByWord => {
            let mut out = Vec::new();
            for seg in &record.segments {
                if seg.words.is_empty() {
                    let t = seg.text.trim();
                    if !t.is_empty() {
                        let start = seg.start.max(0.0);
                        let end = seg.end.max(start + 0.1);
                        out.push(TimedCue { start, end, text: t.to_string(), words: Vec::new() });
                    }
                } else {
                    for w in &seg.words {
                        let t = w.word.trim();
                        if !t.is_empty() {
                            let start = w.start.max(0.0);
                            let end = w.end.max(start + 0.08);
                            out.push(TimedCue {
                                start,
                                end,
                                text: t.to_string(),
                                words: vec![CueWord {
                                    word: t.to_string(),
                                    start: 0.0,
                                    end: (end - start) as f32,
                                    emphasis: false,
                                    style: Default::default(),
                                    full_style: None,
                                }],
                            });
                        }
                    }
                }
            }
            out
        }
        CueGrouping::ShortPhrases => {
            const MAX_WORDS: usize = 3;
            const PAUSE_GAP_SEC: f64 = 0.45;
            let words = record.all_words();
            if words.is_empty() {
                return timed_cues_from_transcript(record, CueGrouping::Segments);
            }
            let mut out = Vec::new();
            let mut buf: Vec<&WordTiming> = Vec::new();

            let flush = |buf: &mut Vec<&WordTiming>, out: &mut Vec<TimedCue>| {
                if buf.is_empty() {
                    return;
                }
                let start = buf.first().unwrap().start.max(0.0);
                let end = buf.last().unwrap().end.max(start + 0.1);
                let cue_words: Vec<CueWord> = buf
                    .iter()
                    .filter_map(|w| {
                        let t = w.word.trim();
                        if t.is_empty() {
                            None
                        } else {
                            let ws = (w.start - start).max(0.0) as f32;
                            let we = (w.end - start).max(ws as f64 + 0.06) as f32;
                            Some(CueWord { word: t.to_string(), start: ws, end: we, emphasis: false, style: Default::default(), full_style: None })
                        }
                    })
                    .collect();
                let text = cue_words.iter().map(|w| w.word.as_str()).collect::<Vec<_>>().join(" ");
                if !text.is_empty() {
                    out.push(TimedCue { start, end, text, words: cue_words });
                }
                buf.clear();
            };

            for w in words {
                if w.word.trim().is_empty() {
                    continue;
                }
                if let Some(prev) = buf.last() {
                    let gap = w.start - prev.end;
                    let prev_ends_sentence = prev.word.trim_end().ends_with(['.', '!', '?', ';', ':']);
                    if gap >= PAUSE_GAP_SEC || prev_ends_sentence || buf.len() >= MAX_WORDS {
                        flush(&mut buf, &mut out);
                    }
                }
                buf.push(w);
            }
            flush(&mut buf, &mut out);
            out
        }
        CueGrouping::Segments => record
            .segments
            .iter()
            .filter_map(|s| {
                let t = s.text.trim();
                if t.is_empty() {
                    return None;
                }
                let start = s.start.max(0.0);
                let end = s.end.max(start + 0.1);
                let cue_words: Vec<CueWord> = s
                    .words
                    .iter()
                    .filter_map(|w| {
                        let wt = w.word.trim();
                        if wt.is_empty() {
                            None
                        } else {
                            let ws = (w.start - start).max(0.0) as f32;
                            let we = (w.end - start).max(ws as f64 + 0.06) as f32;
                            Some(CueWord { word: wt.to_string(), start: ws, end: we, emphasis: false, style: Default::default(), full_style: None })
                        }
                    })
                    .collect();
                Some(TimedCue { start, end, text: t.to_string(), words: cue_words })
            })
            .collect(),
    };
    bridge_timed_cue_gaps(&mut cues, captions_core::project::DEFAULT_MAX_GAP_BRIDGE_SEC);
    cues
}

/// Close empty timecode gaps (`<= max_gap_sec`) between consecutive transcribed cues by meeting
/// at the midpoint (`prev.end = mid`, `next.start = mid`), keeping word timings consistent.
fn bridge_timed_cue_gaps(cues: &mut [TimedCue], max_gap_sec: f64) {
    if cues.len() < 2 || !max_gap_sec.is_finite() || max_gap_sec <= 0.0 {
        return;
    }
    for i in 0..cues.len() - 1 {
        let end_a = cues[i].end;
        let start_b = cues[i + 1].start;
        let gap = start_b - end_a;
        if gap > 1e-4 && gap <= max_gap_sec {
            let mid = (end_a + start_b) * 0.5;
            let shift = (start_b - mid) as f32;
            cues[i].end = mid;
            let next = &mut cues[i + 1];
            next.start = mid;
            for (wi, w) in next.words.iter_mut().enumerate() {
                w.end += shift;
                if wi == 0 {
                    w.start = 0.0;
                } else {
                    w.start += shift;
                }
            }
        }
    }
}

/// Convert a word-timed transcript into `(start, end, text)` cues according to the chosen grouping.
pub fn cues_from_transcript(record: &TranscriptRecord, grouping: CueGrouping) -> Vec<(f64, f64, String)> {
    timed_cues_from_transcript(record, grouping)
        .into_iter()
        .map(|c| (c.start, c.end, c.text))
        .collect()
}

const PYTHON_WORKER: &str = r#"
import ctypes, glob, json, os, site, sys

# Preload pip-installed NVIDIA CUDA libraries (cublas/cudnn) if present in the venv
# so ctranslate2 can use GPU acceleration without requiring system-wide LD_LIBRARY_PATH.
for sp in site.getsitepackages() + [site.getusersitepackages()]:
    for sub in ("nvidia/cublas/lib", "nvidia/cudnn/lib"):
        lib_dir = os.path.join(sp, sub)
        if os.path.isdir(lib_dir):
            for pattern in ("libcublasLt.so.*", "libcublas.so.*", "libcudnn*.so.*"):
                for so_path in sorted(glob.glob(os.path.join(lib_dir, pattern))):
                    try:
                        ctypes.CDLL(so_path, mode=ctypes.RTLD_GLOBAL)
                    except OSError:
                        pass

from faster_whisper import WhisperModel
import ctranslate2

audio_path = sys.argv[1]
model_id = sys.argv[2]
lang_arg = sys.argv[3]
language = None if (not lang_arg or lang_arg == "auto") else lang_arg

use_cuda = False
try:
    use_cuda = ctranslate2.get_cuda_device_count() > 0
except Exception:
    use_cuda = False

def run_pass(device, compute_type):
    print(f"PROGRESS:0.05:Loading model {model_id} ({device})...", file=sys.stderr, flush=True)
    model = WhisperModel(model_id, device=device, compute_type=compute_type)
    print(f"PROGRESS:0.15:Transcribing audio ({device})...", file=sys.stderr, flush=True)
    segments_iter, info = model.transcribe(
        audio_path,
        language=language,
        word_timestamps=True,
        vad_filter=True,
    )
    duration = float(getattr(info, "duration", 0.0) or 0.0)
    detected_lang = str(getattr(info, "language", "") or language or "auto")
    segments = []
    for seg in segments_iter:
        words = []
        if seg.words:
            for w in seg.words:
                txt = (w.word or "").strip()
                if txt:
                    words.append({
                        "word": txt,
                        "start": round(float(w.start), 3),
                        "end": round(float(w.end), 3),
                        "probability": round(float(getattr(w, "probability", 1.0) or 1.0), 3),
                    })
        segments.append({
            "start": round(float(seg.start), 3),
            "end": round(float(seg.end), 3),
            "text": (seg.text or "").strip(),
            "words": words,
        })
        if duration > 0.0:
            pct = min(0.98, 0.15 + 0.83 * (float(seg.end) / duration))
        else:
            pct = 0.5
        snippet = (seg.text or "").strip().replace("\n", " ")[:48]
        print(f"PROGRESS:{pct:.3f}:{snippet}", file=sys.stderr, flush=True)
    return detected_lang, duration, segments

if use_cuda:
    try:
        detected_lang, duration, segments = run_pass("cuda", "float16")
    except Exception as exc:
        print(f"PROGRESS:0.08:CUDA unavailable ({exc}); falling back to CPU...", file=sys.stderr, flush=True)
        detected_lang, duration, segments = run_pass("cpu", "int8")
else:
    detected_lang, duration, segments = run_pass("cpu", "int8")

print("PROGRESS:1.00:Transcription complete", file=sys.stderr, flush=True)
print(json.dumps({
    "language": detected_lang,
    "duration": round(duration, 3),
    "segments": segments,
}, ensure_ascii=False), flush=True)
"#;

fn detect_python_candidates() -> Vec<String> {
    let mut list = Vec::new();
    if let Ok(custom) = std::env::var("CADENCE_WHISPER_PYTHON") {
        if !custom.trim().is_empty() {
            list.push(custom);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let venv = PathBuf::from(home).join(".local/share/whisper-transcribe-venv/bin/python3");
        list.push(venv.to_string_lossy().into_owned());
    }
    list.push("python3".to_string());
    list
}

fn format_timestamp_now() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    // Compact sortable ID + readable UTC-ish/local-friendly stamp via civil conversion
    let id = format!("{millis:016}");
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let (y, mo, d) = civil_from_days(days);
    let created = format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}");
    (id, created)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

struct TempFileGuard(Option<PathBuf>);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// When running inside Flatpak, files picked via xdg-desktop-portal live under `/run/user/<uid>/doc/...`
/// which is mounted only inside the sandbox and cannot be opened by `flatpak-spawn --host`.
/// Stage such files into `~/.local/share/cadence/tmp-audio/` (shared between sandbox and host).
fn stage_audio_for_host(audio_path: &Path, in_flatpak: bool) -> Result<(PathBuf, TempFileGuard), String> {
    if !in_flatpak {
        return Ok((audio_path.to_path_buf(), TempFileGuard(None)));
    }
    let s = audio_path.to_string_lossy();
    let is_portal_path = s.starts_with("/run/user/") && s.contains("/doc/");
    if !is_portal_path {
        return Ok((audio_path.to_path_buf(), TempFileGuard(None)));
    }
    if !audio_path.exists() {
        return Err(format!("audio file not found: {}", audio_path.display()));
    }
    let tmp_dir = captions_core::project::data_dir().join("tmp-audio");
    std::fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("could not create temporary audio folder: {e}"))?;
    let ext = audio_path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 8)
        .unwrap_or("audio");
    let (id, _) = format_timestamp_now();
    let staged = tmp_dir.join(format!("transcribe-{id}.{ext}"));
    std::fs::copy(audio_path, &staged)
        .map_err(|e| format!("failed to prepare audio file for transcription: {e}"))?;
    Ok((staged.clone(), TempFileGuard(Some(staged))))
}

/// Run local word-level transcription via faster-whisper, streaming progress callbacks `(0.0..=1.0, status)`.
pub fn run_transcription(
    audio_path: &Path,
    model: WhisperModel,
    language: &str,
    mut on_progress: impl FnMut(f32, String),
) -> Result<TranscriptRecord, String> {
    let in_flatpak = Path::new("/.flatpak-info").exists();
    if !in_flatpak && !audio_path.exists() {
        return Err(format!("audio file not found: {}", audio_path.display()));
    }
    let (host_audio_path, _guard) = stage_audio_for_host(audio_path, in_flatpak)?;
    let audio_str = host_audio_path.to_string_lossy().into_owned();
    let orig_audio_str = audio_path.to_string_lossy().into_owned();
    let lang_arg = if language.trim().is_empty() { "auto" } else { language.trim() };

    let mut last_err = String::from("no Python interpreter with faster-whisper found");

    for py in detect_python_candidates() {
        // When not in flatpak, skip missing explicit paths quickly
        if !in_flatpak && py.contains('/') && !Path::new(&py).exists() {
            continue;
        }

        let mut cmd = if in_flatpak {
            let mut c = Command::new("flatpak-spawn");
            c.arg("--host").arg(&py);
            c
        } else {
            Command::new(&py)
        };

        cmd.arg("-c")
            .arg(PYTHON_WORKER)
            .arg(&audio_str)
            .arg(model.model_id())
            .arg(lang_arg)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                last_err = format!("failed to launch {py}: {e}");
                continue;
            }
        };

        let stderr = child.stderr.take().ok_or("missing worker stderr")?;
        let mut stdout = child.stdout.take().ok_or("missing worker stdout")?;

        let stdout_handle = std::thread::spawn(move || {
            let mut buf = String::new();
            let _ = std::io::Read::read_to_string(&mut stdout, &mut buf);
            buf
        });

        let mut err_lines = Vec::new();
        let mut saw_progress = false;
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("PROGRESS:") {
                saw_progress = true;
                if let Some((pct_s, msg)) = rest.split_once(':') {
                    if let Ok(pct) = pct_s.parse::<f32>() {
                        on_progress(pct.clamp(0.0, 1.0), msg.to_string());
                    }
                }
            } else if !line.trim().is_empty() {
                err_lines.push(line);
            }
        }

        let status = child.wait().map_err(|e| e.to_string())?;
        let stdout_text = stdout_handle.join().unwrap_or_default();

        if !status.success() {
            // Prefer the final exception line (e.g. `FileNotFoundError: ...`) so the toast shows the actual cause.
            let summary = err_lines
                .iter()
                .rev()
                .find(|l| !l.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| format!("{py} exited with {status}"));
            last_err = summary;
            // If this interpreter already loaded faster-whisper and started running, don't mask the real error
            // by falling back to system python3 without faster-whisper.
            if saw_progress {
                break;
            }
            continue;
        }

        let parsed: WorkerOutput = serde_json::from_str(stdout_text.trim())
            .map_err(|e| format!("invalid transcriber output: {e}"))?;

        let (id, created_at) = format_timestamp_now();
        let audio_name = audio_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("audio")
            .to_string();

        return Ok(TranscriptRecord {
            id,
            created_at,
            audio_path: orig_audio_str,
            audio_name,
            model_tier: model.display_label().to_string(),
            model_id: model.model_id().to_string(),
            language: parsed.language,
            duration: parsed.duration,
            segments: parsed.segments,
        });
    }

    Err(format!("Transcription failed: {last_err}"))
}

/// Render a timeline audio track's clips (with exact trim & timeline placement) into a temporary
/// 16kHz mono WAV so word timestamps match the editor timeline 1:1, then transcribe it.
pub fn run_timeline_track_transcription(
    track: &AudioTrackInfo,
    model: WhisperModel,
    language: &str,
    mut on_progress: impl FnMut(f32, String),
) -> Result<TranscriptRecord, String> {
    if track.clips.is_empty() {
        return Err(format!("track '{}' has no audio clips with an accessible file", track.name));
    }

    // Fast path: single untrimmed clip -> transcribe directly and offset by timeline_start.
    if track.clips.len() == 1 {
        let clip = &track.clips[0];
        if clip.source_in <= 0.001 && clip.duration <= 0.0 {
            let mut rec = run_transcription(Path::new(&clip.path), model, language, on_progress)?;
            if clip.timeline_start > 0.0 {
                let off = clip.timeline_start;
                for seg in &mut rec.segments {
                    seg.start += off;
                    seg.end += off;
                    for w in &mut seg.words {
                        w.start += off;
                        w.end += off;
                    }
                }
                rec.duration += off;
            }
            rec.audio_name = format!("Timeline · {}", track.name);
            return Ok(rec);
        }
    }

    on_progress(0.03, format!("Extracting audio from track '{}'…", track.name));

    let in_flatpak = Path::new("/.flatpak-info").exists();
    let temp_dir = captions_core::project::data_dir().join("tmp");
    std::fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;
    let (uid, _) = format_timestamp_now();
    let wav_path = temp_dir.join(format!("track_{uid}.wav"));

    let mut cmd = if in_flatpak {
        let mut c = Command::new("flatpak-spawn");
        c.args(["--host", "ffmpeg"]);
        c
    } else {
        Command::new(captions_core::encode::ffmpeg_command())
    };
    cmd.args(["-y", "-loglevel", "error"]);

    let mut filters = Vec::new();
    let mut mix_inputs = Vec::new();
    for (idx, clip) in track.clips.iter().enumerate() {
        cmd.arg("-i").arg(&clip.path);
        let mut chain = format!("[{idx}:a]");
        if clip.source_in > 0.001 || clip.duration > 0.0 {
            if clip.duration > 0.0 {
                chain.push_str(&format!(
                    "atrim=start={:.3}:duration={:.3},asetpts=PTS-STARTPTS,",
                    clip.source_in.max(0.0),
                    clip.duration
                ));
            } else {
                chain.push_str(&format!("atrim=start={:.3},asetpts=PTS-STARTPTS,", clip.source_in.max(0.0)));
            }
        }
        let delay_ms = (clip.timeline_start.max(0.0) * 1000.0).round() as u64;
        if delay_ms > 0 {
            chain.push_str(&format!("adelay={delay_ms}:all=1,"));
        }
        chain.push_str(&format!("aresample=16000,aformat=channel_layouts=mono[a{idx}]"));
        filters.push(chain);
        mix_inputs.push(format!("[a{idx}]"));
    }

    let filter_complex = if mix_inputs.len() == 1 {
        format!("{};[a0]anull[aout]", filters.join(";"))
    } else {
        format!(
            "{};{}amix=inputs={}:duration=longest:normalize=0[aout]",
            filters.join(";"),
            mix_inputs.join(""),
            mix_inputs.len()
        )
    };

    cmd.args(["-filter_complex", &filter_complex, "-map", "[aout]", "-ac", "1", "-ar", "16000"])
        .arg(&wav_path);

    let output = cmd.output().map_err(|e| format!("failed to run ffmpeg to extract track: {e}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&wav_path);
        let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("could not extract audio from track '{}': {err_msg}", track.name));
    }

    let result = run_transcription(&wav_path, model, language, on_progress).map(|mut rec| {
        rec.audio_name = format!("Timeline · {}", track.name);
        rec.audio_path = track.clips.first().map(|c| c.path.clone()).unwrap_or_default();
        rec
    });
    let _ = std::fs::remove_file(&wav_path);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> TranscriptRecord {
        TranscriptRecord {
            id: "0000000000001000".into(),
            created_at: "2026-12-14 17:10".into(),
            audio_path: "/tmp/voice.wav".into(),
            audio_name: "voice.wav".into(),
            model_tier: WhisperModel::Balanced.display_label().into(),
            model_id: WhisperModel::Balanced.model_id().into(),
            language: "en".into(),
            duration: 3.0,
            segments: vec![TranscriptSegment {
                start: 0.0,
                end: 2.8,
                text: "Hello world. All good now".into(),
                words: vec![
                    WordTiming { word: "Hello".into(), start: 0.0, end: 0.4, probability: 0.99 },
                    WordTiming { word: "world.".into(), start: 0.42, end: 0.85, probability: 0.98 },
                    WordTiming { word: "All".into(), start: 1.0, end: 1.3, probability: 0.99 },
                    WordTiming { word: "good".into(), start: 1.32, end: 1.6, probability: 0.97 },
                    WordTiming { word: "now".into(), start: 2.3, end: 2.8, probability: 0.99 },
                ],
            }],
        }
    }

    #[test]
    fn groups_word_by_word_phrases_and_segments() {
        let rec = sample_record();
        let w = cues_from_transcript(&rec, CueGrouping::WordByWord);
        assert_eq!(w.len(), 5);
        assert_eq!(w[0].2, "Hello");
        assert_eq!(w[4].2, "now");

        let p = cues_from_transcript(&rec, CueGrouping::ShortPhrases);
        // Split after punctuation ("world.") and after pause > 0.45s ("good" -> "now")
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].2, "Hello world.");
        assert_eq!(p[1].2, "All good");
        assert_eq!(p[2].2, "now");

        let s = cues_from_transcript(&rec, CueGrouping::Segments);
        assert_eq!(s.len(), 1);

        // Verify midpoint gap bridging: "All good" (1.0..1.6) + "now" (2.3..2.8) -> meet at 1.95s
        assert!((p[1].1 - 1.95).abs() < 1e-6);
        assert!((p[2].0 - 1.95).abs() < 1e-6);
    }

    #[test]
    fn history_roundtrip_orders_newest_first() {
        let dir = std::env::temp_dir().join(format!("cadence-transcribe-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut a = sample_record();
        a.id = "0000000000001000".into();
        let mut b = sample_record();
        b.id = "0000000000002000".into();
        b.audio_name = "new.mp3".into();

        save_history(&dir, &a).unwrap();
        save_history(&dir, &b).unwrap();
        let list = list_history(&dir);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, b.id);
        assert_eq!(list[1].id, a.id);

        delete_history(&dir, &b.id).unwrap();
        assert_eq!(list_history(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
