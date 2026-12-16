//! Model Context Protocol (MCP) JSON-RPC 2.0 server over stdio.
//!
//! Exposes Cadence's full headless studio workflow to AI agents (Antigravity, Claude, Cursor, n8n, etc.):
//! template/curve/font discovery, word-level transcription, 3-level `.ccproj` authoring (global, cue, word),
//! word-preserving regrouping, single-frame PNG preview inspection, ProRes/PNG/FCPXML/overlay rendering,
//! and live editor timeline integration (FilmCraft, EffectCraft, DaVinci Resolve Studio).

use crate::transcribe::{
    history_dir, run_transcription, save_history, timed_cues_from_transcript, CueGrouping, WhisperModel,
};
use crate::{export_fcpxml_package, export_png_sequences, push, push_resolve, Placement, PushOptions, TrackChoice};
use captions_client::{ControlClient, Editor, EditorAdapter, ResolveStudioAdapter};
use captions_core::encode::{self, OverlayBackground};
use captions_core::font;
use captions_core::patch::{apply_cue_patch, apply_global_patch, apply_word_patch, regroup_cues};
use captions_core::project::Project;
use captions_core::render::RenderSettings;
use captions_core::style::{MotionCurve, ParamKind};
use captions_core::templates;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Run the MCP server loop over standard input / standard output.
pub fn run_stdio() -> Result<(), String> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    run_io(stdin.lock(), stdout.lock())
}

/// Run the MCP server loop over arbitrary reader/writer streams (also used by automated tests).
pub fn run_io<R: BufRead, W: Write>(mut reader: R, mut writer: W) -> Result<(), String> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                write_json(&mut writer, &resp)?;
                continue;
            }
        };
        if let Some(resp) = handle_message(&req) {
            write_json(&mut writer, &resp)?;
        }
    }
    Ok(())
}

fn write_json<W: Write>(writer: &mut W, value: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    writer.write_all(&bytes).map_err(|e| e.to_string())?;
    writer.write_all(b"\n").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())
}

/// Handle a single JSON-RPC 2.0 request/notification. Returns `None` for notifications.
pub fn handle_message(req: &Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // Notifications (no `id`) receive no response.
    if id.is_none() || method == "notifications/initialized" || method == "notifications/cancelled" {
        return None;
    }
    let id = id.unwrap();

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "cadence-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "tools": tool_definitions()
            }
        })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let res = match dispatch_tool(name, &args) {
                Ok(data) => {
                    let text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| data.to_string());
                    json!({
                        "content": [{ "type": "text", "text": text }],
                        "structuredContent": data,
                        "isError": false
                    })
                }
                Err(msg) => json!({
                    "content": [{ "type": "text", "text": msg }],
                    "isError": true
                }),
            };
            Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": res
            }))
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

/// Build the structured template catalog JSON shared by CLI and MCP.
pub fn templates_catalog_json() -> Value {
    let list: Vec<Value> = templates::all()
        .iter()
        .map(|t| {
            let params: Vec<Value> = (t.params)()
                .into_iter()
                .map(|p| {
                    let kind = match p.kind {
                        ParamKind::Float { min, max } => json!({ "type": "float", "min": min, "max": max }),
                        ParamKind::Bool => json!({ "type": "bool" }),
                        ParamKind::Color => json!({ "type": "color" }),
                        ParamKind::Choice(opts) => json!({ "type": "choice", "options": opts }),
                    };
                    json!({
                        "key": p.key,
                        "label": p.label,
                        "kind": kind,
                        "default": p.default
                    })
                })
                .collect();
            json!({
                "id": t.id,
                "name": t.name,
                "description": t.description,
                "sample_text": t.sample_text,
                "params": params,
                "default_style": t.default_style()
            })
        })
        .collect();
    json!({ "count": list.len(), "templates": list })
}

/// Build the 18 motion curve presets JSON shared by CLI and MCP.
pub fn curves_catalog_json() -> Value {
    let list: Vec<Value> = MotionCurve::PRESETS
        .iter()
        .map(|(name, curve)| {
            json!({
                "name": name,
                "p1": curve.p1,
                "p2": curve.p2
            })
        })
        .collect();
    json!({ "count": list.len(), "curves": list })
}

