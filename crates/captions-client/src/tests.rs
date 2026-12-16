use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Modern,
    Legacy,
    Starting,
}

/// Fake editor: records `engine.execute` commands and answers like the real ones.
fn fake(mode: Mode, editor: Editor) -> (u16, Arc<Mutex<Vec<(String, Value)>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    let log2 = log.clone();
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(s) = conn else { return };
            let log = log2.clone();
            std::thread::spawn(move || {
                let mut w = s.try_clone().unwrap();
                let mut r = BufReader::new(s);
                let mut line = String::new();
                let mut authed = false;
                let mut startup_attempts = 0;
                loop {
                    line.clear();
                    if r.read_line(&mut line).unwrap_or(0) == 0 {
                        return;
                    }
                    let q: Value = serde_json::from_str(&line).unwrap();
                    let id = q["id"].clone();
                    let method = q["method"].as_str().unwrap_or("");
                    let reply = if method == "auth" {
                        if mode == Mode::Legacy {
                            writeln!(w, "{}", json!({"ok":false,"error":"control authentication failed; closing the connection"})).unwrap();
                            return;
                        }
                        if q["params"]["token"] == "secret" {
                            authed = true;
                            json!({"id": id, "ok": true, "result": {}})
                        } else {
                            json!({"id": id, "ok": false, "error": "control authentication failed"})
                        }
                    } else if (mode == Mode::Legacy && q["token"] != "secret") || (mode == Mode::Modern && !authed) {
                        json!({"id": id, "ok": false, "error": "control authentication failed"})
                    } else if method == "engine.commands" && mode == Mode::Starting && startup_attempts < 2 {
                        startup_attempts += 1;
                        json!({"id": id, "ok": false, "error": "FilmCraft is still starting; send the request again"})
                    } else if method == "engine.commands" {
                        json!({"id": id, "ok": true, "result": []})
                    } else {
                        let cmd = q["params"]["command"].as_str().unwrap_or("").to_string();
                        log.lock().unwrap().push((cmd.clone(), q["params"]["params"].clone()));
                        let result = match (editor, cmd.as_str()) {
                            (_, "file.import") => json!({"items": [900011], "errors": []}),
                            (Editor::FilmCraft, "timeline.place") => json!({"clips": [900013]}),
                            (Editor::EffectCraft, "layer.addItem") => json!({"layer": 896}),
                            (Editor::FilmCraft, "sequence.inspect") => json!({
                                "playhead": 254016000000i64 * 3,
                                "settings": {"width": 1280, "height": 720, "frame_rate": {"num": 24000, "den": 1001}},
                                "video": [{"id": 15, "name": "Video 1", "items": [{}, {}]}, {"id": 16, "name": "Video 2", "items": []}]
                            }),
                            (Editor::EffectCraft, "comp.info") => json!({"activeComp": {"width": 1920, "height": 1080, "frameRate": 29.97, "time": 2.5}}),
                            _ => json!({}),
                        };
                        json!({"id": id, "ok": true, "result": result})
                    };
                    w.write_all(format!("{}\n", reply).as_bytes()).unwrap();
                }
            });
        }
    });
    (port, log)
}

#[test]
fn modern_auth_then_filmcraft_flow() {
    let (port, log) = fake(Mode::Modern, Editor::FilmCraft);
    let mut c = ControlClient::connect(Editor::FilmCraft, port, Some("secret")).unwrap();
    let info = c.sequence_info().unwrap();
    assert_eq!((info.width, info.height), (1280, 720));
    assert!((info.fps - 23.976).abs() < 0.01);
    assert!((info.playhead - 3.0).abs() < 1e-9);
    assert_eq!(info.tracks.len(), 2);
    assert_eq!(info.tracks[0].clips, 2);
    let item = c.import_media("/tmp/a.mov").unwrap();
    assert_eq!(item, json!(900011));
    let clip = c.place_clip(&item, &json!(16), 4.5).unwrap();
    assert_eq!(clip, json!(900013));
    c.delete_clip(&clip).unwrap();
    let l = log.lock().unwrap();
    let place = l.iter().find(|(c, _)| c == "timeline.place").unwrap();
    assert_eq!(place.1["track"], 16);
    assert_eq!(place.1["seconds"], 4.5);
    assert_eq!(l.last().unwrap().0, "timeline.delete");
    assert_eq!(l.last().unwrap().1["clips"][0], 900013);
}

#[test]
fn legacy_per_frame_token() {
    let (port, _) = fake(Mode::Legacy, Editor::FilmCraft);
    let mut c = ControlClient::connect(Editor::FilmCraft, port, Some("secret")).unwrap();
    assert!(c.sequence_info().is_ok());
}

