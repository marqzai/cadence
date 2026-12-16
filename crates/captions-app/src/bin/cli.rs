//! cadence-cli: full headless CLI for Cadence projects, transcription, rendering, FCPXML, MCP, and live editors.

use cadence::mcp::{curves_catalog_json, fonts_catalog_json, run_stdio, templates_catalog_json};
use cadence::transcribe::{
    history_dir, run_transcription, save_history, timed_cues_from_transcript, CueGrouping, WhisperModel,
};
use cadence::{
    export_fcpxml_package, export_png_sequences, push, push_resolve, Placement, PushOptions, TrackChoice,
};
use captions_client::{ControlClient, Editor, EditorAdapter, ResolveStudioAdapter};
use captions_core::encode::{self, OverlayBackground};
use captions_core::patch::{apply_cue_patch, apply_global_patch, apply_word_patch, regroup_cues};
use captions_core::project::{config_dir, list_presets, Project};
use captions_core::render::RenderSettings;
use captions_core::templates;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const USAGE: &str = "cadence-cli <command> [options]

Discovery:
  templates [--json]                                        list all 41 templates and parameters
  curves [--json]                                           list all 18 Bezier curve presets
  fonts [--bundled-only] [--json]                           list bundled OFL and system fonts
  presets list [--json]                                     list user-saved presets
  presets apply <name> <proj.ccproj> [--json]               apply a saved preset to a project

Transcription:
  transcribe <audio> --out <proj.ccproj> [--model light|balanced|accurate]
             [--lang auto|pt|en] [--grouping word|phrases|segments] [--template <id>] [--json]

Project (.ccproj):
  project new <proj.ccproj> [--template <id>] [--srt <file.srt>] [--json]
  project inspect <proj.ccproj> [--json]
  project set-global <proj.ccproj> --patch <json> [--json]
  project set-cue <proj.ccproj> --cue <id> --patch <json> [--json]
  project set-word <proj.ccproj> --cue <id> --word <idx> --patch <json> [--json]
  project regroup <proj.ccproj> --ranges <json> [--json]
  project export-srt <proj.ccproj> <out.srt> [--json]

Rendering:
  render frame <proj.ccproj> --t <sec> [--cue <id>] --out <frame.png> [--w --h] [--json]
  render mov <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps] [--json]
  render png <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps] [--json]
  render fcpxml <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps] [--json]
  render overlay <proj.ccproj> <out.mov|.mp4|.webm> [--bg alpha|green|black] [--w --h --fps] [--json]
  render <template> <text> <out.mov> [--dur S] [--w W --h H --fps N]

Editors (FilmCraft, EffectCraft, DaVinci Resolve):
  editor status --editor resolve [--json]
  editor tracks --editor film|effect|resolve [--port P] [--token T] [--json]
  editor push <proj.ccproj> --editor film|effect|resolve [--cue <id>] [--placement srt|playhead|start]
              [--track auto|new|<id>] [--port P] [--token T] [--w --h --fps] [--force] [--json]

Automation / Shortcuts:
  mcp                                                       start the MCP JSON-RPC server over stdio
  previews [dir]                                            generate preview GIFs for all templates
  srt <file.srt> <template> <out_dir> [--w --h --fps]
  png <file.srt> <template> <out_dir> [--w --h --fps]
  push <file.srt> <template> --editor film|effect|resolve [options]";

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).cloned()
}

fn number<T: std::str::FromStr>(args: &[String], key: &str, default: T) -> Result<T, String> {
    match args.iter().position(|arg| arg == key) {
        None => Ok(default),
        Some(i) => args
            .get(i + 1)
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| format!("{key}: provide a valid number")),
    }
}

fn opt_number<T: std::str::FromStr>(args: &[String], key: &str) -> Result<Option<T>, String> {
    match args.iter().position(|arg| arg == key) {
        None => Ok(None),
        Some(i) => args
            .get(i + 1)
            .and_then(|value| value.parse().ok())
            .map(Some)
            .ok_or_else(|| format!("{key}: provide a valid number")),
    }
}

