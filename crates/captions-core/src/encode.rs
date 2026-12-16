//! ProRes 4444 (alpha) clip encoding through `ffmpeg`, GIF previews and PNG fallback.

use crate::project::CueWord;
use crate::render::{demultiply, frame_count, render_frame, render_frame_with_words, RenderSettings};
use crate::style::{AnimGranularity, Style};
use crate::templates::TemplateDef;
use crate::CoreError;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

pub fn ffmpeg_command() -> PathBuf {
    std::env::var_os("CADENCE_FFMPEG").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("ffmpeg"))
}

pub fn ffmpeg_available() -> bool {
    Command::new(ffmpeg_command()).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

fn validate(settings: RenderSettings, dur: f32) -> Result<(), CoreError> {
    if settings.width == 0 || settings.height == 0 || !settings.fps.is_finite() || settings.fps <= 0.0 || !dur.is_finite() || dur <= 0.0 {
        return Err(CoreError::InvalidRender("width, height, fps and duration must be positive and finite".into()));
    }
    if !(dur * settings.fps).is_finite() || (dur * settings.fps) as f64 > usize::MAX as f64 {
        return Err(CoreError::InvalidRender("frame count is too large".into()));
    }
    Ok(())
}

/// Render a cue as an alpha ProRes 4444 `.mov`. `progress(done, total)` is called per frame.
pub fn render_cue_mov(
    def: &TemplateDef,
    text: &str,
    style: &Style,
    settings: RenderSettings,
    dur: f32,
    out: &Path,
    progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    render_cue_mov_with_words(def, text, &[], style, settings, dur, out, progress)
}

/// Render a cue as an alpha ProRes 4444 `.mov`, synced to exact word-level timings.
pub fn render_cue_mov_with_words(
    def: &TemplateDef,
    text: &str,
    words: &[CueWord],
    style: &Style,
    settings: RenderSettings,
    dur: f32,
    out: &Path,
    progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    let workers = render_workers();
    render_cue_mov_with(&ffmpeg_command(), def, text, words, style, settings, dur, out, workers, workers, progress)
}

/// Render a cue as an alpha ProRes 4444 `.mov` with explicit concurrency limits
/// (used by multi-cue parallel exporters to avoid CPU oversubscription).
#[allow(clippy::too_many_arguments)]
pub fn render_cue_mov_with_words_tuned(
    def: &TemplateDef,
    text: &str,
    words: &[CueWord],
    style: &Style,
    settings: RenderSettings,
    dur: f32,
    out: &Path,
    frame_workers: usize,
    ffmpeg_threads: usize,
    progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    render_cue_mov_with(
        &ffmpeg_command(),
        def,
        text,
        words,
        style,
        settings,
        dur,
        out,
        frame_workers.max(1),
        ffmpeg_threads.max(1),
        progress,
    )
}

/// Recommended `(cue_workers, frame_workers_per_cue, ffmpeg_threads_per_cue)` for exporting `cue_count` cues.
pub fn parallel_export_plan(cue_count: usize) -> (usize, usize, usize) {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 32);
    if cue_count <= 1 {
        let w = cpus.clamp(1, 12);
        return (1, w, w);
    }
    let cue_workers = (cpus / 4).clamp(2, 4).min(cue_count);
    let per_cue = (cpus / cue_workers).clamp(1, 6);
    let ffmpeg_threads = per_cue.clamp(2, 6);
    (cue_workers, per_cue, ffmpeg_threads)
}