#[test]
fn wrong_token_is_rejected() {
    let (port, _) = fake(Mode::Modern, Editor::FilmCraft);
    assert!(matches!(ControlClient::connect(Editor::FilmCraft, port, Some("nope")), Err(ClientError::Auth(_))));
}

#[test]
fn waits_for_editor_to_finish_starting() {
    let (port, _) = fake(Mode::Starting, Editor::FilmCraft);
    let mut c = ControlClient::connect(Editor::FilmCraft, port, Some("secret")).unwrap();
    assert!(c.sequence_info().is_ok());
}

#[test]
fn effectcraft_flow_interprets_alpha_and_adds_layer() {
    let (port, log) = fake(Mode::Modern, Editor::EffectCraft);
    let mut c = ControlClient::connect(Editor::EffectCraft, port, Some("secret")).unwrap();
    let info = c.sequence_info().unwrap();
    assert_eq!((info.width, info.height), (1920, 1080));
    let item = c.import_media("/tmp/a.mov").unwrap();
    let layer = c.place_clip(&item, &Value::Null, 2.0).unwrap();
    assert_eq!(layer, json!(896));
    c.delete_clip(&layer).unwrap();
    let cmds: Vec<String> = log.lock().unwrap().iter().map(|(c, _)| c.clone()).collect();
    assert!(cmds.contains(&"file.interpretFootage".to_string()));
    assert_eq!(cmds.last().unwrap(), "edit.clear");
}

#[test]
fn connection_refused_is_reported() {
    // Use a closed port outside the ephemeral range (32768..60999) so parallel
    // tests calling `TcpListener::bind("127.0.0.1:0")` cannot race and reuse it.
    assert!(matches!(ControlClient::connect(Editor::FilmCraft, 1, None), Err(ClientError::Connect(..))));
}

#[test]
fn token_is_64_hex() {
    let t = generate_token().unwrap();
    assert_eq!(t.len(), 64);
    assert!(t.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn rejects_unreliable_responses_as_unknown_outcomes() {
    for response in ["{\"ok\":true,\"result\":{}}\n".to_string(), "{broken}\n".to_string(), format!("{}\n", "x".repeat(MAX_LINE))] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let thread = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut writer = stream.try_clone().unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            writeln!(writer, "{}", json!({"id":request["id"],"ok":true,"result":[]})).unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            let _ = writer.write_all(response.as_bytes());
        });
        let mut client = ControlClient::connect(Editor::FilmCraft, port, None).unwrap();
        assert!(matches!(client.execute("timeline.place", json!({})), Err(ClientError::OutcomeUnknown)));
        assert!(matches!(client.execute("timeline.place", json!({})), Err(ClientError::Closed)));
        thread.join().unwrap();
    }
}

#[test]
fn effectcraft_import_propagates_alpha_interpretation_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        for i in 0..3 {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let q: Value = serde_json::from_str(&line).unwrap();
            let reply = match i {
                0 => json!({"id":q["id"],"ok":true,"result":[]}),
                1 => json!({"id":q["id"],"ok":true,"result":{"items":[123]}}),
                _ => json!({"id":q["id"],"ok":false,"error":"alpha interpretation failed"}),
            };
            writeln!(writer, "{reply}").unwrap();
        }
    });
    let mut client = ControlClient::connect(Editor::EffectCraft, port, None).unwrap();
    assert!(matches!(client.import_media("/tmp/a.mov"), Err(ClientError::Remote(message)) if message.contains("alpha")));
    thread.join().unwrap();
}