fn settings(args: &[String]) -> Result<RenderSettings, String> {
    let d = RenderSettings::default();
    let settings = RenderSettings {
        width: number(args, "--w", d.width)?,
        height: number(args, "--h", d.height)?,
        fps: number(args, "--fps", d.fps)?,
    };
    if settings.width == 0 || settings.height == 0 || !settings.fps.is_finite() || settings.fps <= 0.0 {
        return Err("width, height, and fps must be positive and finite".into());
    }
    Ok(settings)
}

fn placement(args: &[String]) -> Result<Placement, String> {
    match args.iter().position(|a| a == "--placement") {
        None => Ok(Placement::SrtTimes),
        Some(i) => match args.get(i + 1).map(String::as_str) {
            Some("srt") => Ok(Placement::SrtTimes),
            Some("playhead") => Ok(Placement::Playhead),
            Some("start") => Ok(Placement::Start),
            _ => Err("--placement must be srt, playhead, or start".into()),
        },
    }
}

fn parse_track_choice(args: &[String]) -> TrackChoice {
    match arg(args, "--track").as_deref() {
        Some("new") => TrackChoice::New,
        Some("auto") | None => TrackChoice::Auto,
        Some(t) => TrackChoice::Existing(t.parse::<u64>().map(Value::from).unwrap_or_else(|_| Value::from(t))),
    }
}

fn parse_json_arg(raw: &str, label: &str) -> Result<Value, String> {
    // Allow `@file.json` to read JSON payload from disk for large patches.
    let content = if let Some(path) = raw.strip_prefix('@') {
        std::fs::read_to_string(path).map_err(|e| format!("{label}: failed to read {path}: {e}"))?
    } else {
        raw.to_string()
    };
    serde_json::from_str(&content).map_err(|e| format!("{label}: invalid JSON: {e}"))
}

fn print_json(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string()));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json_mode = has_flag(&args, "--json");
    if let Err(e) = run(&args) {
        if json_mode {
            print_json(&json!({ "ok": false, "error": e }));
        } else {
            eprintln!("error: {e}");
        }
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let json_mode = has_flag(args, "--json");

    match cmd {
        "" | "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "mcp" => run_stdio(),
        "templates" => {
            if json_mode {
                print_json(&templates_catalog_json());
            } else {
                for t in templates::all() {
                    println!("{:<22} {}", t.id, t.name);
                }
            }
            Ok(())
        }
        "curves" => {
            let catalog = curves_catalog_json();
            if json_mode {
                print_json(&catalog);
            } else {
                for c in catalog["curves"].as_array().unwrap() {
                    println!(
                        "{:<16} p1=[{:.2}, {:.2}]  p2=[{:.2}, {:.2}]",
                        c["name"].as_str().unwrap_or(""),
                        c["p1"][0].as_f64().unwrap_or(0.0),
                        c["p1"][1].as_f64().unwrap_or(0.0),
                        c["p2"][0].as_f64().unwrap_or(1.0),
                        c["p2"][1].as_f64().unwrap_or(1.0),
                    );
                }
            }
            Ok(())
        }
        "fonts" => {
            let bundled_only = has_flag(args, "--bundled-only");
            let catalog = fonts_catalog_json(bundled_only);
            if json_mode {
                print_json(&catalog);
            } else {
                for f in catalog["fonts"].as_array().unwrap() {
                    println!("{}", f.as_str().unwrap_or(""));
                }
            }
            Ok(())
        }
        "presets" => run_presets(&args[1..], json_mode),
        "transcribe" => run_transcribe(&args[1..], json_mode),
        "project" => run_project(&args[1..], json_mode),
        "render" => run_render(&args[1..], json_mode),
        "editor" => run_editor(&args[1..], json_mode),
        "previews" => {
            let dir = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "assets/previews".into()));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for def in templates::all() {
                let gif = encode::render_preview_gif(def, 256, 144, 20).map_err(|e| e.to_string())?;
                std::fs::write(dir.join(format!("{}.gif", def.id)), gif).map_err(|e| e.to_string())?;
            }
            if json_mode {
                print_json(&json!({ "ok": true, "dir": dir, "count": templates::all().len() }));
            }
            Ok(())
        }
        "srt" | "png" | "push" => run_legacy_srt(cmd, args, json_mode),
        _ => Err(USAGE.into()),
    }
}

