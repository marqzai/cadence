use super::*;
use crate::adapter::{EditorAdapter, PlaceClipRequest};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
#[test]
fn resolve_adapter_roundtrip_with_fake_python_bridge() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("cadence-resolve-mock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let fake_py = dir.join("fake-resolve-python");
    // Fake interpreter ignores `-c <script>` and processes the JSON stdin directly.
    let script = r#"#!/usr/bin/env python3
import json, sys
req = json.loads(sys.stdin.read())
cmd = req["cmd"]
params = req.get("params", {})
if cmd == "ping":
    out = {"ok": True, "result": {"version": "21.1.0", "product": "DaVinci Resolve Studio", "project_name": "Demo", "timeline_name": "Main"}}
elif cmd == "inspect":
    out = {"ok": True, "result": {
        "width": 1920, "height": 1080, "fps": 29.97, "start_frame": 108000, "playhead": 4.5,
        "tracks": [{"id": 1, "name": "Video 1", "clips": 2}],
        "audio_tracks": [{"id": 1, "name": "Audio 1", "clips": [{"name": "voice.wav", "path": "/tmp/voice.wav", "timeline_start": 1.0, "source_in": 0.5, "duration": 12.0}]}],
        "project_name": "Demo", "timeline_id": "tl-uid-1", "timeline_name": "Main"
    }}
elif cmd == "add_track":
    out = {"ok": True, "result": {"track": 2}}
elif cmd == "import":
    out = {"ok": True, "result": {"item": "mpi-uid-99", "path": params["path"]}}
elif cmd == "place":
    out = {"ok": True, "result": {"clip": "tli-uid-42", "track": params["track"], "start": params["start"]}}
elif cmd == "delete":
    out = {"ok": True, "result": {"deleted": params["clip"]}}
elif cmd == "set_playhead":
    out = {"ok": True, "result": {"timecode": "01:00:05:00"}}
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
    let mut adapter = ResolveStudioAdapter::with_env(env);

    let status = adapter.ping();
    assert!(status.connected);
    assert_eq!(status.project_name.as_deref(), Some("Demo"));

    let seq = adapter.inspect_sequence().unwrap();
    assert_eq!(seq.width, 1920);
    assert_eq!(seq.height, 1080);
    assert!((seq.fps - 29.97).abs() < 0.01);
    assert_eq!(seq.tracks.len(), 1);
    assert_eq!(seq.audio_tracks.len(), 1);
    assert_eq!(seq.audio_tracks[0].clips[0].path, "/tmp/voice.wav");

    let ident = adapter.target_identity().unwrap();
    assert_eq!(ident.target_id, json!("tl-uid-1"));
    assert_eq!(ident.project_path.as_deref(), Some("Demo"));

    let track = adapter.add_video_track().unwrap();
    assert_eq!(track, json!(2));

    let item = adapter.import_clip(Path::new("/tmp/cue_0001.mov")).unwrap();
    assert_eq!(item, json!("mpi-uid-99"));

    let placed = adapter
        .place_clip(PlaceClipRequest {
            item_id: item,
            track,
            start: 2.5,
            duration: 1.2,
        })
        .unwrap();
    assert_eq!(placed.clip_id, json!("tli-uid-42"));
    assert_eq!(placed.track, json!(2));

    adapter.remove_clip(&placed.clip_id).unwrap();
    adapter.set_playhead(5.0).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolve_adapter_roundtrip_with_lua_bridge_ipc() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    let dir = std::env::temp_dir().join(format!("cadence-resolve-lua-mock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(dir.join("heartbeat.txt"), now.to_string()).unwrap();
    assert!(resolve_bridge_alive(&dir));

    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = stop.clone();
    let dir_bg = dir.clone();
    let worker = std::thread::spawn(move || {
        let req_path = dir_bg.join("req.json");
        while !stop_bg.load(Ordering::Relaxed) {
            if req_path.exists() {
                if let Ok(raw) = std::fs::read_to_string(&req_path) {
                    let _ = std::fs::remove_file(&req_path);
                    if let Ok(req) = serde_json::from_str::<Value>(&raw) {
                        let id = req["id"].as_str().unwrap_or("0");
                        let cmd = req["cmd"].as_str().unwrap_or("");
                        let params = &req["params"];
                        let reply = match cmd {
                            "ping" => json!({"ok": true, "result": {"version": "20.0.0", "product": "DaVinci Resolve", "project_name": "FreeProj", "timeline_name": "TL1", "bridge": "lua"}}),
                            "inspect" => json!({"ok": true, "result": {
                                "width": 1920, "height": 1080, "fps": 30.0, "start_frame": 0, "playhead": 2.0,
                                "tracks": [{"id": 1, "name": "Video 1", "clips": 1}],
                                "audio_tracks": [],
                                "project_name": "FreeProj", "timeline_id": "tl-free-1", "timeline_name": "TL1"
                            }}),
                            "add_track" => json!({"ok": true, "result": {"track": 2}}),
                            "import" => json!({"ok": true, "result": {"item": "mpi-lua-1", "path": params["path"]}}),
                            "place" => json!({"ok": true, "result": {"clip": "tli-lua-7", "track": params["track"], "start": params["start"]}}),
                            "delete" => json!({"ok": true, "result": {"deleted": params["clip"]}}),
                            "set_playhead" => json!({"ok": true, "result": {"timecode": "00:00:04:00"}}),
                            _ => json!({"ok": false, "error": format!("unknown {cmd}")}),
                        };
                        let tmp = dir_bg.join(format!("res_{id}.tmp"));
                        let dst = dir_bg.join(format!("res_{id}.json"));
                        std::fs::write(&tmp, serde_json::to_vec(&reply).unwrap()).unwrap();
                        std::fs::rename(&tmp, &dst).unwrap();
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    });

    let mut adapter = ResolveStudioAdapter::with_bridge_dir(dir.clone());
    assert_eq!(adapter.transport(), ResolveTransport::LuaBridge);

    let status = adapter.ping();
    assert!(status.connected);
    assert!(status.message.contains("via Bridge"));
    assert_eq!(status.project_name.as_deref(), Some("FreeProj"));

    let seq = adapter.inspect_sequence().unwrap();
    assert_eq!(seq.width, 1920);
    assert_eq!(seq.tracks.len(), 1);

    let track = adapter.add_video_track().unwrap();
    assert_eq!(track, json!(2));

    let item = adapter.import_clip(Path::new("/tmp/cue_0001.mov")).unwrap();
    let placed = adapter
        .place_clip(PlaceClipRequest {
            item_id: item,
            track,
            start: 1.5,
            duration: 2.0,
        })
        .unwrap();
    assert_eq!(placed.clip_id, json!("tli-lua-7"));

    adapter.remove_clip(&placed.clip_id).unwrap();
    adapter.set_playhead(4.0).unwrap();

    stop.store(true, Ordering::Relaxed);
    let _ = worker.join();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolve_scripts_support_vertical_orientation_and_custom_settings() {
    assert!(RESOLVE_BRIDGE_PY.contains("useCustomSettings"));
    assert!(RESOLVE_BRIDGE_PY.contains("useVerticalResolution"));
    assert!(RESOLVE_LUA_BRIDGE.contains("useCustomSettings"));
    assert!(RESOLVE_LUA_BRIDGE.contains("useVerticalResolution"));

    let (seq, _) = parse_inspect_value(&json!({
        "width": 1080,
        "height": 1920,
        "fps": 30.0,
        "playhead": 0.0,
        "video_tracks": [],
        "audio_tracks": [],
        "timeline_id": "tl-vert",
        "timeline_name": "Reels",
        "project_name": "Demo"
    }));
    assert_eq!((seq.width, seq.height), (1080, 1920));

    let (seq_flagged, _) = parse_inspect_value(&json!({
        "width": "1920",
        "height": "1080",
        "useVerticalResolution": "1",
        "fps": 30.0,
        "playhead": 0.0,
        "video_tracks": [],
        "audio_tracks": [],
        "timeline_id": "tl-vert-2",
        "timeline_name": "Shorts",
        "project_name": "Demo"
    }));
    assert_eq!((seq_flagged.width, seq_flagged.height), (1080, 1920));
}