/// Build the available fonts JSON shared by CLI and MCP.
pub fn fonts_catalog_json(bundled_only: bool) -> Value {
    let lib = font::library();
    let bundled = lib.bundled_families();
    if bundled_only {
        json!({
            "bundled_only": true,
            "count": bundled.len(),
            "bundled": bundled,
            "fonts": bundled
        })
    } else {
        let all = lib.families();
        json!({
            "bundled_only": false,
            "count": all.len(),
            "bundled": bundled,
            "fonts": all
        })
    }
}

pub fn tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "cadence_list_templates",
            "description": "List all 41 Cadence animated caption templates with ids, names, descriptions, parameters, and default styles.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }),
        json!({
            "name": "cadence_list_curves",
            "description": "List all 18 cubic-bezier motion curve presets with p1/p2 control points.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        }),
        json!({
            "name": "cadence_list_fonts",
            "description": "List bundled OFL fonts and installed system font families.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "bundled_only": { "type": "boolean", "description": "If true, return only the bundled OFL font families." }
                }
            }
        }),
        json!({
            "name": "cadence_transcribe_audio",
            "description": "Transcribe a local audio/video file with word-level timestamps using local faster-whisper and create or update a .ccproj project.",
            "inputSchema": {
                "type": "object",
                "required": ["audio_path", "project_path"],
                "properties": {
                    "audio_path": { "type": "string", "description": "Path to the audio or video file to transcribe." },
                    "project_path": { "type": "string", "description": "Output .ccproj file path." },
                    "model": { "type": "string", "enum": ["light", "balanced", "accurate"], "default": "balanced" },
                    "language": { "type": "string", "default": "auto", "description": "Language code (e.g. 'pt', 'en') or 'auto'." },
                    "grouping": { "type": "string", "enum": ["word", "phrases", "segments"], "default": "phrases" },
                    "template": { "type": "string", "description": "Optional initial template ID." }
                }
            }
        }),
        json!({
            "name": "cadence_project_create",
            "description": "Create a new .ccproj project from an SRT file, inline SRT text, or an array of cues.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path"],
                "properties": {
                    "project_path": { "type": "string" },
                    "template": { "type": "string", "description": "Optional template ID." },
                    "srt_path": { "type": "string", "description": "Optional path to an .srt file." },
                    "srt_text": { "type": "string", "description": "Optional inline SRT content." },
                    "cues": {
                        "type": "array",
                        "description": "Optional array of {start, end, text} objects.",
                        "items": {
                            "type": "object",
                            "required": ["start", "end", "text"],
                            "properties": {
                                "start": { "type": "number" },
                                "end": { "type": "number" },
                                "text": { "type": "string" }
                            }
                        }
                    }
                }
            }
        }),
        json!({
            "name": "cadence_project_inspect",
            "description": "Read a .ccproj project in full: global template/style, all cues, word-level timings, and active overrides.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path"],
                "properties": {
                    "project_path": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "cadence_project_update_global",
            "description": "Update global template and/or Style fields in a .ccproj project.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path", "patch"],
                "properties": {
                    "project_path": { "type": "string" },
                    "patch": { "type": "object", "description": "Partial global patch (template, font_family, size, fill/color, stroke, shadow, pos, curve, anim_granularity, text_case, params, etc.)." }
                }
            }
        }),
        json!({
            "name": "cadence_project_update_cue",
            "description": "Update one or multiple cues in a .ccproj project (supports single cue_id+patch or batch updates array).",
            "inputSchema": {
                "type": "object",
                "required": ["project_path"],
                "properties": {
                    "project_path": { "type": "string" },
                    "cue_id": { "type": "integer", "description": "Single cue ID to patch." },
                    "patch": { "type": "object", "description": "Patch for the single cue." },
                    "updates": {
                        "type": "array",
                        "description": "Batch cue updates: [{cue_id, patch}].",
                        "items": {
                            "type": "object",
                            "required": ["cue_id", "patch"],
                            "properties": {
                                "cue_id": { "type": "integer" },
                                "patch": { "type": "object" }
                            }
                        }
                    }
                }
            }
        }),
        json!({
            "name": "cadence_project_update_words",
            "description": "Apply batch per-word overrides in a .ccproj project: [{cue_id, word_index, patch}].",
            "inputSchema": {
                "type": "object",
                "required": ["project_path", "updates"],
                "properties": {
                    "project_path": { "type": "string" },
                    "updates": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["cue_id", "word_index", "patch"],
                            "properties": {
                                "cue_id": { "type": "integer" },
                                "word_index": { "type": "integer" },
                                "patch": { "type": "object" }
                            }
                        }
                    }
                }
            }
        }),
        json!({
            "name": "cadence_project_regroup_cues",
            "description": "Regroup cues from existing word-level timecodes without losing sync or word overrides.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path", "ranges"],
                "properties": {
                    "project_path": { "type": "string" },
                    "ranges": {
                        "type": "array",
                        "description": "Array of [start_idx, end_idx] pairs, {start, end} objects, or integer word counts."
                    }
                }
            }
        }),
        json!({
            "name": "cadence_render_preview_frame",
            "description": "Render a single PNG frame at time t (timeline seconds, or relative seconds if cue_id is provided) for visual inspection.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path", "t", "out_path"],
                "properties": {
                    "project_path": { "type": "string" },
                    "t": { "type": "number", "description": "Timestamp in seconds." },
                    "cue_id": { "type": "integer", "description": "Optional cue ID (interprets t relative to cue start)." },
                    "out_path": { "type": "string", "description": "Output PNG file path." },
                    "width": { "type": "integer", "default": 1920 },
                    "height": { "type": "integer", "default": 1080 }
                }
            }
        }),
        json!({
            "name": "cadence_render_export",
            "description": "Export rendered captions as ProRes 4444 alpha .mov clips, PNG sequences, universal FCPXML 1.10 package, or a continuous overlay video.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path", "format", "out_path"],
                "properties": {
                    "project_path": { "type": "string" },
                    "format": { "type": "string", "enum": ["mov", "png", "fcpxml", "overlay"] },
                    "out_path": { "type": "string", "description": "Output directory (mov/png/fcpxml) or video file path (overlay)." },
                    "cue_id": { "type": "integer", "description": "Optional single cue ID to export." },
                    "bg": { "type": "string", "enum": ["alpha", "green", "black"], "default": "alpha" },
                    "width": { "type": "integer", "default": 1920 },
                    "height": { "type": "integer", "default": 1080 },
                    "fps": { "type": "number", "default": 30.0 }
                }
            }
        }),
        json!({
            "name": "cadence_editor_list_tracks",
            "description": "List video tracks and audio tracks in the active timeline of FilmCraft, EffectCraft, or DaVinci Resolve Studio.",
            "inputSchema": {
                "type": "object",
                "required": ["editor"],
                "properties": {
                    "editor": { "type": "string", "enum": ["film", "filmcraft", "effect", "effectcraft", "resolve"] },
                    "port": { "type": "integer" },
                    "token": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "cadence_editor_push",
            "description": "Render and push/replace captions directly onto the active timeline of FilmCraft, EffectCraft, or DaVinci Resolve Studio.",
            "inputSchema": {
                "type": "object",
                "required": ["project_path", "editor"],
                "properties": {
                    "project_path": { "type": "string" },
                    "editor": { "type": "string", "enum": ["film", "filmcraft", "effect", "effectcraft", "resolve"] },
                    "port": { "type": "integer" },
                    "token": { "type": "string" },
                    "cue_id": { "type": "integer" },
                    "placement": { "type": "string", "enum": ["srt", "playhead", "start"], "default": "srt" },
                    "track": { "type": "string", "default": "auto", "description": "'auto', 'new', or track id/index." },
                    "width": { "type": "integer", "default": 1920 },
                    "height": { "type": "integer", "default": 1080 },
                    "fps": { "type": "number", "default": 30.0 },
                    "force": { "type": "boolean", "default": false }
                }
            }
        }),
    ]
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing required parameter: {key}"))
}

