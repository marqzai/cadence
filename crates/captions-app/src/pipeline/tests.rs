use super::control::{push_to_dir, verify_reference, TargetSnapshot};
use super::*;
use captions_client::{ControlClient, Editor, ResolveStudioAdapter};
use captions_core::project::{ClipRef, Project};
use captions_core::render::RenderSettings;
use serde_json::Value;
use std::path::Path;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

fn fake_editor(editor: Editor) -> (u16, Arc<Mutex<Vec<(String, Value)>>>, Arc<Mutex<u64>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    let server_log = log.clone();
    let target = Arc::new(Mutex::new(100));
    let server_target = target.clone();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut media: Vec<(u64, String)> = Vec::new();
        let mut placed: Option<(u64, u64, String)> = None;
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            let q: Value = serde_json::from_str(&line).unwrap();
            let result = if q["method"] == "engine.commands" {
                json!([])
            } else {
                let cmd = q["params"]["command"].as_str().unwrap().to_string();
                let params = q["params"]["params"].clone();
                server_log.lock().unwrap().push((cmd.clone(), params.clone()));
                match (editor, cmd.as_str()) {
                    (Editor::FilmCraft, "sequence.inspect") => json!({"id":*server_target.lock().unwrap(),"settings":{"width":160,"height":90,"frame_rate":{"num":10,"den":1}},"video":[{"id":1,"name":"V1","items":placed.as_ref().map(|(clip,item,name)| vec![json!({"clip":clip,"item":item,"name":name})]).unwrap_or_default()}]}),
                    (Editor::EffectCraft, "comp.info") => json!({"activeComp":{"id":*server_target.lock().unwrap(),"width":160,"height":90,"frameRate":10,"time":0,"layers":placed.as_ref().map(|(clip,_,name)| vec![json!({"id":clip,"name":name})]).unwrap_or_default()}}),
                    (Editor::FilmCraft, "project.inspect") => json!({"path":"/tmp/film.fcproj"}),
                    (Editor::EffectCraft, "project.summary") => json!({"path":"/tmp/effect.ecproj","items":media.iter().map(|(id,name)| json!({"id":id,"name":name})).collect::<Vec<_>>()}),
                    (_, "file.import") => {
                        let filename = Path::new(params["paths"][0].as_str().unwrap()).file_name().unwrap().to_string_lossy().into_owned();
                        let id = 10 + media.len() as u64;
                        media.push((id, filename));
                        json!({"items":[id]})
                    },
                    (Editor::FilmCraft, "timeline.place") => {
                        let item = params["item"].as_u64().unwrap();
                        placed = Some((11, item, media.iter().find(|(id, _)| *id == item).unwrap().1.clone()));
                        json!({"clips":[11]})
                    },
                    (Editor::EffectCraft, "layer.addItem") => {
                        let item = params["item"].as_u64().unwrap();
                        placed = Some((12, item, media.iter().find(|(id, _)| *id == item).unwrap().1.clone()));
                        json!({"layer":12})
                    },
                    (_, "timeline.delete" | "edit.clear") => { placed = None; json!({}) },
                    _ => json!({}),
                }
            };
            writeln!(writer, "{}", json!({"id":q["id"],"ok":true,"result":result})).unwrap();
        }
    });
    (port, log, target)
}