fn run_presets(args: &[String], json_mode: bool) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("list");
    let cfg_dir = config_dir();
    match sub {
        "list" => {
            let presets = list_presets(&cfg_dir);
            if json_mode {
                print_json(&json!({ "count": presets.len(), "presets": presets }));
            } else if presets.is_empty() {
                println!("No saved presets in {}", cfg_dir.display());
            } else {
                for p in presets {
                    println!("{:<24} ({})", p.name, p.template);
                }
            }
            Ok(())
        }
        "apply" => {
            let (Some(name), Some(proj_path)) = (args.get(1), args.get(2)) else {
                return Err("usage: presets apply <name> <proj.ccproj> [--json]".into());
            };
            let presets = list_presets(&cfg_dir);
            let preset = presets
                .into_iter()
                .find(|p| p.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| format!("preset not found: {name}"))?;
            let path = PathBuf::from(proj_path);
            let mut project = Project::load(&path).map_err(|e| e.to_string())?;
            project.template = preset.template.clone();
            project.style = preset.style.clone();
            project.save(&path).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "preset": preset.name, "project_path": path }));
            } else {
                println!("Preset '{}' applied to {}", preset.name, path.display());
            }
            Ok(())
        }
        _ => Err("usage: presets list | presets apply <name> <proj.ccproj>".into()),
    }
}

fn run_transcribe(args: &[String], json_mode: bool) -> Result<(), String> {
    let audio = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("usage: transcribe <audio> --out <proj.ccproj> [--model light|balanced|accurate] [--lang auto|pt|en] [--grouping word|phrases|segments] [--json]")?;
    let out_path = PathBuf::from(arg(args, "--out").ok_or("--out <proj.ccproj> is required")?);
    let model = match arg(args, "--model").as_deref().unwrap_or("balanced") {
        "light" => WhisperModel::Light,
        "balanced" => WhisperModel::Balanced,
        "accurate" => WhisperModel::Accurate,
        other => return Err(format!("invalid --model: {other} (use light, balanced, or accurate)")),
    };
    let lang = arg(args, "--lang").unwrap_or_else(|| "auto".into());
    let grouping = match arg(args, "--grouping").as_deref().unwrap_or("phrases") {
        "word" => CueGrouping::WordByWord,
        "phrases" => CueGrouping::ShortPhrases,
        "segments" => CueGrouping::Segments,
        other => return Err(format!("invalid --grouping: {other} (use word, phrases, or segments)")),
    };

    let record = run_transcription(Path::new(audio), model, &lang, |pct, msg| {
        if !json_mode {
            eprintln!("[{:>3}%] {msg}", (pct * 100.0).round() as u32);
        }
    })?;
    let _ = save_history(&history_dir(), &record);

    let mut project = if out_path.exists() {
        Project::load(&out_path).map_err(|e| e.to_string())?
    } else {
        Project::default()
    };
    if let Some(tid) = arg(args, "--template") {
        let def = templates::find(&tid).ok_or_else(|| format!("unknown template: {tid}"))?;
        project.template = def.id.to_string();
        project.style = def.default_style();
    }
    project.cues.clear();
    let timed = timed_cues_from_transcript(&record, grouping);
    for c in timed {
        project.add_cue_with_words(c.start, c.end, &c.text, c.words);
    }
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    project.save(&out_path).map_err(|e| e.to_string())?;

    if json_mode {
        print_json(&json!({
            "ok": true,
            "project_path": out_path,
            "cue_count": project.cues.len(),
            "transcript": record
        }));
    } else {
        println!("Transcription complete: {} cues saved to {}", project.cues.len(), out_path.display());
    }
    Ok(())
}