fn render_settings_from_args(args: &Value) -> RenderSettings {
    let d = RenderSettings::default();
    RenderSettings {
        width: args.get("width").and_then(Value::as_u64).unwrap_or(d.width as u64) as u32,
        height: args.get("height").and_then(Value::as_u64).unwrap_or(d.height as u64) as u32,
        fps: args.get("fps").and_then(Value::as_f64).unwrap_or(d.fps as f64) as f32,
    }
}

pub fn dispatch_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "cadence_list_templates" => Ok(templates_catalog_json()),
        "cadence_list_curves" => Ok(curves_catalog_json()),
        "cadence_list_fonts" => {
            let bundled_only = args.get("bundled_only").and_then(Value::as_bool).unwrap_or(false);
            Ok(fonts_catalog_json(bundled_only))
        }
        "cadence_transcribe_audio" => {
            let audio_path = PathBuf::from(req_str(args, "audio_path")?);
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let model = match args.get("model").and_then(Value::as_str).unwrap_or("balanced") {
                "light" => WhisperModel::Light,
                "balanced" => WhisperModel::Balanced,
                "accurate" => WhisperModel::Accurate,
                other => return Err(format!("invalid model: {other}")),
            };
            let lang = args.get("language").and_then(Value::as_str).unwrap_or("auto");
            let grouping = match args.get("grouping").and_then(Value::as_str).unwrap_or("phrases") {
                "word" => CueGrouping::WordByWord,
                "phrases" => CueGrouping::ShortPhrases,
                "segments" => CueGrouping::Segments,
                other => return Err(format!("invalid grouping: {other}")),
            };
            let record = run_transcription(&audio_path, model, lang, |_, _| {})?;
            let _ = save_history(&history_dir(), &record);
            let mut project = if project_path.exists() {
                Project::load(&project_path).map_err(|e| e.to_string())?
            } else {
                Project::default()
            };
            if let Some(tid) = args.get("template").and_then(Value::as_str) {
                let def = templates::find(tid).ok_or_else(|| format!("unknown template: {tid}"))?;
                project.template = def.id.to_string();
                project.style = def.default_style();
            }
            project.cues.clear();
            let timed = timed_cues_from_transcript(&record, grouping);
            for c in timed {
                project.add_cue_with_words(c.start, c.end, &c.text, c.words);
            }
            if let Some(parent) = project_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "project_path": project_path,
                "cue_count": project.cues.len(),
                "transcript": record
            }))
        }
        "cadence_project_create" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let mut project = Project::default();
            if let Some(tid) = args.get("template").and_then(Value::as_str) {
                let def = templates::find(tid).ok_or_else(|| format!("unknown template: {tid}"))?;
                project.apply_to_all(def.id, &def.default_style());
            }
            if let Some(srt_path) = args.get("srt_path").and_then(Value::as_str) {
                let content = std::fs::read_to_string(srt_path).map_err(|e| e.to_string())?;
                project.import_srt(&content).map_err(|e| e.to_string())?;
            }
            if let Some(srt_text) = args.get("srt_text").and_then(Value::as_str) {
                project.import_srt(srt_text).map_err(|e| e.to_string())?;
            }
            if let Some(cues) = args.get("cues").and_then(Value::as_array) {
                for c in cues {
                    let start = c.get("start").and_then(Value::as_f64).ok_or("cue.start is required")?;
                    let end = c.get("end").and_then(Value::as_f64).ok_or("cue.end is required")?;
                    let text = c.get("text").and_then(Value::as_str).ok_or("cue.text is required")?;
                    project.add_cue(start, end, text);
                }
            }
            if let Some(parent) = project_path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
            }
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "project_path": project_path,
                "template": project.template,
                "cue_count": project.cues.len()
            }))
        }
        "cadence_project_inspect" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let project = Project::load(&project_path).map_err(|e| e.to_string())?;
            serde_json::to_value(&project).map_err(|e| e.to_string())
        }
        "cadence_project_update_global" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let patch = args.get("patch").ok_or("required parameter 'patch' is missing")?;
            let mut project = Project::load(&project_path).map_err(|e| e.to_string())?;
            apply_global_patch(&mut project, patch).map_err(|e| e.to_string())?;
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "project_path": project_path,
                "template": project.template,
                "style": project.style
            }))
        }
        "cadence_project_update_cue" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let mut project = Project::load(&project_path).map_err(|e| e.to_string())?;
            let mut updated_ids = Vec::new();
            if let Some(updates) = args.get("updates").and_then(Value::as_array) {
                for item in updates {
                    let cue_id = item.get("cue_id").and_then(Value::as_u64).ok_or("updates[].cue_id is required")?;
                    let patch = item.get("patch").ok_or("updates[].patch is required")?;
                    apply_cue_patch(&mut project, cue_id, patch).map_err(|e| e.to_string())?;
                    updated_ids.push(cue_id);
                }
            } else {
                let cue_id = args.get("cue_id").and_then(Value::as_u64).ok_or("cue_id or updates is required")?;
                let patch = args.get("patch").ok_or("patch is required")?;
                apply_cue_patch(&mut project, cue_id, patch).map_err(|e| e.to_string())?;
                updated_ids.push(cue_id);
            }
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "project_path": project_path,
                "updated_cue_ids": updated_ids
            }))
        }
        "cadence_project_update_words" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let updates = args
                .get("updates")
                .and_then(Value::as_array)
                .ok_or("required parameter 'updates' (array) is missing")?;
            let mut project = Project::load(&project_path).map_err(|e| e.to_string())?;
            for item in updates {
                let cue_id = item.get("cue_id").and_then(Value::as_u64).ok_or("updates[].cue_id is required")?;
                let word_index = item.get("word_index").and_then(Value::as_u64).ok_or("updates[].word_index is required")? as usize;
                let patch = item.get("patch").ok_or("updates[].patch is required")?;
                apply_word_patch(&mut project, cue_id, word_index, patch).map_err(|e| e.to_string())?;
            }
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "project_path": project_path,
                "updated_count": updates.len()
            }))
        }
        "cadence_project_regroup_cues" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let ranges = args.get("ranges").ok_or("required parameter 'ranges' is missing")?;
            let mut project = Project::load(&project_path).map_err(|e| e.to_string())?;
            let count = regroup_cues(&mut project, ranges).map_err(|e| e.to_string())?;
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "project_path": project_path,
                "cue_count": count,
                "cues": project.cues
            }))
        }
        "cadence_render_preview_frame" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let t = args.get("t").and_then(Value::as_f64).ok_or("required parameter 't' is missing")?;
            let cue_id = args.get("cue_id").and_then(Value::as_u64);
            let out_path = PathBuf::from(req_str(args, "out_path")?);
            let settings = render_settings_from_args(args);
            let project = Project::load(&project_path).map_err(|e| e.to_string())?;
            encode::render_project_frame(&project, settings, t, cue_id, &out_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "out_path": out_path,
                "width": settings.width,
                "height": settings.height,
                "t": t,
                "cue_id": cue_id
            }))
        }
        "cadence_render_export" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let format = req_str(args, "format")?;
            let out_path = PathBuf::from(req_str(args, "out_path")?);
            let cue_id = args.get("cue_id").and_then(Value::as_u64);
            let settings = render_settings_from_args(args);
            let project = Project::load(&project_path).map_err(|e| e.to_string())?;

            match format {
                "png" => {
                    let count = export_png_sequences(&project, settings, &out_path, cue_id, &mut |_| {})?;
                    Ok(json!({ "format": "png", "out_dir": out_path, "exported_cues": count }))
                }
                "mov" => {
                    std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                    let mut files = Vec::new();
                    for cue in project.cues.iter().filter(|c| cue_id.map_or(true, |id| id == c.id)) {
                        let (def, style) = project.resolve(cue);
                        let file = out_path.join(format!("cue_{:04}.mov", cue.id));
                        encode::render_cue_mov_with_words(
                            def,
                            &cue.text,
                            &cue.words,
                            &style,
                            settings,
                            cue.duration() as f32,
                            &file,
                            |_, _| {},
                        )
                        .map_err(|e| e.to_string())?;
                        files.push(file);
                    }
                    Ok(json!({ "format": "mov", "out_dir": out_path, "files": files }))
                }
                "fcpxml" => {
                    let only = cue_id.map(|id| vec![id]);
                    let res = export_fcpxml_package(&project, settings, &out_path, only, &mut |_| {})?;
                    serde_json::to_value(res).map_err(|e| e.to_string())
                }
                "overlay" => {
                    let bg_str = args.get("bg").and_then(Value::as_str).unwrap_or("alpha");
                    let bg = OverlayBackground::parse(bg_str).map_err(|e| e.to_string())?;
                    encode::render_project_overlay(&project, settings, bg, &out_path, |_, _| {})
                        .map_err(|e| e.to_string())?;
                    Ok(json!({ "format": "overlay", "out_path": out_path, "bg": bg_str }))
                }
                other => Err(format!("invalid format: {other} (use mov, png, fcpxml, or overlay)")),
            }
        }
        "cadence_editor_list_tracks" => {
            let editor_str = req_str(args, "editor")?;
            match editor_str {
                "resolve" | "davinci" => {
                    let mut resolve = ResolveStudioAdapter::connect().map_err(|e| e.to_string())?;
                    let info = resolve.inspect_sequence().map_err(|e| e.to_string())?;
                    Ok(json!({ "editor": "DaVinci Resolve", "sequence": info }))
                }
                "film" | "filmcraft" | "effect" | "effectcraft" => {
                    let ed = if editor_str.starts_with("film") { Editor::FilmCraft } else { Editor::EffectCraft };
                    let port = args.get("port").and_then(Value::as_u64).map(|p| p as u16).unwrap_or_else(|| ed.default_port());
                    let token = args.get("token").and_then(Value::as_str).map(String::from).or_else(|| std::env::var(ed.token_env()).ok());
                    let mut client = ControlClient::connect(ed, port, token.as_deref()).map_err(|e| e.to_string())?;
                    let info = client.sequence_info().map_err(|e| e.to_string())?;
                    Ok(json!({ "editor": ed.name(), "sequence": info }))
                }
                other => Err(format!("unknown editor: {other}")),
            }
        }
        "cadence_editor_push" => {
            let project_path = PathBuf::from(req_str(args, "project_path")?);
            let editor_str = req_str(args, "editor")?;
            let settings = render_settings_from_args(args);
            let placement = match args.get("placement").and_then(Value::as_str).unwrap_or("srt") {
                "srt" => Placement::SrtTimes,
                "playhead" => Placement::Playhead,
                "start" => Placement::Start,
                other => return Err(format!("invalid placement: {other}")),
            };
            let track = match args.get("track").and_then(Value::as_str).unwrap_or("auto") {
                "auto" => TrackChoice::Auto,
                "new" => TrackChoice::New,
                other => TrackChoice::Existing(other.parse::<u64>().map(Value::from).unwrap_or_else(|_| Value::from(other))),
            };
            let only = args.get("cue_id").and_then(Value::as_u64).map(|id| vec![id]);
            let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
            let opts = PushOptions { settings, placement, track, only, force };

            let mut project = Project::load(&project_path).map_err(|e| e.to_string())?;
            let mut logs = Vec::new();
            let count = match editor_str {
                "resolve" | "davinci" => {
                    let mut resolve = ResolveStudioAdapter::connect().map_err(|e| e.to_string())?;
                    push_resolve(&mut project, &mut resolve, &opts, &mut |m| logs.push(m))?
                }
                "film" | "filmcraft" | "effect" | "effectcraft" => {
                    let ed = if editor_str.starts_with("film") { Editor::FilmCraft } else { Editor::EffectCraft };
                    let port = args.get("port").and_then(Value::as_u64).map(|p| p as u16).unwrap_or_else(|| ed.default_port());
                    let token = args.get("token").and_then(Value::as_str).map(String::from).or_else(|| std::env::var(ed.token_env()).ok());
                    let mut client = ControlClient::connect(ed, port, token.as_deref()).map_err(|e| e.to_string())?;
                    push(&mut project, &mut client, &opts, &mut |m| logs.push(m))?
                }
                other => return Err(format!("editor desconhecido: {other}")),
            };
            project.save(&project_path).map_err(|e| e.to_string())?;
            Ok(json!({
                "editor": editor_str,
                "pushed_clips": count,
                "project_path": Path::new(&project_path),
                "logs": logs
            }))
        }
        _ => Err(format!("tool desconhecida: {name}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_session_lifecycle_and_project_workflow() {
        let dir = std::env::temp_dir().join(format!("cadence-mcp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let proj = dir.join("demo.ccproj");
        let frame_png = dir.join("frame.png");
        let png_dir = dir.join("png_out");

        let requests = vec![
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cadence_list_templates","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"cadence_list_curves","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"cadence_list_fonts","arguments":{"bundled_only":true}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"cadence_project_create","arguments":{
                "project_path": proj,
                "template": "karaoke_pop",
                "cues": [{"start": 0.0, "end": 2.0, "text": "Hello brave world"}]
            }}}),
            json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"cadence_project_update_global","arguments":{
                "project_path": proj,
                "patch": {"size": 120.0, "fill": "#FFEE00", "curve": "Overshoot"}
            }}}),
            json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"cadence_project_update_cue","arguments":{
                "project_path": proj,
                "updates": [{"cue_id": 1, "patch": {"template": "viral_mix"}}]
            }}}),
            json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"cadence_project_update_words","arguments":{
                "project_path": proj,
                "updates": [{"cue_id": 1, "word_index": 1, "patch": {"emphasis": true, "color": "#00FFAA", "scale": 1.3}}]
            }}}),
            json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"cadence_project_regroup_cues","arguments":{
                "project_path": proj,
                "ranges": [[0, 2], [2, 3]]
            }}}),
            json!({"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"cadence_project_inspect","arguments":{
                "project_path": proj
            }}}),
            json!({"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"cadence_render_preview_frame","arguments":{
                "project_path": proj,
                "t": 0.5,
                "out_path": frame_png,
                "width": 320,
                "height": 180
            }}}),
            json!({"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"cadence_render_export","arguments":{
                "project_path": proj,
                "format": "png",
                "out_path": png_dir,
                "width": 160,
                "height": 90,
                "fps": 4.0
            }}}),
        ];

        let input = requests.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("\n") + "\n";
        let mut out = Vec::new();
        run_io(input.as_bytes(), &mut out).unwrap();

        let lines: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        // 13 requests with IDs (1 notification produces no reply)
        assert_eq!(lines.len(), 13);
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "cadence-mcp");
        assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 14);
        assert_eq!(lines[2]["result"]["structuredContent"]["count"], 41);
        assert_eq!(lines[3]["result"]["structuredContent"]["count"], 18);
        assert!(lines[4]["result"]["structuredContent"]["count"].as_u64().unwrap() >= 6);

        // After regrouping into 2 cues, inspect returns 2 cues with preserved emphasis on word 1
        let inspected = &lines[10]["result"]["structuredContent"];
        assert_eq!(inspected["cues"].as_array().unwrap().len(), 2);
        assert_eq!(inspected["cues"][0]["text"], "Hello brave");
        assert_eq!(inspected["cues"][0]["words"][1]["emphasis"], true);

        // Preview frame PNG was written
        assert!(frame_png.exists());
        assert_eq!(&std::fs::read(&frame_png).unwrap()[..8], b"\x89PNG\r\n\x1a\n");

        // PNG sequences were exported
        assert_eq!(lines[12]["result"]["structuredContent"]["exported_cues"], 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