#[test]
fn filmcraft_resolves_audio_tracks_via_metadata_get() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        for _ in 0..4 {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            let q: Value = serde_json::from_str(&line).unwrap();
            let method = q["method"].as_str().unwrap_or("");
            let cmd = q["params"]["command"].as_str().unwrap_or("");
            let res = match (method, cmd) {
                ("engine.commands", _) => json!([]),
                ("engine.execute", "sequence.inspect") => json!({
                    "settings": {"width": 1920, "height": 1080, "frame_rate": {"num": 30, "den": 1}},
                    "playhead": 0,
                    "video": [],
                    "audio": [{
                        "id": 18,
                        "name": "Audio 1",
                        "items": [{
                            "clip": 30,
                            "item": 900011,
                            "name": "voiceover.mp3",
                            "start": 254016000000_i64,
                            "end": 1270080000000_i64,
                            "duration": 1016064000000_i64,
                            "sourceIn": 0
                        }]
                    }]
                }),
                ("engine.execute", "project.inspect") => json!({"root": {"children": []}}),
                ("engine.execute", "metadata.get") => json!({
                    "fields": [
                        {"name": "Name", "section": "Clip", "value": "voiceover.mp3"},
                        {"name": "File Path", "section": "File", "value": "/tmp/voiceover.mp3"}
                    ]
                }),
                _ => json!({}),
            };
            writeln!(writer, "{}", json!({"id": q["id"], "ok": true, "result": res})).unwrap();
        }
    });
    let mut client = ControlClient::connect(Editor::FilmCraft, port, None).unwrap();
    let info = client.sequence_info().unwrap();
    assert_eq!(info.audio_tracks.len(), 1);
    assert_eq!(info.audio_tracks[0].name, "Audio 1");
    assert_eq!(info.audio_tracks[0].clips.len(), 1);
    assert_eq!(info.audio_tracks[0].clips[0].path, "/tmp/voiceover.mp3");
    assert!((info.audio_tracks[0].clips[0].timeline_start - 1.0).abs() < 0.01);
    assert!((info.audio_tracks[0].clips[0].duration - 4.0).abs() < 0.01);
    drop(client);
    thread.join().unwrap();
}

#[test]
fn effectcraft_resolves_audio_layers_via_item_metadata() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let thread = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        for _ in 0..4 {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            let q: Value = serde_json::from_str(&line).unwrap();
            let method = q["method"].as_str().unwrap_or("");
            let cmd = q["params"]["command"].as_str().unwrap_or("");
            let res = match (method, cmd) {
                ("engine.commands", _) => json!([]),
                ("engine.execute", "comp.info") => json!({
                    "width": 1920,
                    "height": 1080,
                    "frameRate": 30.0,
                    "layers": [
                        {"id": 896, "name": "voice.mp3", "type": "Footage", "start": 0.0, "in": 1.5, "out": 12.5, "switches": {"audio": true, "video": true}},
                        {"id": 377, "name": "Title", "type": "Text", "start": 0.0, "in": 0.0, "out": 10.0, "switches": {"audio": true}}
                    ]
                }),
                ("engine.execute", "project.summary") => json!({
                    "items": [
                        {"id": 895, "name": "voice.mp3", "type": "Audio", "duration": 60.0}
                    ]
                }),
                ("engine.execute", "item.metadata") => json!({
                    "item": {
                        "id": 895,
                        "name": "voice.mp3",
                        "type": "Audio",
                        "hasAudio": true,
                        "path": "/tmp/voice.mp3"
                    }
                }),
                _ => json!({}),
            };
            writeln!(writer, "{}", json!({"id": q["id"], "ok": true, "result": res})).unwrap();
        }
    });
    let mut client = ControlClient::connect(Editor::EffectCraft, port, None).unwrap();
    let info = client.sequence_info().unwrap();
    assert_eq!(info.audio_tracks.len(), 1);
    assert_eq!(info.audio_tracks[0].name, "L1 · voice.mp3");
    assert_eq!(info.audio_tracks[0].clips.len(), 1);
    assert_eq!(info.audio_tracks[0].clips[0].path, "/tmp/voice.mp3");
    assert!((info.audio_tracks[0].clips[0].timeline_start - 1.5).abs() < 0.01);
    assert!((info.audio_tracks[0].clips[0].duration - 11.0).abs() < 0.01);
    drop(client);
    thread.join().unwrap();
}

#[test]
fn extracts_portrait_and_vertical_flag_resolutions() {
    let fc_portrait = ControlClient::sequence_info_from_timeline(
        Editor::FilmCraft,
        &json!({
            "settings": {"width": 1080, "height": 1920, "frame_rate": {"num": 30, "den": 1}},
            "playhead": 0,
            "video": []
        }),
    );
    assert_eq!((fc_portrait.width, fc_portrait.height), (1080, 1920));

    let fc_flagged = ControlClient::sequence_info_from_timeline(
        Editor::FilmCraft,
        &json!({
            "settings": {"width": "1920", "height": "1080", "useVerticalResolution": "1", "frame_rate": {"num": 30, "den": 1}},
            "playhead": 0,
            "video": []
        }),
    );
    assert_eq!((fc_flagged.width, fc_flagged.height), (1080, 1920));

    let ec_portrait = ControlClient::sequence_info_from_timeline(
        Editor::EffectCraft,
        &json!({
            "activeComp": {"width": 1080.0, "height": 1920.0, "frameRate": 60.0, "time": 0.0}
        }),
    );
    assert_eq!((ec_portrait.width, ec_portrait.height), (1080, 1920));
    assert!((ec_portrait.fps - 60.0).abs() < 1e-6);
}