#[allow(clippy::too_many_arguments)]
fn render_cue_mov_with(
    ffmpeg: &Path,
    def: &TemplateDef,
    text: &str,
    words: &[CueWord],
    style: &Style,
    settings: RenderSettings,
    dur: f32,
    out: &Path,
    frame_workers: usize,
    ffmpeg_threads: usize,
    progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    validate(settings, dur)?;
    crate::render::validate_text(def, text, style, settings.width, settings.height).map_err(CoreError::InvalidRender)?;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let parent = out.parent().unwrap_or_else(|| Path::new("."));
    let tmp = loop {
        let path = parent.join(format!(".cadence-render-{}-{}.mov", std::process::id(), NEXT_TEMP.fetch_add(1, Ordering::Relaxed)));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            options.mode(std::fs::metadata(out).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o666));
        }
        match options.open(&path) {
            Ok(_) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    };
    let result = encode_to(ffmpeg, def, text, words, style, settings, dur, &tmp, frame_workers, ffmpeg_threads, progress)
        .and_then(|()| std::fs::rename(&tmp, out).map_err(CoreError::from));
    if result.is_err() { let _ = std::fs::remove_file(&tmp); }
    result
}

fn template_has_continuous_motion(id: &str, style: &Style) -> bool {
    matches!(
        id,
        "spotlight_sweep" | "rotating_word" | "wave" | "gradient_flow" | "extrude_3d" | "rgb_glitch"
    ) || (id == "typewriter" && style.f("cursor_blink", 2.0) > 0.0)
}

/// If the template produces identical frames once the entrance completes (until exit fade),
/// returns `(hold_start, out_start, out_dur)`.
fn static_hold_window(def: &TemplateDef, style: &Style, words: &[CueWord], dur: f32) -> Option<(f32, f32, f32)> {
    if template_has_continuous_motion(def.id, style) {
        return None;
    }
    if words.iter().any(|w| {
        w.full_style.is_some()
            || w.style
                .template
                .as_deref()
                .is_some_and(|id| template_has_continuous_motion(id, style))
    }) {
        return None;
    }
    let budget = style.timing_budget(dur);
    let speed = style.speed.max(0.05);
    let mut hold_start = budget.in_dur / speed;
    if !words.is_empty() {
        let last_word_end = words.iter().map(|w| w.end).fold(0.0f32, f32::max);
        hold_start = hold_start.max(last_word_end);
    } else if style.anim_granularity == AnimGranularity::ByWord {
        hold_start = hold_start.max((dur * 0.85).max(0.2));
    }
    hold_start += 1e-4;
    let out_start = if budget.out_dur > 0.0 { dur - budget.out_dur } else { dur + 1.0 };
    if hold_start < out_start {
        Some((hold_start, out_start, budget.out_dur))
    } else {
        None
    }
}

fn fade_straight_alpha(src: &[u8], dst: &mut [u8], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        dst.fill(0);
        return;
    }
    let scale = (a * 256.0).round() as u32;
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        let sa = s[3] as u32;
        if sa == 0 {
            d.copy_from_slice(&[0, 0, 0, 0]);
        } else {
            let na = ((sa * scale + 128) >> 8).min(255) as u8;
            if na == 0 {
                d.copy_from_slice(&[0, 0, 0, 0]);
            } else {
                d[0] = s[0];
                d[1] = s[1];
                d[2] = s[2];
                d[3] = na;
            }
        }
    }
}

fn render_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 12)
}