fn run_project(args: &[String], json_mode: bool) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    match sub {
        "new" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: project new <proj.ccproj> [--template <id>] [--srt <file.srt>]")?);
            let mut project = Project::default();
            if let Some(tid) = arg(args, "--template") {
                let def = templates::find(&tid).ok_or_else(|| format!("unknown template: {tid}"))?;
                project.apply_to_all(def.id, &def.default_style());
            }
            if let Some(srt_path) = arg(args, "--srt") {
                let content = std::fs::read_to_string(&srt_path).map_err(|e| e.to_string())?;
                project.import_srt(&content).map_err(|e| e.to_string())?;
            }
            if let Some(parent) = proj_path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
            }
            project.save(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({
                    "ok": true,
                    "project_path": proj_path,
                    "template": project.template,
                    "cue_count": project.cues.len()
                }));
            } else {
                println!("Project created at {} ({} cues)", proj_path.display(), project.cues.len());
            }
            Ok(())
        }
        "inspect" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: project inspect <proj.ccproj> [--json]")?);
            let project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&serde_json::to_value(&project).map_err(|e| e.to_string())?);
            } else {
                println!("Global template: {} | Font: {} | Cues: {}", project.template, project.style.font_family, project.cues.len());
                for c in &project.cues {
                    let tpl = c.template.as_deref().unwrap_or(&project.template);
                    println!("  #{:<3} [{:>6.2}s -> {:>6.2}s] ({tpl}) {}", c.id, c.start, c.end, c.text.replace('\n', " / "));
                }
            }
            Ok(())
        }
        "set-global" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: project set-global <proj.ccproj> --patch <json>")?);
            let raw = arg(args, "--patch").ok_or("--patch <json> is required")?;
            let patch = parse_json_arg(&raw, "--patch")?;
            let mut project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            apply_global_patch(&mut project, &patch).map_err(|e| e.to_string())?;
            project.save(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "project_path": proj_path, "template": project.template, "style": project.style }));
            } else {
                println!("Global style updated in {}", proj_path.display());
            }
            Ok(())
        }
        "set-cue" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: project set-cue <proj.ccproj> --cue <id> --patch <json>")?);
            let cue_id: u64 = opt_number(args, "--cue")?.ok_or("--cue <id> is required")?;
            let raw = arg(args, "--patch").ok_or("--patch <json> is required")?;
            let patch = parse_json_arg(&raw, "--patch")?;
            let mut project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            apply_cue_patch(&mut project, cue_id, &patch).map_err(|e| e.to_string())?;
            project.save(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                let cue = project.cues.iter().find(|c| c.id == cue_id);
                print_json(&json!({ "ok": true, "project_path": proj_path, "cue": cue }));
            } else {
                println!("Cue #{cue_id} updated in {}", proj_path.display());
            }
            Ok(())
        }
        "set-word" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: project set-word <proj.ccproj> --cue <id> --word <idx> --patch <json>")?);
            let cue_id: u64 = opt_number(args, "--cue")?.ok_or("--cue <id> is required")?;
            let word_idx: usize = opt_number(args, "--word")?.ok_or("--word <idx> is required")?;
            let raw = arg(args, "--patch").ok_or("--patch <json> is required")?;
            let patch = parse_json_arg(&raw, "--patch")?;
            let mut project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            apply_word_patch(&mut project, cue_id, word_idx, &patch).map_err(|e| e.to_string())?;
            project.save(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                let word = project.cues.iter().find(|c| c.id == cue_id).and_then(|c| c.words.get(word_idx));
                print_json(&json!({ "ok": true, "project_path": proj_path, "cue_id": cue_id, "word_index": word_idx, "word": word }));
            } else {
                println!("Word #{word_idx} of cue #{cue_id} updated in {}", proj_path.display());
            }
            Ok(())
        }
        "regroup" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: project regroup <proj.ccproj> --ranges <json>")?);
            let raw = arg(args, "--ranges").ok_or("--ranges <json> is required")?;
            let ranges = parse_json_arg(&raw, "--ranges")?;
            let mut project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            let count = regroup_cues(&mut project, &ranges).map_err(|e| e.to_string())?;
            project.save(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "project_path": proj_path, "cue_count": count, "cues": project.cues }));
            } else {
                println!("Project regrouped into {count} cues in {}", proj_path.display());
            }
            Ok(())
        }
        "export-srt" => {
            let (Some(proj_path), Some(out_srt)) = (args.get(1), args.get(2)) else {
                return Err("usage: project export-srt <proj.ccproj> <out.srt>".into());
            };
            let project = Project::load(Path::new(proj_path)).map_err(|e| e.to_string())?;
            let srt = project.export_srt();
            if let Some(parent) = Path::new(out_srt).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
            }
            std::fs::write(out_srt, srt).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "out_srt": out_srt, "cue_count": project.cues.len() }));
            } else {
                println!("SRT exported to {out_srt} ({} cues)", project.cues.len());
            }
            Ok(())
        }
        _ => Err("unknown project subcommand (use: new, inspect, set-global, set-cue, set-word, regroup, export-srt)".into()),
    }
}

