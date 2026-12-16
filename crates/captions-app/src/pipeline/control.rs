use super::{err, frame_progress, render_dir, Placement, PushOptions, TrackChoice};
use captions_client::{ClientError, ControlClient, Editor};
use captions_core::encode::{parallel_export_plan, render_cue_mov_with_words_tuned};
use captions_core::project::{ClipRef, Project};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) struct TargetSnapshot {
    pub(super) id: Value,
    pub(super) project_path: Option<String>,
    pub(super) timeline: Value,
    pub(super) project: Value,
}

fn target_snapshot(client: &mut ControlClient) -> Result<TargetSnapshot, String> {
    let editor = client.editor();
    let timeline = client.execute(if editor == Editor::FilmCraft { "sequence.inspect" } else { "comp.info" }, serde_json::json!({})).map_err(err)?;
    let current = if timeline["activeComp"].is_object() { &timeline["activeComp"] } else { &timeline };
    let id = current.get("id").filter(|v| !v.is_null()).cloned().ok_or("editor did not report the active timeline identifier")?;
    let project = client.execute(if editor == Editor::FilmCraft { "project.inspect" } else { "project.summary" }, serde_json::json!({})).map_err(err)?;
    let project_path = project["path"].as_str().map(str::to_owned);
    Ok(TargetSnapshot { id, project_path, timeline, project })
}

fn same_target(snapshot: &TargetSnapshot, id: &Value, path: Option<&str>) -> bool {
    &snapshot.id == id && path.map_or(true, |p| snapshot.project_path.as_deref() == Some(p))
}

pub(super) fn verify_reference(snapshot: &TargetSnapshot, editor: Editor, clip: &ClipRef) -> Result<(), String> {
    if let Some(id) = &clip.target_id {
        if !same_target(snapshot, id, clip.editor_project_path.as_deref()) {
            return Err("the active sequence/composition or project changed; open the original target before updating".into());
        }
    }
    let filename = Path::new(&clip.path).file_name().and_then(|s| s.to_str()).unwrap_or("");
    let matches = match editor {
        Editor::FilmCraft => snapshot.timeline["video"].as_array().is_some_and(|tracks| tracks.iter().any(|track| {
            serde_json::from_str::<Value>(&clip.track).ok().as_ref() == Some(&track["id"])
                && track["items"].as_array().is_some_and(|items| items.iter().any(|item| item["clip"] == clip.clip && item["item"] == clip.item && item["name"].as_str() == Some(filename)))
        })),
        Editor::EffectCraft => {
            let comp = if snapshot.timeline["activeComp"].is_object() { &snapshot.timeline["activeComp"] } else { &snapshot.timeline };
            let layer = comp["layers"].as_array().is_some_and(|layers| layers.iter().any(|layer| layer["id"] == clip.clip && layer["name"].as_str() == Some(filename)));
            let media = snapshot.project["items"].as_array().is_some_and(|items| items.iter().any(|item| item["id"] == clip.item && item["name"].as_str() == Some(filename)));
            layer && media
        }
    };
    if matches { Ok(()) } else { Err("registered clip or media was not found on the active timeline; check the editor before updating".into()) }
}

/// Render the selected cues to ProRes 4444 clips, import them and place them on the normal video
/// track / layer stack. Existing clips of re-edited cues are replaced in the same place.
pub fn push(
    project: &mut Project,
    client: &mut ControlClient,
    opts: &PushOptions,
    log: &mut dyn FnMut(String),
) -> Result<usize, String> {
    push_to_dir(project, client, opts, log, &render_dir())
}