#[allow(clippy::too_many_arguments)]
fn encode_to(
    ffmpeg: &Path,
    def: &TemplateDef,
    text: &str,
    words: &[CueWord],
    style: &Style,
    settings: RenderSettings,
    dur: f32,
    out: &Path,
    frame_workers: usize,
    ffmpeg_threads: usize,
    mut progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    let mut child = Command::new(ffmpeg)
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .arg("-s")
        .arg(format!("{}x{}", settings.width, settings.height))
        .arg("-r")
        .arg(format!("{}", settings.fps))
        .args([
            "-i",
            "-",
            "-an",
            "-threads",
        ])
        .arg(ffmpeg_threads.max(1).to_string())
        .args([
            "-c:v",
            "prores_ks",
            "-profile:v",
            "4444",
            "-pix_fmt",
            "yuva444p10le",
            "-alpha_bits",
            "8",
            "-vendor",
            "apl0",
        ])
        .arg(out)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CoreError::Ffmpeg(format!("cannot start ffmpeg: {e}")))?;
    let mut stderr = child.stderr.take().expect("stderr");
    let stderr_reader = std::thread::spawn(move || -> std::io::Result<Vec<u8>> {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stderr.read(&mut buf)?;
            if n == 0 { break; }
            let remaining = 65_536usize.saturating_sub(kept.len());
            kept.extend_from_slice(&buf[..n.min(remaining)]);
        }
        Ok(kept)
    });
    let mut stdin = child.stdin.take().expect("stdin");
    let n = frame_count(dur, settings.fps);
    let workers = frame_workers.clamp(1, 12).min(n.max(1));
    let hold_win = static_hold_window(def, style, words, dur);

    // Pre-render the single hold frame once if the template is static after intro.
    let cached_hold: Option<Arc<Vec<u8>>> = hold_win.map(|(hold_start, _, _)| {
        let mut pm = render_frame_with_words(def, text, style, words, settings.width, settings.height, hold_start, dur);
        demultiply(pm.data_mut());
        Arc::new(pm.take())
    });

    // Pipeline: persistent worker threads render frames while writer thread streams to ffmpeg stdin
    // and recycles finished buffers back to workers to avoid repeated 8MB mmap/page-fault churn.
    let (tx, rx) = std::sync::mpsc::sync_channel::<Arc<Vec<u8>>>(workers.max(2));
    let (recycle_tx, recycle_rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(workers.max(2) * 2);
    let writer = std::thread::spawn(move || -> Option<std::io::Error> {
        while let Ok(frame) = rx.recv() {
            if let Err(error) = stdin.write_all(&frame) {
                return Some(error);
            }
            if let Ok(buf) = Arc::try_unwrap(frame) {
                let _ = recycle_tx.try_send(buf);
            }
        }
        drop(stdin);
        None
    });

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let abort = AtomicBool::new(false);
    let recycle_rx = std::sync::Mutex::new(recycle_rx);
    let (res_tx, res_rx) = std::sync::mpsc::sync_channel::<(usize, Arc<Vec<u8>>)>(workers.max(2) * 2);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            let res_tx = res_tx.clone();
            let next_ref = &next_idx;
            let abort_ref = &abort;
            let hold_ref = &cached_hold;
            let recycle_ref = &recycle_rx;
            scope.spawn(move || {
                loop {
                    if abort_ref.load(Ordering::Relaxed) {
                        break;
                    }
                    let fi = next_ref.fetch_add(1, Ordering::Relaxed);
                    if fi >= n {
                        break;
                    }
                    let t = fi as f32 / settings.fps;
                    let frame = if let (Some((hold_start, out_start, out_dur)), Some(hold_buf)) = (hold_win, hold_ref.as_ref()) {
                        if t >= hold_start && t <= out_start {
                            Arc::clone(hold_buf)
                        } else if t > out_start && out_dur > 0.0 {
                            let p_out = ((t - out_start) / out_dur).clamp(0.0, 1.0);
                            let a = (1.0 - crate::ease::in_out_cubic(p_out)).clamp(0.0, 1.0);
                            let mut faded = recycle_ref
                                .lock()
                                .ok()
                                .and_then(|rx| rx.try_recv().ok())
                                .filter(|v| v.len() == hold_buf.len())
                                .unwrap_or_else(|| vec![0u8; hold_buf.len()]);
                            fade_straight_alpha(hold_buf, &mut faded, a);
                            Arc::new(faded)
                        } else {
                            let mut pm = render_frame_with_words(def, text, style, words, settings.width, settings.height, t, dur);
                            demultiply(pm.data_mut());
                            Arc::new(pm.take())
                        }
                    } else {
                        let mut pm = render_frame_with_words(def, text, style, words, settings.width, settings.height, t, dur);
                        demultiply(pm.data_mut());
                        Arc::new(pm.take())
                    };
                    if res_tx.send((fi, frame)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(res_tx);

        let mut pending = std::collections::BTreeMap::<usize, Arc<Vec<u8>>>::new();
        let mut next_send = 0usize;
        let mut done = 0usize;
        'recv: while let Ok((fi, frame)) = res_rx.recv() {
            pending.insert(fi, frame);
            while let Some(ready) = pending.remove(&next_send) {
                if tx.send(ready).is_err() {
                    abort.store(true, Ordering::Relaxed);
                    break 'recv;
                }
                done += 1;
                next_send += 1;
                progress(done, n);
            }
        }
        drop(res_rx);
    });

    drop(tx);
    let write_error = writer.join().unwrap_or(None);
    let status = child.wait()?;
    let stderr = stderr_reader.join().map_err(|_| CoreError::Ffmpeg("failed to read ffmpeg output".into()))??;
    if !status.success() {
        let message = String::from_utf8_lossy(&stderr);
        return Err(CoreError::Ffmpeg(if message.trim().is_empty() { format!("ffmpeg exited with {status}") } else { message.trim().to_string() }));
    }
    if let Some(error) = write_error {
        return Err(CoreError::Ffmpeg(format!("failed to send all frames to ffmpeg: {error}")));
    }
    Ok(())
}

/// Fallback: PNG sequence `name_00001.png` in `dir`.
pub fn render_cue_png_sequence(def: &TemplateDef, text: &str, style: &Style, settings: RenderSettings, dur: f32, dir: &Path, name: &str) -> Result<(), CoreError> {
    render_cue_png_sequence_with_progress(def, text, style, settings, dur, dir, name, |_, _| {})
}

pub fn render_cue_png_sequence_with_progress(def: &TemplateDef, text: &str, style: &Style, settings: RenderSettings, dur: f32, dir: &Path, name: &str, progress: impl FnMut(usize, usize)) -> Result<(), CoreError> {
    render_cue_png_sequence_with_words(def, text, &[], style, settings, dur, dir, name, progress)
}

pub fn render_cue_png_sequence_with_words(def: &TemplateDef, text: &str, words: &[CueWord], style: &Style, settings: RenderSettings, dur: f32, dir: &Path, name: &str, progress: impl FnMut(usize, usize)) -> Result<(), CoreError> {
    render_cue_png_sequence_with_words_tuned(def, text, words, style, settings, dur, dir, name, render_workers(), progress)
}

#[allow(clippy::too_many_arguments)]
pub fn render_cue_png_sequence_with_words_tuned(
    def: &TemplateDef,
    text: &str,
    words: &[CueWord],
    style: &Style,
    settings: RenderSettings,
    dur: f32,
    dir: &Path,
    name: &str,
    max_workers: usize,
    mut progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    validate(settings, dur)?;
    crate::render::validate_text(def, text, style, settings.width, settings.height).map_err(CoreError::InvalidRender)?;
    std::fs::create_dir_all(dir)?;
    let total = frame_count(dur, settings.fps);
    let workers = max_workers.clamp(1, 12).min(total.max(1));
    let hold_win = static_hold_window(def, style, words, dur);
    let cached_hold_png: Option<Vec<u8>> = if let Some((hold_start, _, _)) = hold_win {
        let pm = render_frame_with_words(def, text, style, words, settings.width, settings.height, hold_start, dur);
        Some(pm.encode_png().map_err(|e| CoreError::Image(e.to_string()))?)
    } else {
        None
    };

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let abort = AtomicBool::new(false);
    let (res_tx, res_rx) = std::sync::mpsc::channel::<Result<(), CoreError>>();

    let mut first_err: Option<CoreError> = None;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let res_tx = res_tx.clone();
            let next_ref = &next_idx;
            let abort_ref = &abort;
            let hold_bytes = cached_hold_png.as_deref();
            scope.spawn(move || {
                loop {
                    if abort_ref.load(Ordering::Relaxed) {
                        break;
                    }
                    let fi = next_ref.fetch_add(1, Ordering::Relaxed);
                    if fi >= total {
                        break;
                    }
                    let ft = fi as f32 / settings.fps;
                    let out_path = dir.join(format!("{name}_{:05}.png", fi + 1));
                    let res = if let (Some((hold_start, out_start, _)), Some(png)) = (hold_win, hold_bytes) {
                        if ft >= hold_start && ft <= out_start {
                            std::fs::write(&out_path, png).map_err(CoreError::from)
                        } else {
                            let pm = render_frame_with_words(def, text, style, words, settings.width, settings.height, ft, dur);
                            pm.save_png(&out_path).map_err(|e| CoreError::Image(e.to_string()))
                        }
                    } else {
                        let pm = render_frame_with_words(def, text, style, words, settings.width, settings.height, ft, dur);
                        pm.save_png(&out_path).map_err(|e| CoreError::Image(e.to_string()))
                    };
                    let failed = res.is_err();
                    let _ = res_tx.send(res);
                    if failed {
                        abort_ref.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            });
        }
        drop(res_tx);

        let mut done = 0usize;
        while let Ok(res) = res_rx.recv() {
            match res {
                Ok(()) => {
                    done += 1;
                    progress(done, total);
                }
                Err(e) => {
                    abort.store(true, Ordering::Relaxed);
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }
    });
    if let Some(e) = first_err {
        return Err(e);
    }
    Ok(())
}

pub const PREVIEW_BG: [u8; 4] = [24, 26, 34, 255];
pub const PREVIEW_DURATION: f32 = 3.6;

/// Background mode for continuous overlay video rendering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayBackground {
    #[default]
    Alpha,
    Green,
    Black,
}

impl OverlayBackground {
    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s.trim().to_ascii_lowercase().as_str() {
            "alpha" | "transparent" | "rgba" => Ok(Self::Alpha),
            "green" | "chroma" | "chromakey" => Ok(Self::Green),
            "black" | "screen" => Ok(Self::Black),
            _ => Err(CoreError::InvalidRender(format!("invalid overlay background '{s}': expected alpha, green or black"))),
        }
    }

    pub fn fill_color(self) -> Option<[u8; 4]> {
        match self {
            Self::Alpha => None,
            Self::Green => Some([0, 255, 0, 255]),
            Self::Black => Some([0, 0, 0, 255]),
        }
    }
}