fn run_render(args: &[String], json_mode: bool) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    match sub {
        "frame" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: render frame <proj.ccproj> --t <sec> [--cue <id>] --out <frame.png> [--w --h]")?);
            let t: f64 = opt_number(args, "--t")?.ok_or("--t <sec> is required")?;
            let cue_id: Option<u64> = opt_number(args, "--cue")?;
            let out = PathBuf::from(arg(args, "--out").ok_or("--out <frame.png> is required")?);
            let s = settings(args)?;
            let project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            encode::render_project_frame(&project, s, t, cue_id, &out).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "out_path": out, "t": t, "cue_id": cue_id, "width": s.width, "height": s.height }));
            } else {
                println!("{}", out.display());
            }
            Ok(())
        }
        "mov" => {
            let (Some(proj_path), Some(out_dir)) = (args.get(1), args.get(2)) else {
                return Err("usage: render mov <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps]".into());
            };
            let cue_id: Option<u64> = opt_number(args, "--cue")?;
            let s = settings(args)?;
            let project = Project::load(Path::new(proj_path)).map_err(|e| e.to_string())?;
            let dir = PathBuf::from(out_dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut files = Vec::new();
            for cue in project.cues.iter().filter(|c| cue_id.map_or(true, |id| id == c.id)) {
                let (def, style) = project.resolve(cue);
                let out = dir.join(format!("cue_{:04}.mov", cue.id));
                encode::render_cue_mov_with_words(def, &cue.text, &cue.words, &style, s, cue.duration() as f32, &out, |_, _| {})
                    .map_err(|e| e.to_string())?;
                if !json_mode {
                    println!("{}", out.display());
                }
                files.push(out);
            }
            if json_mode {
                print_json(&json!({ "ok": true, "out_dir": dir, "files": files }));
            }
            Ok(())
        }
        "png" => {
            let (Some(proj_path), Some(out_dir)) = (args.get(1), args.get(2)) else {
                return Err("usage: render png <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps]".into());
            };
            let cue_id: Option<u64> = opt_number(args, "--cue")?;
            let s = settings(args)?;
            let project = Project::load(Path::new(proj_path)).map_err(|e| e.to_string())?;
            let dir = PathBuf::from(out_dir);
            let count = export_png_sequences(&project, s, &dir, cue_id, &mut |m| {
                if !json_mode {
                    println!("{m}");
                }
            })?;
            if json_mode {
                print_json(&json!({ "ok": true, "out_dir": dir, "exported_cues": count }));
            } else {
                println!("{count} PNG sequences exported");
            }
            Ok(())
        }
        "fcpxml" => {
            let (Some(proj_path), Some(out_dir)) = (args.get(1), args.get(2)) else {
                return Err("usage: render fcpxml <proj.ccproj> <out_dir> [--cue <id>] [--w --h --fps]".into());
            };
            let cue_id: Option<u64> = opt_number(args, "--cue")?;
            let s = settings(args)?;
            let project = Project::load(Path::new(proj_path)).map_err(|e| e.to_string())?;
            let dir = PathBuf::from(out_dir);
            let res = export_fcpxml_package(&project, s, &dir, cue_id.map(|id| vec![id]), &mut |m| {
                if !json_mode {
                    println!("{m}");
                }
            })?;
            if json_mode {
                print_json(&json!({ "ok": true, "result": res }));
            } else {
                println!("FCPXML package ready: {} ({} clips)", res.fcpxml_path.display(), res.clip_count);
            }
            Ok(())
        }
        "overlay" => {
            let (Some(proj_path), Some(out_file)) = (args.get(1), args.get(2)) else {
                return Err("usage: render overlay <proj.ccproj> <out.mov|.mp4|.webm> [--bg alpha|green|black] [--w --h --fps]".into());
            };
            let bg_str = arg(args, "--bg").unwrap_or_else(|| "alpha".into());
            let bg = OverlayBackground::parse(&bg_str).map_err(|e| e.to_string())?;
            let s = settings(args)?;
            let project = Project::load(Path::new(proj_path)).map_err(|e| e.to_string())?;
            let out = PathBuf::from(out_file);
            encode::render_project_overlay(&project, s, bg, &out, |_, _| {}).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "out_path": out, "bg": bg_str }));
            } else {
                println!("{}", out.display());
            }
            Ok(())
        }
        _ => {
            // Backwards-compatible legacy form: `render <template> <text> <out.mov> [--dur S] [--w --h --fps]`
            let (Some(id), Some(text), Some(out)) = (args.first(), args.get(1), args.get(2)) else {
                return Err(USAGE.into());
            };
            let def = templates::find(id).ok_or_else(|| format!("unknown template: {id}"))?;
            let dur: f32 = number(args, "--dur", 3.0)?;
            if !dur.is_finite() || dur <= 0.0 {
                return Err("--dur must be positive and finite".into());
            }
            encode::render_cue_mov(def, text, &def.default_style(), settings(args)?, dur, &PathBuf::from(out), |_, _| {})
                .map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "out_path": out }));
            }
            Ok(())
        }
    }
}