#[test]
fn pushes_to_both_editors_and_replaces_at_edited_time() {
    if !captions_core::encode::ffmpeg_available() { return; }
    let dir = std::env::temp_dir().join(format!("cadence-push-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (film_port, film_log, film_target) = fake_editor(Editor::FilmCraft);
    let (effect_port, _, _) = fake_editor(Editor::EffectCraft);
    let mut film = ControlClient::connect(Editor::FilmCraft, film_port, None).unwrap();
    let mut effect = ControlClient::connect(Editor::EffectCraft, effect_port, None).unwrap();
    let mut project = Project::default();
    let id = project.add_cue(1.0, 1.2, "Hello");
    let opts = PushOptions { settings: RenderSettings { width: 160, height: 90, fps: 10.0 }, placement: Placement::SrtTimes, track: TrackChoice::New, only: None, force: false };
    assert_eq!(push_to_dir(&mut project, &mut film, &opts, &mut |_| {}, &dir).unwrap(), 1);
    assert_eq!(push_to_dir(&mut project, &mut effect, &opts, &mut |_| {}, &dir).unwrap(), 1);
    assert!(project.clip("FilmCraft", id).is_some());
    assert!(project.clip("EffectCraft", id).is_some());
    let mut legacy = project.clip("FilmCraft", id).unwrap().clone();
    legacy.target_id = None;
    legacy.editor_project_path = None;
    project.insert_clip(id, legacy);
    let before = film_log.lock().unwrap().len();
    assert_eq!(push_to_dir(&mut project, &mut film, &opts, &mut |_| {}, &dir).unwrap(), 0);
    assert_eq!(project.clip("FilmCraft", id).unwrap().target_id, Some(json!(100)));
    assert_eq!(project.clip("FilmCraft", id).unwrap().editor_project_path.as_deref(), Some("/tmp/film.fcproj"));
    assert!(film_log.lock().unwrap()[before..].iter().all(|(name, _)| name == "sequence.inspect" || name == "project.inspect"));
    *film_target.lock().unwrap() = 200;
    let before = film_log.lock().unwrap().len();
    assert!(push_to_dir(&mut project, &mut film, &opts, &mut |_| {}, &dir).unwrap_err().contains("project changed"));
    assert!(film_log.lock().unwrap()[before..].iter().all(|(name, _)| name == "sequence.inspect" || name == "project.inspect"));
    *film_target.lock().unwrap() = 100;
    project.cues[0].start = 1.5;
    project.cues[0].end = 1.7;
    assert_eq!(push_to_dir(&mut project, &mut film, &opts, &mut |_| {}, &dir).unwrap(), 1);
    assert_eq!(project.clip("FilmCraft", id).unwrap().start, 1.5);
    assert_eq!(project.clip("EffectCraft", id).unwrap().start, 1.0);
    project.cues[0].text = "New text".into();
    assert_eq!(push_to_dir(&mut project, &mut film, &opts, &mut |_| {}, &dir).unwrap(), 1);
    assert_eq!(project.clip("FilmCraft", id).unwrap().item, 12);
    assert_eq!(project.clip("EffectCraft", id).unwrap().item, 10);
    let log = film_log.lock().unwrap();
    let placements: Vec<_> = log.iter().filter(|(name, _)| name == "timeline.place").collect();
    assert_eq!(placements.len(), 3);
    assert_eq!(placements[1].1["seconds"], 1.5);
    assert_eq!(log.iter().filter(|(name, _)| name == "timeline.delete").count(), 2);
    assert_eq!(log.iter().filter(|(name, _)| name == "sequence.addTracks").count(), 1);
    drop(log);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_missing_or_mismatched_media_in_both_editors() {
    let clip = ClipRef { editor: "FilmCraft".into(), item: json!(10), clip: json!(11), hash: "h".into(), path: "/renders/cue.mov".into(), track: "1".into(), start: 0.0, source_start: None, target_id: Some(json!(100)), editor_project_path: Some("/p".into()) };
    let mut film = TargetSnapshot { id: json!(100), project_path: Some("/p".into()), timeline: json!({"video":[{"id":1,"items":[{"clip":11,"item":10,"name":"cue.mov"}]}]}), project: json!({}) };
    assert!(verify_reference(&film, Editor::FilmCraft, &clip).is_ok());
    film.timeline["video"][0]["items"][0]["item"] = json!(99);
    assert!(verify_reference(&film, Editor::FilmCraft, &clip).is_err());
    film.project_path = Some("/other".into());
    assert!(verify_reference(&film, Editor::FilmCraft, &clip).unwrap_err().contains("project changed"));
    let mut effect = TargetSnapshot { id: json!(100), project_path: Some("/p".into()), timeline: json!({"layers":[{"id":11,"name":"cue.mov"}]}), project: json!({"items":[{"id":10,"name":"cue.mov"}]}) };
    assert!(verify_reference(&effect, Editor::EffectCraft, &clip).is_ok());
    effect.project["items"][0]["id"] = json!(99);
    assert!(verify_reference(&effect, Editor::EffectCraft, &clip).is_err());
}

#[test]
fn exports_png_sequences_without_overwriting() {
    let dir = std::env::temp_dir().join(format!("cadence-png-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut project = Project::default();
    project.add_cue(0.0, 0.5, "Hello");
    project.add_cue(1.0, 1.5, "World");
    let settings = RenderSettings { width: 160, height: 90, fps: 4.0 };
    let mut messages = Vec::new();
    assert_eq!(export_png_sequences(&project, settings, &dir, None, &mut |message| messages.push(message)).unwrap(), 2);
    assert!(messages.iter().any(|m| m == "cue 1: 2/2 frames"));
    assert!(messages.iter().any(|m| m == "cue 2: 2/2 frames"));
    let frame = dir.join("cue_0001/frame_00001.png");
    let original = std::fs::read(&frame).unwrap();
    assert_eq!(&original[..8], b"\x89PNG\r\n\x1a\n");
    assert!(dir.join("cue_0002/frame_00002.png").exists());
    assert!(export_png_sequences(&project, settings, &dir, None, &mut |_| {}).is_err());
    assert_eq!(std::fs::read(frame).unwrap(), original);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_incompatible_cue_before_exporting_any_frames() {
    let dir = std::env::temp_dir().join(format!("cadence-png-invalid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut project = Project::default();
    project.style.max_lines = 1;
    project.style.max_words_per_line = 1;
    project.add_cue(0.0, 1.0, "valid");
    project.add_cue(1.0, 2.0, "too many words");
    let result = export_png_sequences(&project, RenderSettings::default(), &dir, None, &mut |_| {});
    assert!(result.unwrap_err().contains("cue 2"));
    assert!(!dir.exists());
}

#[test]
fn multi_cue_pipeline_renders_and_places_in_order() {
    if !captions_core::encode::ffmpeg_available() { return; }
    let dir = std::env::temp_dir().join(format!("cadence-multi-push-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (film_port, film_log, _) = fake_editor(Editor::FilmCraft);
    let mut film = ControlClient::connect(Editor::FilmCraft, film_port, None).unwrap();
    let mut project = Project::default();
    let id1 = project.add_cue(0.0, 0.4, "Primeira");
    let id2 = project.add_cue(0.5, 0.9, "Segunda");
    let id3 = project.add_cue(1.0, 1.4, "Terceira");
    let opts = PushOptions {
        settings: RenderSettings { width: 160, height: 90, fps: 10.0 },
        placement: Placement::SrtTimes,
        track: TrackChoice::New,
        only: None,
        force: false,
    };
    assert_eq!(push_to_dir(&mut project, &mut film, &opts, &mut |_| {}, &dir).unwrap(), 3);
    assert!(project.clip("FilmCraft", id1).is_some());
    assert!(project.clip("FilmCraft", id2).is_some());
    assert!(project.clip("FilmCraft", id3).is_some());
    let log = film_log.lock().unwrap();
    let times: Vec<f64> = log
        .iter()
        .filter(|(name, _)| name == "timeline.place")
        .map(|(_, p)| p["seconds"].as_f64().unwrap())
        .collect();
    assert_eq!(times, vec![0.0, 0.5, 1.0]);
    drop(log);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn exports_fcpxml_package_with_prores_clips() {
    if !captions_core::encode::ffmpeg_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("cadence-fcpxml-pkg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut project = Project::default();
    project.add_cue(0.5, 0.9, "Hello");
    project.add_cue(1.5, 1.9, "Resolve");
    let settings = RenderSettings { width: 160, height: 90, fps: 10.0 };
    let res = export_fcpxml_package(&project, settings, &dir, None, &mut |_| {}).unwrap();
    assert_eq!(res.clip_count, 2);
    assert!(res.fcpxml_path.exists());
    for p in &res.clip_paths {
        assert!(p.exists());
    }
    let xml = std::fs::read_to_string(&res.fcpxml_path).unwrap();
    assert!(xml.contains("<fcpxml version=\"1.10\">"));
    assert!(xml.contains("<gap "));
    assert!(xml.contains("<asset-clip "));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn pushes_and_replaces_in_davinci_resolve_via_mock_bridge() {
    use captions_client::ResolveEnvironment;
    use std::os::unix::fs::PermissionsExt;

    if !captions_core::encode::ffmpeg_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("cadence-resolve-push-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let fake_py = dir.join("fake-resolve");
    let script = r#"#!/usr/bin/env python3
import json, sys
req = json.loads(sys.stdin.read())
cmd = req["cmd"]
params = req.get("params", {})
if cmd == "inspect":
    out = {"ok": True, "result": {
        "width": 160, "height": 90, "fps": 10.0, "start_frame": 0, "playhead": 0.0,
        "tracks": [{"id": 1, "name": "Video 1", "clips": 0}],
        "audio_tracks": [],
        "project_name": "TestProj", "timeline_id": "tl-1", "timeline_name": "Timeline 1"
    }}
elif cmd == "add_track":
    out = {"ok": True, "result": {"track": 2}}
elif cmd == "import":
    out = {"ok": True, "result": {"item": "mpi-1", "path": params["path"]}}
elif cmd == "place":
    out = {"ok": True, "result": {"clip": f"clip-{params['start']}", "track": params["track"], "start": params["start"]}}
elif cmd == "delete":
    out = {"ok": True, "result": {"deleted": params["clip"]}}
else:
    out = {"ok": False, "error": f"unknown {cmd}"}
print(json.dumps(out))
"#;
    std::fs::write(&fake_py, script).unwrap();
    std::fs::set_permissions(&fake_py, std::fs::Permissions::from_mode(0o700)).unwrap();

    let env = ResolveEnvironment {
        python_bin: fake_py,
        is_builtin_python: true,
        script_api: None,
        script_lib: None,
        python_path: None,
        use_flatpak_host: false,
    };
    let mut resolve = ResolveStudioAdapter::with_env(env);
    let mut project = Project::default();
    let id = project.add_cue(1.0, 1.3, "Resolve");
    let opts = PushOptions {
        settings: RenderSettings { width: 160, height: 90, fps: 10.0 },
        placement: Placement::SrtTimes,
        track: TrackChoice::New,
        only: None,
        force: false,
    };
    assert_eq!(push_resolve_to_dir(&mut project, &mut resolve, &opts, &mut |_| {}, &dir).unwrap(), 1);
    let clip_ref = project.clip("DaVinci Resolve", id).unwrap();
    assert_eq!(clip_ref.track, "2");
    assert!((clip_ref.start - 1.0).abs() < 1e-6);

    // Second push with no changes skips cue
    assert_eq!(push_resolve_to_dir(&mut project, &mut resolve, &opts, &mut |_| {}, &dir).unwrap(), 0);

    // Editing text triggers re-render & replacement
    project.cues[0].text = "Resolve Studio".into();
    assert_eq!(push_resolve_to_dir(&mut project, &mut resolve, &opts, &mut |_| {}, &dir).unwrap(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn pushes_multi_cue_to_davinci_resolve_in_single_batch_sync() {
    use captions_client::ResolveEnvironment;
    use std::os::unix::fs::PermissionsExt;

    if !captions_core::encode::ffmpeg_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("cadence-resolve-batch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let call_log = dir.join("calls.log");
    let fake_py = dir.join("fake-resolve-batch");
    let script = format!(
        r#"#!/usr/bin/env python3
import json, sys
req = json.loads(sys.stdin.read())
cmd = req["cmd"]
params = req.get("params", {{}})
with open({log_path:?}, "a") as f:
    f.write(cmd + "\n")
if cmd == "inspect":
    out = {{"ok": True, "result": {{
        "width": 160, "height": 90, "fps": 10.0, "start_frame": 0, "playhead": 0.0,
        "tracks": [{{"id": 1, "name": "Video 1", "clips": 0}}],
        "audio_tracks": [],
        "project_name": "BatchProj", "timeline_id": "tl-batch", "timeline_name": "Main"
    }}}}
elif cmd == "add_track":
    out = {{"ok": True, "result": {{"track": 2}}}}
elif cmd == "batch_sync":
    results = []
    for i, c in enumerate(params.get("clips", [])):
        results.append({{"item": f"mpi-{{i}}", "clip": f"clip-{{i}}", "track": c["track"], "start": c["start"]}})
    out = {{"ok": True, "result": {{"results": results}}}}
else:
    out = {{"ok": False, "error": f"unexpected {{cmd}}"}}
print(json.dumps(out))
"#,
        log_path = call_log.to_string_lossy()
    );
    std::fs::write(&fake_py, script).unwrap();
    std::fs::set_permissions(&fake_py, std::fs::Permissions::from_mode(0o700)).unwrap();

    let env = ResolveEnvironment {
        python_bin: fake_py,
        is_builtin_python: true,
        script_api: None,
        script_lib: None,
        python_path: None,
        use_flatpak_host: false,
    };
    let mut resolve = ResolveStudioAdapter::with_env(env);
    let mut project = Project::default();
    let id1 = project.add_cue(0.0, 0.4, "Um");
    let id2 = project.add_cue(0.5, 0.9, "Dois");
    let id3 = project.add_cue(1.0, 1.4, "Three");
    let opts = PushOptions {
        settings: RenderSettings { width: 160, height: 90, fps: 10.0 },
        placement: Placement::SrtTimes,
        track: TrackChoice::New,
        only: None,
        force: false,
    };
    assert_eq!(push_resolve_to_dir(&mut project, &mut resolve, &opts, &mut |_| {}, &dir).unwrap(), 3);
    assert!(project.clip("DaVinci Resolve", id1).is_some());
    assert!(project.clip("DaVinci Resolve", id2).is_some());
    assert!(project.clip("DaVinci Resolve", id3).is_some());

    let calls: Vec<String> = std::fs::read_to_string(&call_log)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    // Only 3 bridge calls total (inspect, add_track, batch_sync) regardless of cue count!
    assert_eq!(calls, vec!["inspect", "add_track", "batch_sync"]);

    let _ = std::fs::remove_dir_all(&dir);
}