/// Render a single frame from a `Project` as a PNG file (ideal for visual inspection by AI agents).
///
/// If `cue_id` is `Some(id)`, `t` is interpreted as relative time (seconds) within that cue.
/// Otherwise `t` is absolute timeline time (seconds), compositing every cue active at `t`.
pub fn render_project_frame(
    project: &crate::project::Project,
    settings: RenderSettings,
    t: f64,
    cue_id: Option<u64>,
    out: &Path,
) -> Result<(), CoreError> {
    if settings.width == 0 || settings.height == 0 || !t.is_finite() || t < 0.0 {
        return Err(CoreError::InvalidRender("width, height must be positive and t must be finite >= 0".into()));
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let pm = if let Some(id) = cue_id {
        let cue = project
            .cues
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| CoreError::InvalidRender(format!("cue {id} not found")))?;
        let (def, style) = project.resolve(cue);
        let dur = cue.duration() as f32;
        let local_t = (t as f32).clamp(0.0, dur);
        render_frame_with_words(def, &cue.text, &style, &cue.words, settings.width, settings.height, local_t, dur)
    } else {
        compose_project_frame(project, settings.width, settings.height, t, OverlayBackground::Alpha)
    };
    pm.save_png(out).map_err(|e| CoreError::Image(e.to_string()))
}