fn run_editor(args: &[String], json_mode: bool) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    match sub {
        "status" => {
            let editor = arg(args, "--editor").unwrap_or_else(|| "resolve".into());
            match editor.as_str() {
                "resolve" | "davinci" => {
                    let mut resolve = ResolveStudioAdapter::auto();
                    let status = resolve.ping();
                    if json_mode {
                        print_json(&json!({
                            "ok": status.connected,
                            "editor": "DaVinci Resolve",
                            "status": status,
                            "environment": resolve.environment()
                        }));
                        if !status.connected {
                            std::process::exit(1);
                        }
                        return Ok(());
                    } else {
                        println!("{}", status.message);
                        if let Some(p) = &status.project_name {
                            println!("Project: {p}");
                        }
                        if let Some(t) = &status.timeline_name {
                            println!("Timeline: {t}");
                        }
                    }
                    if status.connected { Ok(()) } else { Err(status.message) }
                }
                other => Err(format!("status not supported for '{other}' (use --editor resolve)")),
            }
        }
        "tracks" => {
            let editor = arg(args, "--editor").ok_or("--editor film|effect|resolve is required")?;
            let (editor_name, info) = match editor.as_str() {
                "resolve" | "davinci" => {
                    let mut resolve = ResolveStudioAdapter::connect().map_err(|e| e.to_string())?;
                    ("DaVinci Resolve", resolve.inspect_sequence().map_err(|e| e.to_string())?)
                }
                "film" | "filmcraft" | "effect" | "effectcraft" => {
                    let ed = if editor.starts_with("film") { Editor::FilmCraft } else { Editor::EffectCraft };
                    let port = match opt_number::<u16>(args, "--port")? {
                        Some(0) => return Err("--port must be between 1 and 65535".into()),
                        Some(p) => p,
                        None => ed.default_port(),
                    };
                    let token = arg(args, "--token").or_else(|| std::env::var(ed.token_env()).ok());
                    let mut client = ControlClient::connect(ed, port, token.as_deref()).map_err(|e| e.to_string())?;
                    (ed.name(), client.sequence_info().map_err(|e| e.to_string())?)
                }
                other => return Err(format!("unknown editor: {other}")),
            };
            if json_mode {
                print_json(&json!({ "ok": true, "editor": editor_name, "sequence": info }));
            } else {
                println!("{editor_name} — {}x{} @ {:.2} fps (playhead {:.2}s)", info.width, info.height, info.fps, info.playhead);
                println!("Video tracks ({}):", info.tracks.len());
                for t in &info.tracks {
                    println!("  [{}] {} ({} clips)", t.id, t.name, t.clips);
                }
                println!("Audio tracks ({}):", info.audio_tracks.len());
                for a in &info.audio_tracks {
                    println!("  [{}] {} ({} clips)", a.id, a.name, a.clips.len());
                }
            }
            Ok(())
        }
        "push" => {
            let proj_path = PathBuf::from(args.get(1).ok_or("usage: editor push <proj.ccproj> --editor film|effect|resolve [options]")?);
            let editor = arg(args, "--editor").ok_or("--editor film|effect|resolve is required")?;
            let s = settings(args)?;
            let pl = placement(args)?;
            let track = parse_track_choice(args);
            let only = opt_number::<u64>(args, "--cue")?.map(|id| vec![id]);
            let force = has_flag(args, "--force");
            let opts = PushOptions { settings: s, placement: pl, track, only, force };

            let mut project = Project::load(&proj_path).map_err(|e| e.to_string())?;
            let mut logs = Vec::new();
            let count = match editor.as_str() {
                "resolve" | "davinci" => {
                    let mut resolve = ResolveStudioAdapter::connect().map_err(|e| e.to_string())?;
                    push_resolve(&mut project, &mut resolve, &opts, &mut |m| {
                        if !json_mode { println!("{m}"); }
                        logs.push(m);
                    })?
                }
                "film" | "filmcraft" | "effect" | "effectcraft" => {
                    let ed = if editor.starts_with("film") { Editor::FilmCraft } else { Editor::EffectCraft };
                    let port = match opt_number::<u16>(args, "--port")? {
                        Some(0) => return Err("--port must be between 1 and 65535".into()),
                        Some(p) => p,
                        None => ed.default_port(),
                    };
                    let token = arg(args, "--token").or_else(|| std::env::var(ed.token_env()).ok());
                    let mut client = ControlClient::connect(ed, port, token.as_deref()).map_err(|e| e.to_string())?;
                    push(&mut project, &mut client, &opts, &mut |m| {
                        if !json_mode { println!("{m}"); }
                        logs.push(m);
                    })?
                }
                other => return Err(format!("unknown editor: {other}")),
            };
            project.save(&proj_path).map_err(|e| e.to_string())?;
            if json_mode {
                print_json(&json!({ "ok": true, "editor": editor, "pushed_clips": count, "project_path": proj_path, "logs": logs }));
            } else {
                println!("{count} clips pushed to {editor}");
            }
            Ok(())
        }
        _ => Err("usage: editor status|tracks|push ...".into()),
    }
}

