use super::{err, frame_progress};
use captions_core::encode::{
    parallel_export_plan, render_cue_mov_with_words_tuned,
    render_cue_png_sequence_with_words_tuned,
};
use captions_core::fcpxml::{write_fcpxml, FcpxmlClip};
use captions_core::project::Project;
use captions_core::render::RenderSettings;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Export each cue to a separate new directory without overwriting existing frames.
pub fn export_png_sequences(project: &Project, settings: RenderSettings, dir: &Path, only: Option<u64>, log: &mut dyn FnMut(String)) -> Result<usize, String> {
    let cues: Vec<_> = project.cues.iter().filter(|c| only.map_or(true, |id| id == c.id)).collect();
    if cues.is_empty() {
        return Err("no captions to export".into());
    }
    for cue in &cues {
        let (def, style) = project.resolve(cue);
        captions_core::render::validate_text(def, &cue.text, &style, settings.width, settings.height).map_err(|e| format!("cue {}: {e}", cue.id))?;
        let target = dir.join(format!("cue_{:04}", cue.id));
        if target.exists() {
            return Err(format!("folder {} already exists; choose another destination folder", target.display()));
        }
    }
    std::fs::create_dir_all(dir).map_err(err)?;
    if cues.len() <= 1 {
        let (_, frame_workers, _) = parallel_export_plan(1);
        for cue in &cues {
            let target = dir.join(format!("cue_{:04}", cue.id));
            std::fs::create_dir(&target).map_err(err)?;
            log(format!("cue {}: exporting PNG frames", cue.id));
            let (def, style) = project.resolve(cue);
            render_cue_png_sequence_with_words_tuned(
                def,
                &cue.text,
                &cue.words,
                &style,
                settings,
                cue.duration() as f32,
                &target,
                "frame",
                frame_workers,
                frame_progress(cue.id, log),
            )
            .map_err(err)?;
        }
        return Ok(cues.len());
    }

    // Parallel multi-cue PNG export with balanced per-cue frame workers.
    let (cue_workers, frame_workers, _) = parallel_export_plan(cues.len());
    let jobs: Vec<_> = cues
        .iter()
        .map(|cue| {
            let target = dir.join(format!("cue_{:04}", cue.id));
            let (def, style) = project.resolve(cue);
            let total_frames = captions_core::render::frame_count(cue.duration() as f32, settings.fps);
            (cue.id, cue, target, def, style, total_frames)
        })
        .collect();
    for (_, _, target, _, _, _) in &jobs {
        std::fs::create_dir(target).map_err(err)?;
    }

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let cancel = AtomicBool::new(false);
    let (tx, rx) = std::sync::mpsc::channel::<(u64, usize, Result<(), String>)>();

    let res: Result<(), String> = std::thread::scope(|scope| {
        for _ in 0..cue_workers {
            let jobs_ref = &jobs;
            let next_ref = &next_idx;
            let cancel_ref = &cancel;
            let tx_c = tx.clone();
            scope.spawn(move || {
                loop {
                    if cancel_ref.load(Ordering::Relaxed) {
                        break;
                    }
                    let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                    if idx >= jobs_ref.len() {
                        break;
                    }
                    let (id, cue, ref target, def, ref style, total_frames) = jobs_ref[idx];
                    let r = render_cue_png_sequence_with_words_tuned(
                        def,
                        &cue.text,
                        &cue.words,
                        style,
                        settings,
                        cue.duration() as f32,
                        target,
                        "frame",
                        frame_workers,
                        |_, _| {},
                    )
                    .map_err(err);
                    let failed = r.is_err();
                    let _ = tx_c.send((id, total_frames, r));
                    if failed {
                        cancel_ref.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            });
        }
        drop(tx);

        for (id, total_frames, r) in rx {
            r?;
            log(format!("cue {id}: {total_frames}/{total_frames} frames"));
        }
        Ok(())
    });
    res?;
    Ok(cues.len())
}

/// Summary of an exported universal FCPXML 1.10 package (clips + timeline XML).
#[derive(Clone, Debug, Serialize)]
pub struct FcpxmlExportResult {
    pub fcpxml_path: PathBuf,
    pub clips_dir: PathBuf,
    pub clip_count: usize,
    pub clip_paths: Vec<PathBuf>,
}

/// Export all (or selected) cues as ProRes 4444 alpha `.mov` clips plus a universal
/// `cadence_timeline.fcpxml` (FCPXML 1.10) ready for DaVinci Resolve Free/Studio,
/// Final Cut Pro, or Adobe Premiere Pro.
pub fn export_fcpxml_package(
    project: &Project,
    settings: RenderSettings,
    dir: &Path,
    only: Option<Vec<u64>>,
    log: &mut dyn FnMut(String),
) -> Result<FcpxmlExportResult, String> {
    if !captions_core::encode::ffmpeg_available() {
        return Err("ffmpeg not found; install it or set CADENCE_FFMPEG to export the FCPXML package".into());
    }
    let cues: Vec<captions_core::project::Cue> = project
        .cues
        .iter()
        .filter(|c| only.as_ref().map_or(true, |ids| ids.contains(&c.id)))
        .cloned()
        .collect();
    if cues.is_empty() {
        return Err("no captions to export".into());
    }
    for cue in &cues {
        let (def, style) = project.resolve(cue);
        captions_core::render::validate_text(def, &cue.text, &style, settings.width, settings.height)
            .map_err(|e| format!("cue {}: {e}", cue.id))?;
    }

    let clips_dir = dir.join("clips");
    std::fs::create_dir_all(&clips_dir).map_err(err)?;

    struct FcpJob {
        cue: captions_core::project::Cue,
        def: &'static captions_core::templates::TemplateDef,
        style: captions_core::style::Style,
        path: PathBuf,
    }

    let jobs: Vec<FcpJob> = cues
        .into_iter()
        .map(|cue| {
            let (def, style) = project.resolve(&cue);
            let hash = project.cue_hash(&cue, settings.width, settings.height, settings.fps);
            let path = clips_dir.join(format!("cue_{:04}_{hash}.mov", cue.id));
            FcpJob { cue, def, style, path }
        })
        .collect();

    let total_jobs = jobs.len();
    let (cue_workers, frame_workers, ffmpeg_threads) = parallel_export_plan(total_jobs);

    if total_jobs <= 1 {
        for (idx, job) in jobs.iter().enumerate() {
            if !job.path.exists() {
                log(format!("cue {} ({}/{}): rendering ProRes 4444 ({})", job.cue.id, idx + 1, total_jobs, job.def.name));
                let tmp = job.path.with_extension("part.mov");
                render_cue_mov_with_words_tuned(
                    job.def,
                    &job.cue.text,
                    &job.cue.words,
                    &job.style,
                    settings,
                    job.cue.duration() as f32,
                    &tmp,
                    frame_workers,
                    ffmpeg_threads,
                    frame_progress(job.cue.id, log),
                )
                .map_err(err)?;
                std::fs::rename(&tmp, &job.path).map_err(err)?;
            } else {
                log(format!("cue {} ({}/{}): reusing cached clip", job.cue.id, idx + 1, total_jobs));
            }
        }
    } else {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let next_idx = AtomicUsize::new(0);
        let cancel = AtomicBool::new(false);
        let (tx, rx) = std::sync::mpsc::channel::<(usize, bool, Result<(), String>)>();

        let render_res: Result<(), String> = std::thread::scope(|scope| {
            for _ in 0..cue_workers {
                let jobs_ref = &jobs;
                let next_ref = &next_idx;
                let cancel_ref = &cancel;
                let tx_c = tx.clone();
                scope.spawn(move || {
                    loop {
                        if cancel_ref.load(Ordering::Relaxed) {
                            break;
                        }
                        let idx = next_ref.fetch_add(1, Ordering::Relaxed);
                        if idx >= jobs_ref.len() {
                            break;
                        }
                        let job = &jobs_ref[idx];
                        let (cached, res) = if job.path.exists() {
                            (true, Ok(()))
                        } else {
                            let tmp = job.path.with_extension("part.mov");
                            let r = render_cue_mov_with_words_tuned(
                                job.def,
                                &job.cue.text,
                                &job.cue.words,
                                &job.style,
                                settings,
                                job.cue.duration() as f32,
                                &tmp,
                                frame_workers,
                                ffmpeg_threads,
                                |_, _| {},
                            )
                            .map_err(err)
                            .and_then(|()| std::fs::rename(&tmp, &job.path).map_err(err));
                            (false, r)
                        };
                        let failed = res.is_err();
                        let _ = tx_c.send((idx, cached, res));
                        if failed {
                            cancel_ref.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                });
            }
            drop(tx);

            let mut completed = 0usize;
            for (idx, cached, res) in rx {
                res.map_err(|e| format!("cue {}: {e}", jobs[idx].cue.id))?;
                completed += 1;
                if cached {
                    log(format!("cue {} ({completed}/{total_jobs}): reusing cached clip", jobs[idx].cue.id));
                } else {
                    log(format!("cue {} ({completed}/{total_jobs}): ProRes 4444 ready", jobs[idx].cue.id));
                }
            }
            Ok(())
        });
        render_res?;
    }

    let mut fcpxml_clips = Vec::with_capacity(total_jobs);
    let mut clip_paths = Vec::with_capacity(total_jobs);
    for job in jobs {
        let short_text: String = job.cue.text.chars().take(28).collect();
        fcpxml_clips.push(FcpxmlClip {
            cue_id: job.cue.id,
            name: format!("Cue {:04} - {}", job.cue.id, short_text.replace('\n', " ")),
            path: job.path.clone(),
            start: job.cue.start,
            duration: job.cue.duration(),
        });
        clip_paths.push(job.path);
    }

    let fcpxml_path = dir.join("cadence_timeline.fcpxml");
    write_fcpxml(&fcpxml_path, "Cadence Captions", settings, &fcpxml_clips).map_err(err)?;
    log(format!("FCPXML generated: {}", fcpxml_path.display()));

    Ok(FcpxmlExportResult {
        fcpxml_path,
        clips_dir,
        clip_count: clip_paths.len(),
        clip_paths,
    })
}