fn compose_project_frame(
    project: &crate::project::Project,
    w: u32,
    h: u32,
    t: f64,
    bg: OverlayBackground,
) -> Pixmap {
    let mut canvas = Pixmap::new(w, h).expect("valid dimensions");
    if let Some([r, g, b, a]) = bg.fill_color() {
        canvas.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
    }
    for cue in &project.cues {
        if t >= cue.start && t < cue.end {
            let (def, style) = project.resolve(cue);
            let local_t = (t - cue.start) as f32;
            let dur = cue.duration() as f32;
            let frame = render_frame_with_words(def, &cue.text, &style, &cue.words, w, h, local_t, dur);
            canvas.draw_pixmap(0, 0, frame.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }
    canvas
}

/// Render an entire `Project` timeline (`0.0..=max_end`) as a single continuous overlay video.
/// Output codec is chosen from file extension (`.mov` -> ProRes 4444 alpha, `.webm` -> VP9 alpha,
/// `.mp4` -> H.264 with green/black background).
pub fn render_project_overlay(
    project: &crate::project::Project,
    settings: RenderSettings,
    bg: OverlayBackground,
    out: &Path,
    mut progress: impl FnMut(usize, usize),
) -> Result<(), CoreError> {
    if project.cues.is_empty() {
        return Err(CoreError::InvalidRender("project has no cues to render".into()));
    }
    let total_dur = project.cues.iter().map(|c| c.end).fold(0.0f64, f64::max) as f32;
    validate(settings, total_dur)?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let ext = out
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("mov")
        .to_ascii_lowercase();
    let effective_bg = if ext == "mp4" && bg == OverlayBackground::Alpha {
        OverlayBackground::Black
    } else {
        bg
    };

    let codec_args: Vec<&str> = match ext.as_str() {
        "webm" => vec!["-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", "24"],
        "mp4" => vec!["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-movflags", "+faststart"],
        _ => vec![
            "-c:v", "prores_ks", "-profile:v", "4444", "-pix_fmt", "yuva444p10le", "-alpha_bits", "8", "-vendor", "apl0",
        ],
    };

    let ffmpeg = ffmpeg_command();
    let mut child = Command::new(&ffmpeg)
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .arg("-s")
        .arg(format!("{}x{}", settings.width, settings.height))
        .arg("-r")
        .arg(format!("{}", settings.fps))
        .args(["-i", "-", "-an"])
        .args(&codec_args)
        .arg(out)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CoreError::Ffmpeg(format!("cannot start ffmpeg: {e}")))?;

    let mut stderr = child.stderr.take().expect("stderr");
    let stderr_reader = std::thread::spawn(move || -> std::io::Result<Vec<u8>> {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stderr.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let remaining = 65_536usize.saturating_sub(kept.len());
            kept.extend_from_slice(&buf[..n.min(remaining)]);
        }
        Ok(kept)
    });

    let mut stdin = child.stdin.take().expect("stdin");
    let total = frame_count(total_dur, settings.fps);
    let workers = render_workers().min(total.max(1));

    // Cache a single empty background frame for silent gaps between cues.
    let empty_frame: Arc<Vec<u8>> = {
        let mut pm = Pixmap::new(settings.width, settings.height).unwrap();
        if let Some([r, g, b, a]) = effective_bg.fill_color() {
            pm.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
        }
        demultiply(pm.data_mut());
        Arc::new(pm.take())
    };

    // Precompute static hold windows + lazy hold-frame cache per cue so steady single-cue spans skip re-rendering.
    let cue_holds: Vec<(Option<(f32, f32, f32)>, std::sync::OnceLock<Arc<Vec<u8>>>)> = project
        .cues
        .iter()
        .map(|cue| {
            let (def, style) = project.resolve(cue);
            let win = static_hold_window(def, &style, &cue.words, cue.duration() as f32);
            (win, std::sync::OnceLock::new())
        })
        .collect();

    let (tx, rx) = std::sync::mpsc::sync_channel::<Arc<Vec<u8>>>(workers.max(2));
    let writer = std::thread::spawn(move || -> Option<std::io::Error> {
        while let Ok(frame) = rx.recv() {
            if let Err(error) = stdin.write_all(&frame) {
                return Some(error);
            }
        }
        drop(stdin);
        None
    });

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let abort = AtomicBool::new(false);
    let (res_tx, res_rx) = std::sync::mpsc::sync_channel::<(usize, Arc<Vec<u8>>)>(workers.max(2) * 2);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            let res_tx = res_tx.clone();
            let next_ref = &next_idx;
            let abort_ref = &abort;
            let empty_ref = &empty_frame;
            let holds_ref = &cue_holds;
            scope.spawn(move || {
                loop {
                    if abort_ref.load(Ordering::Relaxed) {
                        break;
                    }
                    let fi = next_ref.fetch_add(1, Ordering::Relaxed);
                    if fi >= total {
                        break;
                    }
                    let ft = fi as f64 / settings.fps as f64;
                    let mut active_first: Option<usize> = None;
                    let mut active_count = 0usize;
                    for (ci, c) in project.cues.iter().enumerate() {
                        if ft >= c.start && ft < c.end {
                            if active_first.is_none() {
                                active_first = Some(ci);
                            }
                            active_count += 1;
                            if active_count > 1 {
                                break;
                            }
                        }
                    }
                    let frame = if active_count == 0 {
                        Arc::clone(empty_ref)
                    } else if active_count == 1 {
                        let ci = active_first.unwrap();
                        let cue = &project.cues[ci];
                        let local_t = (ft - cue.start) as f32;
                        if let Some((hold_start, out_start, _)) = holds_ref[ci].0 {
                            if local_t >= hold_start && local_t <= out_start {
                                let cached = holds_ref[ci].1.get_or_init(|| {
                                    let mut pm = compose_project_frame(
                                        project,
                                        settings.width,
                                        settings.height,
                                        cue.start + hold_start as f64,
                                        effective_bg,
                                    );
                                    demultiply(pm.data_mut());
                                    Arc::new(pm.take())
                                });
                                Arc::clone(cached)
                            } else {
                                let mut pm = compose_project_frame(project, settings.width, settings.height, ft, effective_bg);
                                demultiply(pm.data_mut());
                                Arc::new(pm.take())
                            }
                        } else {
                            let mut pm = compose_project_frame(project, settings.width, settings.height, ft, effective_bg);
                            demultiply(pm.data_mut());
                            Arc::new(pm.take())
                        }
                    } else {
                        let mut pm = compose_project_frame(project, settings.width, settings.height, ft, effective_bg);
                        demultiply(pm.data_mut());
                        Arc::new(pm.take())
                    };
                    if res_tx.send((fi, frame)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(res_tx);

        let mut pending = std::collections::BTreeMap::<usize, Arc<Vec<u8>>>::new();
        let mut next_send = 0usize;
        let mut done = 0usize;
        'recv: while let Ok((fi, frame)) = res_rx.recv() {
            pending.insert(fi, frame);
            while let Some(ready) = pending.remove(&next_send) {
                if tx.send(ready).is_err() {
                    abort.store(true, Ordering::Relaxed);
                    break 'recv;
                }
                done += 1;
                next_send += 1;
                progress(done, total);
            }
        }
        drop(res_rx);
    });

    drop(tx);
    let write_error = writer.join().unwrap_or(None);
    let status = child.wait()?;
    let stderr = stderr_reader.join().map_err(|_| CoreError::Ffmpeg("failed to read ffmpeg output".into()))??;
    if !status.success() {
        let message = String::from_utf8_lossy(&stderr);
        return Err(CoreError::Ffmpeg(if message.trim().is_empty() {
            format!("ffmpeg exited with {status}")
        } else {
            message.trim().to_string()
        }));
    }
    if let Some(error) = write_error {
        return Err(CoreError::Ffmpeg(format!("failed to send all frames to ffmpeg: {error}")));
    }
    Ok(())
}

/// Looping GIF for list cards (opaque dark background).
pub fn render_preview_gif(def: &TemplateDef, w: u16, h: u16, fps: u16) -> Result<Vec<u8>, CoreError> {
    let style = def.default_style();
    let dur = PREVIEW_DURATION;
    let n = frame_count(dur, fps as f32);
    let mut buf = Vec::new();
    {
        let mut enc = gif::Encoder::new(&mut buf, w, h, &[]).map_err(|e| CoreError::Image(e.to_string()))?;
        enc.set_repeat(gif::Repeat::Infinite).map_err(|e| CoreError::Image(e.to_string()))?;
        for i in 0..n {
            let t = i as f32 / fps as f32;
            let frame = render_frame(def, def.sample_text, &style, w as u32, h as u32, t, dur);
            let mut bg = Pixmap::new(w as u32, h as u32).unwrap();
            bg.fill(tiny_skia::Color::from_rgba8(PREVIEW_BG[0], PREVIEW_BG[1], PREVIEW_BG[2], 255));
            bg.draw_pixmap(0, 0, frame.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            let mut rgba = bg.data().to_vec();
            let mut f = gif::Frame::from_rgba_speed(w, h, &mut rgba, 10);
            f.delay = (100.0 / fps as f32).round() as u16;
            enc.write_frame(&f).map_err(|e| CoreError::Image(e.to_string()))?;
        }
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prores_export_has_alpha() {
        if !ffmpeg_available() || Command::new("ffprobe").arg("-version").output().is_err() {
            return;
        }
        let path = std::env::temp_dir().join(format!("cadence-encoder-{}.mov", std::process::id()));
        let def = &crate::templates::all()[0];
        let settings = RenderSettings { width: 160, height: 90, fps: 10.0 };
        render_cue_mov(def, "Hello", &def.default_style(), settings, 0.5, &path, |_, _| {}).unwrap();
        let output = Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name,pix_fmt", "-of", "default=noprint_wrappers=1"]).arg(&path).output().unwrap();
        let _ = std::fs::remove_file(path);
        assert!(output.status.success());
        let info = String::from_utf8_lossy(&output.stdout);
        assert!(info.contains("codec_name=prores"), "{info}");
        assert!(info.contains("pix_fmt=yuva444p12le") || info.contains("pix_fmt=yuva444p10le"), "{info}");
    }

    #[test]
    fn rejects_invalid_render_settings() {
        let def = &crate::templates::all()[0];
        let style = def.default_style();
        let dir = std::env::temp_dir();
        for settings in [RenderSettings { width: 0, height: 90, fps: 10.0 }, RenderSettings { width: 160, height: 90, fps: f32::NAN }] {
            assert!(render_cue_png_sequence(def, "x", &style, settings, 1.0, &dir, "invalid").is_err());
        }
        assert!(render_cue_png_sequence(def, "x", &style, RenderSettings::default(), 0.0, &dir, "invalid").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_encoder_that_exits_successfully_before_reading_frames() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("cadence-short-encoder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("ffmpeg");
        std::fs::write(&fake, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        let def = &crate::templates::all()[0];
        let out = dir.join("out.mov");
        std::fs::write(&out, b"original").unwrap();
        let result = render_cue_mov_with(&fake, def, "Hello", &[], &def.default_style(), RenderSettings { width: 160, height: 90, fps: 10.0 }, 1.0, &out, 2, 2, |_, _| {});
        assert_eq!(std::fs::read(&out).unwrap(), b"original");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(result.unwrap_err().to_string().contains("all frames"));
    }

    #[cfg(unix)]
    #[test]
    fn drains_large_encoder_errors_while_sending_frames() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("cadence-noisy-encoder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("ffmpeg");
        std::fs::write(&fake, "#!/bin/sh\nhead -c 131072 /dev/zero >&2\ncat >/dev/null\nexit 1\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        let def = &crate::templates::all()[0];
        let result = render_cue_mov_with(&fake, def, "Hello", &[], &def.default_style(), RenderSettings { width: 160, height: 90, fps: 10.0 }, 1.0, &dir.join("out.mov"), 2, 2, |_, _| {});
        assert!(result.is_err());
        assert!(!dir.join("out.mov").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
