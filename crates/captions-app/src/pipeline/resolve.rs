use super::{err, frame_progress, render_dir, Placement, PushOptions, TrackChoice};
use captions_client::{EditorAdapter, ResolveBatchSyncItem, ResolveStudioAdapter};
use captions_core::encode::{parallel_export_plan, render_cue_mov_with_words_tuned};
use captions_core::project::{ClipRef, Project};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Render selected cues to ProRes 4444 alpha clips and insert/replace them live in DaVinci Resolve Studio.
pub fn push_resolve(
    project: &mut Project,
    resolve: &mut ResolveStudioAdapter,
    opts: &PushOptions,
    log: &mut dyn FnMut(String),
) -> Result<usize, String> {
    push_resolve_to_dir(project, resolve, opts, log, &render_dir())
}

pub fn push_resolve_to_dir(
    project: &mut Project,
    resolve: &mut ResolveStudioAdapter,
    opts: &PushOptions,
    log: &mut dyn FnMut(String),
    render_dir: &Path,
) -> Result<usize, String> {
    if !captions_core::encode::ffmpeg_available() {
        return Err("ffmpeg not found; install it, set CADENCE_FFMPEG, or use Export PNG sequences".into());
    }
    let editor_name = resolve.display_name().to_string();
    let mut ids: Vec<u64> = project
        .cues
        .iter()
        .filter(|c| opts.only.as_ref().map_or(true, |o| o.contains(&c.id)))
        .map(|c| c.id)
        .collect();
    if ids.is_empty() {
        return Err("no captions to push".into());
    }
    let first_start = project.cues.iter().filter(|c| ids.contains(&c.id)).map(|c| c.start).fold(f64::MAX, f64::min);
    for cue in project.cues.iter().filter(|c| ids.contains(&c.id)) {
        let (def, style) = project.resolve(cue);
        captions_core::render::validate_text(def, &cue.text, &style, opts.settings.width, opts.settings.height)
            .map_err(|e| format!("cue {}: {e}", cue.id))?;
    }

    let (info, target) = resolve.inspect_sequence_and_identity().map_err(err)?;

    for id in &ids {
        if let Some(clip) = project.clip(&editor_name, *id) {
            if let Some(ref tid) = clip.target_id {
                if tid != &target.target_id
                    || clip
                        .editor_project_path
                        .as_deref()
                        .is_some_and(|p| target.project_path.as_deref() != Some(p))
                {
                    return Err(format!(
                        "cue {id}: the active DaVinci Resolve timeline or project changed; open the original target before updating"
                    ));
                }
            }
        }
    }

    ids.retain(|id| {
        let cue = project.cues.iter().find(|cue| cue.id == *id).unwrap();
        let unchanged = project.clip(&editor_name, *id).is_some_and(|clip| {
            clip.hash == project.cue_hash(cue, opts.settings.width, opts.settings.height, opts.settings.fps)
                && clip.source_start.map_or(true, |start| (start - cue.start).abs() <= 0.000_001)
        });
        if unchanged && !opts.force {
            log(format!("cue {id}: unchanged, skipped"));
            false
        } else {
            true
        }
    });
    if ids.is_empty() {
        return Ok(0);
    }

    let offset = match opts.placement {
        Placement::SrtTimes => 0.0,
        Placement::Playhead => info.playhead - first_start,
        Placement::Start => -first_start,
    };

    let track: Value = if ids.iter().any(|id| project.clip(&editor_name, *id).is_none()) {
        match &opts.track {
            TrackChoice::Existing(t) => t.clone(),
            TrackChoice::New => resolve.add_video_track().map_err(err)?,
            TrackChoice::Auto => {
                let prev = ids.iter().filter_map(|i| project.clip(&editor_name, *i)).find_map(|c| {
                    serde_json::from_str::<Value>(&c.track).ok().filter(|t| info.tracks.iter().any(|x| &x.id == t))
                });
                match prev {
                    Some(t) => t,
                    None => resolve.add_video_track().map_err(err)?,
                }
            }
        }
    } else {
        Value::from(1u64)
    };

    std::fs::create_dir_all(render_dir).map_err(err)?;

    struct ResolveJob {
        id: u64,
        cue: captions_core::project::Cue,
        hash: String,
        existing: Option<ClipRef>,
        def: &'static captions_core::templates::TemplateDef,
        style: captions_core::style::Style,
        path: PathBuf,
        start: f64,
        use_track: Value,
    }

    let jobs: Vec<ResolveJob> = ids
        .iter()
        .map(|&id| {
            let cue = project.cues.iter().find(|c| c.id == id).cloned().unwrap();
            let hash = project.cue_hash(&cue, opts.settings.width, opts.settings.height, opts.settings.fps);
            let existing = project.clip(&editor_name, id).cloned();
            let (def, style) = project.resolve(&cue);
            let path = render_dir.join(format!("cue_{id}_{hash}.mov"));
            let start = existing
                .as_ref()
                .map(|e| e.start + cue.start - e.source_start.unwrap_or(cue.start))
                .unwrap_or(cue.start + offset)
                .max(0.0);
            let use_track = match &existing {
                Some(e) => serde_json::from_str(&e.track).unwrap_or_else(|_| track.clone()),
                None => track.clone(),
            };
            ResolveJob { id, cue, hash, existing, def, style, path, start, use_track }
        })
        .collect();

    let total_jobs = jobs.len();
    let (cue_workers, frame_workers, ffmpeg_threads) = parallel_export_plan(total_jobs);

    // 1. Render all uncached cues in parallel with balanced CPU workers & ffmpeg threads.
    if total_jobs <= 1 {
        for (idx, job) in jobs.iter().enumerate() {
            if !job.path.exists() {
                log(format!("cue {} ({}/{}): rendering ({})", job.id, idx + 1, total_jobs, job.def.name));
                let tmp = job.path.with_extension("part.mov");
                render_cue_mov_with_words_tuned(
                    job.def,
                    &job.cue.text,
                    &job.cue.words,
                    &job.style,
                    opts.settings,
                    job.cue.duration() as f32,
                    &tmp,
                    frame_workers,
                    ffmpeg_threads,
                    frame_progress(job.id, log),
                )
                .map_err(err)?;
                std::fs::rename(&tmp, &job.path).map_err(err)?;
            }
        }
    } else {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let next_idx = AtomicUsize::new(0);
        let cancel = AtomicBool::new(false);
        let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<(), String>)>();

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
                        let r = if job.path.exists() {
                            Ok(())
                        } else {
                            let tmp = job.path.with_extension("part.mov");
                            render_cue_mov_with_words_tuned(
                                job.def,
                                &job.cue.text,
                                &job.cue.words,
                                &job.style,
                                opts.settings,
                                job.cue.duration() as f32,
                                &tmp,
                                frame_workers,
                                ffmpeg_threads,
                                |_, _| {},
                            )
                            .map_err(err)
                            .and_then(|()| std::fs::rename(&tmp, &job.path).map_err(err))
                        };
                        let failed = r.is_err();
                        let _ = tx_c.send((idx, r));
                        if failed {
                            cancel_ref.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                });
            }
            drop(tx);

            let mut completed = 0usize;
            for (idx, res) in rx {
                res.map_err(|e| format!("cue {}: {e}", jobs[idx].id))?;
                completed += 1;
                log(format!("cue {} ({completed}/{total_jobs}): ready to insert into Resolve", jobs[idx].id));
            }
            Ok(())
        });
        render_res?;
    }

    // 2. Batch-import, replace and append all clips onto the DaVinci Resolve timeline in one round-trip.
    log(format!("DaVinci Resolve: importing and placing {total_jobs} clip(s) on timeline…"));
    let batch_items: Vec<ResolveBatchSyncItem> = jobs
        .iter()
        .map(|job| ResolveBatchSyncItem {
            path: job.path.clone(),
            track: job.use_track.clone(),
            start: job.start,
            duration: job.cue.duration(),
            old_clip: job.existing.as_ref().map(|e| e.clip.clone()),
        })
        .collect();
    let placed_list = resolve.batch_sync_clips(&batch_items).map_err(err)?;

    for (job, placed) in jobs.into_iter().zip(placed_list.into_iter()) {
        if job.existing.is_some() {
            project.remove_clip(&editor_name, job.id);
        }
        project.insert_clip(
            job.id,
            ClipRef {
                editor: editor_name.clone(),
                item: placed.item_id,
                clip: placed.clip_id,
                hash: job.hash,
                path: job.path.to_string_lossy().into_owned(),
                track: serde_json::to_string(&placed.track).unwrap_or_default(),
                start: placed.start,
                source_start: Some(job.cue.start),
                target_id: Some(target.target_id.clone()),
                editor_project_path: target.project_path.clone(),
            },
        );
    }

    Ok(total_jobs)
}