fn run_legacy_srt(cmd: &str, args: &[String], json_mode: bool) -> Result<(), String> {
    let (Some(file), Some(tid)) = (args.get(1), args.get(2)) else { return Err(USAGE.into()) };
    let def = templates::find(tid).ok_or_else(|| format!("unknown template: {tid}"))?;
    let mut project = Project::default();
    project.apply_to_all(def.id, &def.default_style());
    project.import_srt(&std::fs::read_to_string(file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let s = settings(args)?;
    if cmd == "png" {
        let dir = PathBuf::from(args.get(3).ok_or(USAGE)?);
        let n = export_png_sequences(&project, s, &dir, None, &mut |m| {
            if !json_mode { println!("{m}"); }
        })?;
        if json_mode {
            print_json(&json!({ "ok": true, "exported_cues": n, "out_dir": dir }));
        } else {
            println!("{n} PNG sequences exported");
        }
        return Ok(());
    }
    if cmd == "srt" {
        let dir = PathBuf::from(args.get(3).ok_or(USAGE)?);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut files = Vec::new();
        for c in &project.cues {
            let (d, st) = project.resolve(c);
            let out = dir.join(format!("cue_{:04}.mov", c.id));
            encode::render_cue_mov(d, &c.text, &st, s, c.duration() as f32, &out, |_, _| {}).map_err(|e| e.to_string())?;
            if !json_mode { println!("{}", out.display()); }
            files.push(out);
        }
        if json_mode {
            print_json(&json!({ "ok": true, "files": files }));
        }
        return Ok(());
    }
    let editor = arg(args, "--editor").ok_or("--editor film|effect|resolve is required")?;
    let pl = placement(args)?;
    let track = parse_track_choice(args);
    let opts = PushOptions { settings: s, placement: pl, track, only: None, force: true };
    let n = match editor.as_str() {
        "resolve" | "davinci" => {
            let mut resolve = ResolveStudioAdapter::connect().map_err(|e| e.to_string())?;
            push_resolve(&mut project, &mut resolve, &opts, &mut |m| {
                if !json_mode { println!("{m}"); }
            })?
        }
        "film" | "filmcraft" | "effect" | "effectcraft" => {
            let ed = if editor.starts_with("film") { Editor::FilmCraft } else { Editor::EffectCraft };
            let port = match opt_number::<u16>(args, "--port")? {
                Some(0) => return Err("--port must be between 1 and 65535".into()),
                Some(p) => p,
                None => ed.default_port(),
            };
            let token = arg(args, "--token").or_else(|| std::env::var(ed.token_env()).ok());
            let mut client = ControlClient::connect(ed, port, token.as_deref()).map_err(|e| e.to_string())?;
            push(&mut project, &mut client, &opts, &mut |m| {
                if !json_mode { println!("{m}"); }
            })?
        }
        other => return Err(format!("unknown editor: {other}")),
    };
    if json_mode {
        print_json(&json!({ "ok": true, "pushed_clips": n }));
    } else {
        println!("{n} clips pushed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn invalid_numeric_options_do_not_use_defaults() {
        for values in [
            vec!["--w", "abc"],
            vec!["--h"],
            vec!["--w", "0"],
            vec!["--fps", "NaN"],
            vec!["--fps", "0"],
        ] {
            assert!(settings(&args(&values)).is_err(), "{values:?}");
        }
        assert!(number(&args(&["--dur", "oops"]), "--dur", 3.0f32).is_err());
        assert_eq!(settings(&[]).unwrap(), RenderSettings::default());
    }

    #[test]
    fn invalid_placement_does_not_default_to_srt() {
        assert!(placement(&args(&["--placement", "typo"])).is_err());
        assert!(placement(&args(&["--placement"])).is_err());
        assert_eq!(placement(&args(&["--placement", "playhead"])).unwrap(), Placement::Playhead);
    }

    #[test]
    fn full_cli_project_and_frame_render_workflow() {
        let dir = std::env::temp_dir().join(format!("cadence-cli-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let srt = dir.join("sample.srt");
        let proj = dir.join("proj.ccproj");
        let out_srt = dir.join("out.srt");
        let frame = dir.join("frame.png");
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:02,000\nHello beautiful world\n").unwrap();

        run(&args(&[
            "project", "new", proj.to_str().unwrap(),
            "--template", "karaoke_pop",
            "--srt", srt.to_str().unwrap(),
            "--json",
        ]))
        .unwrap();

        run(&args(&[
            "project", "set-global", proj.to_str().unwrap(),
            "--patch", r##"{"size":128,"fill":"#FFAA00","curve":"Overshoot"}"##,
            "--json",
        ]))
        .unwrap();

        run(&args(&[
            "project", "set-cue", proj.to_str().unwrap(),
            "--cue", "1",
            "--patch", r##"{"template":"viral_mix"}"##,
            "--json",
        ]))
        .unwrap();

        run(&args(&[
            "project", "set-word", proj.to_str().unwrap(),
            "--cue", "1",
            "--word", "1",
            "--patch", r##"{"emphasis":true,"color":"#00FF99","scale":1.25}"##,
            "--json",
        ]))
        .unwrap();

        run(&args(&[
            "project", "regroup", proj.to_str().unwrap(),
            "--ranges", "[[0,2],[2,3]]",
            "--json",
        ]))
        .unwrap();

        run(&args(&[
            "project", "export-srt", proj.to_str().unwrap(),
            out_srt.to_str().unwrap(),
            "--json",
        ]))
        .unwrap();
        assert!(std::fs::read_to_string(&out_srt).unwrap().contains("Hello beautiful"));

        run(&args(&[
            "render", "frame", proj.to_str().unwrap(),
            "--t", "0.4",
            "--out", frame.to_str().unwrap(),
            "--w", "320",
            "--h", "180",
            "--json",
        ]))
        .unwrap();
        assert_eq!(&std::fs::read(&frame).unwrap()[..8], b"\x89PNG\r\n\x1a\n");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