pub(super) fn push_to_dir(
    project: &mut Project,
    client: &mut ControlClient,
    opts: &PushOptions,
    log: &mut dyn FnMut(String),
    render_dir: &Path,
) -> Result<usize, String> {
    if !captions_core::encode::ffmpeg_available() {
        return Err("ffmpeg not found; install it, set CADENCE_FFMPEG, or use Export PNG sequences".into());
    }
    let editor = client.editor();
    let editor_name = editor.name().to_string();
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
        captions_core::render::validate_text(def, &cue.text, &style, opts.settings.width, opts.settings.height).map_err(|e| format!("cue {}: {e}", cue.id))?;
    }
    let target = match target_snapshot(client) {
        Ok(t) => t,
        Err(m) if editor == Editor::EffectCraft && m.to_lowercase().contains("no active comp") => {
            if ids.iter().any(|id| project.clip(&editor_name, *id).is_some()) {
                return Err("open the original composition before updating existing clips".into());
            }
            let end = project.cues.iter().map(|c| c.end).fold(0.0, f64::max) + 1.0;
            log("EffectCraft has no active composition: creating 'Cadence'".into());
            client
                .create_comp(opts.settings.width, opts.settings.height, opts.settings.fps as f64, end)
                .map_err(err)?;
            target_snapshot(client)?
        }
        Err(e) => return Err(e),
    };
    let info = ControlClient::sequence_info_from_timeline(editor, &target.timeline);
    for id in &ids {
        if let Some(mut clip) = project.clip(&editor_name, *id).cloned() {
            verify_reference(&target, editor, &clip).map_err(|e| format!("cue {id}: {e}"))?;
            if clip.target_id.is_none() || (clip.editor_project_path.is_none() && target.project_path.is_some()) {
                clip.target_id = Some(target.id.clone());
                clip.editor_project_path = target.project_path.clone();
                project.insert_clip(*id, clip);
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

    // resolve the track once (FilmCraft only)
    let mut track = Value::Null;
    if editor == Editor::FilmCraft && ids.iter().any(|id| project.clip(&editor_name, *id).is_none()) {
        track = match &opts.track {
            TrackChoice::Existing(t) => t.clone(),
            TrackChoice::New => client.add_video_track().map_err(err)?,
            TrackChoice::Auto => {
                let prev = ids.iter().filter_map(|i| project.clip(&editor_name, *i)).find_map(|c| {
                    serde_json::from_str::<Value>(&c.track).ok().filter(|t| info.tracks.iter().any(|x| &x.id == t))
                });
                match prev {
                    Some(t) => t,
                    None => client.add_video_track().map_err(err)?,
                }
            }
        };
    }

    std::fs::create_dir_all(render_dir).map_err(err)?;

    struct CueJob {
        id: u64,
        cue: captions_core::project::Cue,
        hash: String,
        existing: Option<ClipRef>,
        def: &'static captions_core::templates::TemplateDef,
        style: captions_core::style::Style,
        path: PathBuf,
    }

    let jobs: Vec<CueJob> = ids
        .into_iter()
        .map(|id| {
            let cue = project.cues.iter().find(|c| c.id == id).cloned().unwrap();
            let hash = project.cue_hash(&cue, opts.settings.width, opts.settings.height, opts.settings.fps);
            let existing = project.clip(&editor_name, id).cloned();
            let (def, style) = project.resolve(&cue);
            let path = render_dir.join(format!("cue_{id}_{hash}.mov"));
            CueJob { id, cue, hash, existing, def, style, path }
        })
        .collect();

    let mut done = 0;
    let total_jobs = jobs.len();
    let (cue_workers, frame_workers, ffmpeg_threads) = parallel_export_plan(total_jobs);

    if total_jobs <= 1 {
        for job in jobs {
            if !job.path.exists() {
                log(format!("cue {}: renderizando ({})", job.id, job.def.name));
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
            place_rendered_cue(
                project,
                client,
                &target,
                editor,
                &editor_name,
                &track,
                offset,
                &job.cue,
                job.hash,
                job.existing,
                &job.path,
                log,
            )?;
            done += 1;
        }
        return Ok(done);
    }

    // Multi-cue pipeline: render upcoming cues ahead in balanced background workers while the main
    // thread imports & places completed clips into the editor without waiting between cues.
    let settings = opts.settings;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let next_idx = std::sync::atomic::AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<(), String>)>();

    let pipeline_res: Result<usize, String> = std::thread::scope(|scope| {
        for _ in 0..cue_workers {
            let jobs_ref = &jobs;
            let next_ref = &next_idx;
            let cancel_ref = &cancel;
            let tx_c = tx.clone();
            scope.spawn(move || {
                loop {
                    if cancel_ref.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let idx = next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if idx >= jobs_ref.len() {
                        break;
                    }
                    let job = &jobs_ref[idx];
                    let res = if job.path.exists() {
                        Ok(())
                    } else {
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
                            |_, _| {},
                        )
                        .map_err(err)
                        .and_then(|()| std::fs::rename(&tmp, &job.path).map_err(err))
                    };
                    let failed = res.is_err();
                    let _ = tx_c.send((idx, res));
                    if failed {
                        cancel_ref.store(true, std::sync::atomic::Ordering::Relaxed);
                        break;
                    }
                }
            });
        }
        drop(tx);

        let mut ready = vec![None::<Result<(), String>>; total_jobs];
        let mut next_place = 0usize;
        while next_place < total_jobs {
            while ready[next_place].is_none() {
                let Ok((idx, res)) = rx.recv() else {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    return Err("rendering interrupted unexpectedly".into());
                };
                if let Err(e) = res {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    return Err(format!("cue {}: {e}", jobs[idx].id));
                }
                ready[idx] = Some(Ok(()));
            }
            while next_place < total_jobs {
                if ready[next_place].take().is_some() {
                    let job = &jobs[next_place];
                    log(format!("cue {}: ready ({}/{total_jobs})", job.id, next_place + 1));
                    if let Err(e) = place_rendered_cue(
                        project,
                        client,
                        &target,
                        editor,
                        &editor_name,
                        &track,
                        offset,
                        &job.cue,
                        job.hash.clone(),
                        job.existing.clone(),
                        &job.path,
                        log,
                    ) {
                        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        return Err(e);
                    }
                    done += 1;
                    next_place += 1;
                } else {
                    break;
                }
            }
        }
        Ok(done)
    });
    pipeline_res
}

#[allow(clippy::too_many_arguments)]
fn place_rendered_cue(
    project: &mut Project,
    client: &mut ControlClient,
    target: &TargetSnapshot,
    editor: Editor,
    editor_name: &str,
    track: &Value,
    offset: f64,
    cue: &captions_core::project::Cue,
    hash: String,
    existing: Option<ClipRef>,
    path: &Path,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    let id = cue.id;
    let start = existing
        .as_ref()
        .map(|e| e.start + cue.start - e.source_start.unwrap_or(cue.start))
        .unwrap_or(cue.start + offset)
        .max(0.0);
    let use_track = match (&existing, editor) {
        (Some(e), Editor::FilmCraft) => serde_json::from_str(&e.track)
            .map_err(|_| format!("cue {id}: invalid previous track in project"))?,
        _ => track.clone(),
    };
    // For destructive replacements, re-verify target & existing clip reference before deleting;
    // for fresh insertions in the same session, skip the redundant O(N) timeline/project inspect pair.
    if let Some(clip) = &existing {
        let current = target_snapshot(client)?;
        if !same_target(&current, &target.id, target.project_path.as_deref()) {
            return Err("the active sequence/composition or project changed during push".into());
        }
        verify_reference(&current, editor, clip).map_err(|e| format!("cue {id}: {e}"))?;
    }
    log(format!("cue {id}: importing and placing at {start:.2}s"));
    let item = client.import_media(&path.to_string_lossy()).map_err(err)?;
    if let Some(e) = &existing {
        client.delete_clip(&e.clip).map_err(|er| format!("cue {id}: failed to remove old clip: {er}"))?;
        project.remove_clip(editor_name, id);
    }
    let clip = client.place_clip(&item, &use_track, start).map_err(|e: ClientError| e.to_string())?;
    project.insert_clip(
        id,
        ClipRef {
            editor: editor_name.to_string(),
            item,
            clip,
            hash,
            path: path.to_string_lossy().into_owned(),
            track: serde_json::to_string(&use_track).unwrap_or_default(),
            start,
            source_start: Some(cue.start),
            target_id: Some(target.id.clone()),
            editor_project_path: target.project_path.clone(),
        },
    );
    Ok(())
}
