//! Structured partial JSON patching and word-preserving cue regrouping for `Project`, `Style`, `Cue`, and `CueWord`.

use crate::project::{CueWord, Project, WordAnim};
use crate::style::{
    Align, AnimGranularity, Color, Fill, MotionCurve, ParamValue, ShadowStyle, StrokeOrigin, StrokeStyle, Style,
    TextCase,
};
use crate::{templates, CoreError};
use serde_json::{Map, Value};

fn invalid(msg: impl Into<String>) -> CoreError {
    CoreError::InvalidRender(msg.into())
}

/// Parse a color from `[r, g, b, a]`, `[r, g, b]`, or hex string `"#RRGGBB"` / `"#RRGGBBAA"`.
pub fn parse_color(v: &Value) -> Result<Color, CoreError> {
    if let Some(s) = v.as_str() {
        let hex = s.trim().trim_start_matches('#');
        let bytes = match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                [r, g, b, 255]
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                let a = u8::from_str_radix(&hex[6..8], 16).map_err(|_| invalid(format!("invalid hex color: {s}")))?;
                [r, g, b, a]
            }
            _ => return Err(invalid(format!("invalid hex color: {s}"))),
        };
        return Ok(bytes);
    }
    if let Some(arr) = v.as_array() {
        if arr.len() == 3 || arr.len() == 4 {
            let mut out = [255u8; 4];
            for (i, item) in arr.iter().enumerate() {
                let n = item
                    .as_u64()
                    .ok_or_else(|| invalid(format!("color channel must be 0..=255, got {item}")))?;
                if n > 255 {
                    return Err(invalid(format!("color channel out of range: {n}")));
                }
                out[i] = n as u8;
            }
            return Ok(out);
        }
    }
    Err(invalid(format!("expected color [r,g,b,a] or #RRGGBB, got {v}")))
}

fn parse_fill(v: &Value) -> Result<Fill, CoreError> {
    if v.is_string() || v.is_array() {
        return Ok(Fill::Solid(parse_color(v)?));
    }
    if let Some(obj) = v.as_object() {
        if let Some(c) = obj.get("Solid").or_else(|| obj.get("solid")) {
            return Ok(Fill::Solid(parse_color(c)?));
        }
        if let Some(g) = obj.get("Gradient").or_else(|| obj.get("gradient")) {
            let g_obj = g.as_object().ok_or_else(|| invalid("gradient must be an object"))?;
            let stops_val = g_obj
                .get("stops")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("gradient.stops must be an array of colors"))?;
            if stops_val.is_empty() {
                return Err(invalid("gradient.stops must not be empty"));
            }
            let mut stops = Vec::with_capacity(stops_val.len());
            for s in stops_val {
                stops.push(parse_color(s)?);
            }
            let angle_deg = g_obj.get("angle_deg").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            return Ok(Fill::Gradient { stops, angle_deg });
        }
        if obj.get("type").and_then(Value::as_str).map(|s| s.eq_ignore_ascii_case("gradient")).unwrap_or(false)
            || obj.contains_key("stops")
        {
            let stops_val = obj
                .get("stops")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("gradient stops must be an array"))?;
            if stops_val.is_empty() {
                return Err(invalid("gradient stops must not be empty"));
            }
            let mut stops = Vec::with_capacity(stops_val.len());
            for s in stops_val {
                stops.push(parse_color(s)?);
            }
            let angle_deg = obj.get("angle_deg").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            return Ok(Fill::Gradient { stops, angle_deg });
        }
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_align(v: &Value) -> Result<Align, CoreError> {
    if let Some(s) = v.as_str() {
        return match s.trim().to_ascii_lowercase().as_str() {
            "left" => Ok(Align::Left),
            "center" | "centre" => Ok(Align::Center),
            "right" => Ok(Align::Right),
            _ => Err(invalid(format!("invalid align: {s}"))),
        };
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_text_case(v: &Value) -> Result<TextCase, CoreError> {
    if let Some(s) = v.as_str() {
        return match s.trim().to_ascii_lowercase().as_str() {
            "original" | "normal" => Ok(TextCase::Original),
            "capitalize" | "title" => Ok(TextCase::Capitalize),
            "uppercase" | "upper" => Ok(TextCase::Uppercase),
            "lowercase" | "lower" => Ok(TextCase::Lowercase),
            _ => Err(invalid(format!("invalid text_case: {s}"))),
        };
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_stroke_origin(v: &Value) -> Result<StrokeOrigin, CoreError> {
    if let Some(s) = v.as_str() {
        return match s.trim().to_ascii_lowercase().as_str() {
            "inner" | "interno" => Ok(StrokeOrigin::Inner),
            "center" | "centre" | "centro" => Ok(StrokeOrigin::Center),
            "outer" | "externo" => Ok(StrokeOrigin::Outer),
            _ => Err(invalid(format!("invalid stroke origin: {s}"))),
        };
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_anim_granularity(v: &Value) -> Result<AnimGranularity, CoreError> {
    if let Some(s) = v.as_str() {
        return match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "bycue" | "by_cue" | "cue" => Ok(AnimGranularity::ByCue),
            "byword" | "by_word" | "word" => Ok(AnimGranularity::ByWord),
            _ => Err(invalid(format!("invalid anim_granularity: {s}"))),
        };
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_word_anim(v: &Value) -> Result<WordAnim, CoreError> {
    if let Some(s) = v.as_str() {
        return match s.trim().to_ascii_lowercase().replace(['-', ' '], "_").as_str() {
            "blurin" | "blur_in" => Ok(WordAnim::BlurIn),
            "slideup" | "slide_up" => Ok(WordAnim::SlideUp),
            "zoompunch" | "zoom_punch" => Ok(WordAnim::ZoomPunch),
            "fade" => Ok(WordAnim::Fade),
            _ => Err(invalid(format!("invalid word anim: {s}"))),
        };
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_curve(v: &Value) -> Result<MotionCurve, CoreError> {
    if let Some(name) = v.as_str() {
        let needle = name.trim().to_lowercase();
        for (preset_name, curve) in MotionCurve::PRESETS {
            if preset_name.to_lowercase() == needle {
                return Ok(*curve);
            }
        }
        return Err(invalid(format!("unknown curve preset: {name}")));
    }
    serde_json::from_value(v.clone()).map_err(CoreError::Json)
}

fn parse_stroke(v: &Value, current: Option<StrokeStyle>) -> Result<Option<StrokeStyle>, CoreError> {
    if v.is_null() {
        return Ok(None);
    }
    let obj = v.as_object().ok_or_else(|| invalid("stroke must be an object or null"))?;
    let mut s = current.unwrap_or(StrokeStyle { color: [0, 0, 0, 255], width: 4.0, origin: StrokeOrigin::Outer });
    if let Some(c) = obj.get("color") {
        s.color = parse_color(c)?;
    }
    if let Some(w) = obj.get("width") {
        s.width = w.as_f64().ok_or_else(|| invalid("stroke.width must be a number"))? as f32;
    }
    if let Some(o) = obj.get("origin") {
        s.origin = parse_stroke_origin(o)?;
    }
    Ok(Some(s))
}

fn parse_shadow(v: &Value, current: Option<ShadowStyle>) -> Result<Option<ShadowStyle>, CoreError> {
    if v.is_null() {
        return Ok(None);
    }
    let obj = v.as_object().ok_or_else(|| invalid("shadow must be an object or null"))?;
    let mut s = current.unwrap_or(ShadowStyle {
        color: [0, 0, 0, 140],
        dx: 0.0,
        dy: 6.0,
        blur: 0.0,
        opacity: 1.0,
    });
    if let Some(c) = obj.get("color") {
        s.color = parse_color(c)?;
    }
    if let Some(dx) = obj.get("dx") {
        s.dx = dx.as_f64().ok_or_else(|| invalid("shadow.dx must be a number"))? as f32;
    }
    if let Some(dy) = obj.get("dy") {
        s.dy = dy.as_f64().ok_or_else(|| invalid("shadow.dy must be a number"))? as f32;
    }
    if let Some(blur) = obj.get("blur") {
        s.blur = blur.as_f64().ok_or_else(|| invalid("shadow.blur must be a number"))? as f32;
    }
    if let Some(opacity) = obj.get("opacity") {
        s.opacity = opacity.as_f64().ok_or_else(|| invalid("shadow.opacity must be a number"))? as f32;
    }
    Ok(Some(s))
}

fn f32_field(v: &Value, name: &str) -> Result<f32, CoreError> {
    let n = v.as_f64().ok_or_else(|| invalid(format!("{name} must be a number")))? as f32;
    if !n.is_finite() {
        return Err(invalid(format!("{name} must be finite")));
    }
    Ok(n)
}

/// Apply a partial JSON object patch onto a `Style`.
pub fn apply_style_patch(style: &mut Style, patch: &Value) -> Result<(), CoreError> {
    let obj = patch.as_object().ok_or_else(|| invalid("style patch must be a JSON object"))?;
    apply_style_map(style, obj)
}

fn apply_style_map(style: &mut Style, obj: &Map<String, Value>) -> Result<(), CoreError> {
    if let Some(v) = obj.get("font_family") {
        style.font_family = v.as_str().ok_or_else(|| invalid("font_family must be a string"))?.to_string();
    }
    if let Some(v) = obj.get("bold") {
        style.bold = v.as_bool().ok_or_else(|| invalid("bold must be a boolean"))?;
    }
    if let Some(v) = obj.get("italic") {
        style.italic = v.as_bool().ok_or_else(|| invalid("italic must be a boolean"))?;
    }
    if let Some(v) = obj.get("font_weight") {
        let w = v.as_u64().ok_or_else(|| invalid("font_weight must be an integer 100..=900"))?;
        style.font_weight = w.clamp(100, 900) as u16;
    }
    if let Some(v) = obj.get("text_case") {
        style.text_case = parse_text_case(v)?;
    }
    if let Some(v) = obj.get("size") {
        style.size = f32_field(v, "size")?.max(1.0);
    }
    if let Some(v) = obj.get("fill") {
        style.fill = parse_fill(v)?;
    } else if let Some(v) = obj.get("color") {
        style.fill = Fill::Solid(parse_color(v)?);
    }
    if let Some(v) = obj.get("opacity") {
        style.opacity = f32_field(v, "opacity")?.clamp(0.0, 1.0);
    }
    if let Some(v) = obj.get("stroke") {
        style.stroke = parse_stroke(v, style.stroke)?;
    }
    if let Some(v) = obj.get("shadow") {
        style.shadow = parse_shadow(v, style.shadow)?;
    }
    if let Some(v) = obj.get("align") {
        style.align = parse_align(v)?;
    }
    if let Some(v) = obj.get("pos") {
        let arr = v.as_array().ok_or_else(|| invalid("pos must be [x, y]"))?;
        if arr.len() != 2 {
            return Err(invalid("pos must have exactly 2 numbers"));
        }
        style.pos = [f32_field(&arr[0], "pos[0]")?, f32_field(&arr[1], "pos[1]")?];
    }
    if let Some(v) = obj.get("max_width_frac") {
        style.max_width_frac = f32_field(v, "max_width_frac")?.clamp(0.1, 1.0);
    }
    if let Some(v) = obj.get("max_lines") {
        let n = v.as_u64().ok_or_else(|| invalid("max_lines must be 1..=3"))?;
        style.max_lines = n.clamp(1, 3) as u8;
    }
    if let Some(v) = obj.get("max_words_per_line") {
        let n = v.as_u64().ok_or_else(|| invalid("max_words_per_line must be an integer"))?;
        style.max_words_per_line = n.min(u8::MAX as u64) as u8;
    }
    if let Some(v) = obj.get("letter_spacing") {
        style.letter_spacing = f32_field(v, "letter_spacing")?;
    }
    if let Some(v) = obj.get("line_height") {
        style.line_height = f32_field(v, "line_height")?.max(0.5);
    }
    if let Some(v) = obj.get("in_frac") {
        style.in_frac = f32_field(v, "in_frac")?.clamp(0.02, 1.0);
    }
    if let Some(v) = obj.get("hold_sec") {
        style.hold_sec = f32_field(v, "hold_sec")?.max(0.0);
    }
    if let Some(v) = obj.get("out_frac") {
        style.out_frac = f32_field(v, "out_frac")?.clamp(0.0, 0.5);
    }
    if let Some(v) = obj.get("speed") {
        style.speed = f32_field(v, "speed")?.max(0.05);
    }
    if let Some(v) = obj.get("duration_override") {
        style.duration_override = f32_field(v, "duration_override")?.max(0.0);
    }
    if let Some(v) = obj.get("curve") {
        style.curve = parse_curve(v)?;
    }
    if let Some(v) = obj.get("anim_granularity") {
        style.anim_granularity = parse_anim_granularity(v)?;
    }
    if let Some(v) = obj.get("seed") {
        style.seed = v.as_u64().ok_or_else(|| invalid("seed must be an integer"))? as u32;
    }
    if let Some(v) = obj.get("params") {
        let p_obj = v.as_object().ok_or_else(|| invalid("params must be an object"))?;
        for (k, pv) in p_obj {
            if pv.is_null() {
                style.params.remove(k);
            } else if let Some(s) = pv.as_str() {
                if s.starts_with('#') && (s.len() == 7 || s.len() == 9) {
                    style.params.insert(k.clone(), ParamValue::Color(parse_color(pv)?));
                } else {
                    style.params.insert(k.clone(), ParamValue::Choice(s.to_string()));
                }
            } else {
                let parsed: ParamValue = serde_json::from_value(pv.clone())?;
                style.params.insert(k.clone(), parsed);
            }
        }
    }
    Ok(())
}

/// Apply a global template and/or `Style` patch to a `Project`.
/// Accepts either `{ "template": "...", "style": { ... }, "propagate": false }` or direct `Style` fields at top level.
pub fn apply_global_patch(project: &mut Project, patch: &Value) -> Result<(), CoreError> {
    let obj = patch.as_object().ok_or_else(|| invalid("global patch must be a JSON object"))?;
    let old_style = project.style.clone();
    if let Some(t) = obj.get("template") {
        let tid = t.as_str().ok_or_else(|| invalid("template must be a string"))?;
        let def = templates::find(tid).ok_or_else(|| invalid(format!("unknown template: {tid}")))?;
        let changed = project.template != def.id;
        project.template = def.id.to_string();
        if changed && obj.get("reset_defaults").and_then(Value::as_bool).unwrap_or(false) {
            project.style = def.default_style();
        }
    }
    if let Some(style_val) = obj.get("style") {
        apply_style_patch(&mut project.style, style_val)?;
    }
    // Also apply any top-level Style keys for ergonomic patching.
    apply_style_map(&mut project.style, obj)?;

    if obj.get("propagate").and_then(Value::as_bool).unwrap_or(false) {
        let new_style = project.style.clone();
        for cue in &mut project.cues {
            if let Some(ref mut cs) = cue.style {
                cs.propagate_diff(&old_style, &new_style);
            }
        }
    }
    Ok(())
}

/// Apply a patch to a specific cue (by `cue_id`).
pub fn apply_cue_patch(project: &mut Project, cue_id: u64, patch: &Value) -> Result<(), CoreError> {
    let obj = patch.as_object().ok_or_else(|| invalid("cue patch must be a JSON object"))?;
    let global_style = project.style.clone();
    let cue = project
        .cues
        .iter_mut()
        .find(|c| c.id == cue_id)
        .ok_or_else(|| invalid(format!("cue {cue_id} not found")))?;

    if let Some(v) = obj.get("text") {
        cue.text = v.as_str().ok_or_else(|| invalid("cue text must be a string"))?.to_string();
        if !cue.words.is_empty() {
            cue.ensure_words();
        }
    }
    if let Some(v) = obj.get("start") {
        let s = v.as_f64().ok_or_else(|| invalid("cue start must be a number"))?;
        if !s.is_finite() || s < 0.0 {
            return Err(invalid("cue start must be finite and >= 0"));
        }
        cue.start = s;
    }
    if let Some(v) = obj.get("end") {
        let e = v.as_f64().ok_or_else(|| invalid("cue end must be a number"))?;
        if !e.is_finite() || e <= cue.start {
            return Err(invalid("cue end must be finite and > start"));
        }
        cue.end = e;
    }
    if let Some(v) = obj.get("template") {
        if v.is_null() {
            cue.template = None;
        } else {
            let tid = v.as_str().ok_or_else(|| invalid("cue template must be a string or null"))?;
            let def = templates::find(tid).ok_or_else(|| invalid(format!("unknown template: {tid}")))?;
            cue.template = Some(def.id.to_string());
        }
    }
    if let Some(v) = obj.get("style") {
        if v.is_null() {
            cue.style = None;
        } else {
            let st = cue.style.get_or_insert_with(|| global_style.clone());
            apply_style_patch(st, v)?;
        }
    }
    // Check if any direct style keys were passed at top level of cue patch.
    let style_keys = [
        "font_family", "bold", "italic", "font_weight", "text_case", "size", "fill", "color",
        "opacity", "stroke", "shadow", "align", "pos", "max_width_frac", "max_lines",
        "max_words_per_line", "letter_spacing", "line_height", "in_frac", "hold_sec",
        "out_frac", "speed", "duration_override", "curve", "anim_granularity", "seed", "params",
    ];
    if style_keys.iter().any(|k| obj.contains_key(*k)) {
        let st = cue.style.get_or_insert_with(|| global_style.clone());
        apply_style_map(st, obj)?;
    }
    if let Some(v) = obj.get("words") {
        let words: Vec<CueWord> = serde_json::from_value(v.clone())?;
        cue.words = words;
    }
    Ok(())
}

/// Apply a patch to a specific word inside a cue.
pub fn apply_word_patch(
    project: &mut Project,
    cue_id: u64,
    word_index: usize,
    patch: &Value,
) -> Result<(), CoreError> {
    let obj = patch.as_object().ok_or_else(|| invalid("word patch must be a JSON object"))?;
    let base_style = {
        let cue = project
            .cues
            .iter()
            .find(|c| c.id == cue_id)
            .ok_or_else(|| invalid(format!("cue {cue_id} not found")))?;
        project.resolve(cue).1
    };
    let cue = project
        .cues
        .iter_mut()
        .find(|c| c.id == cue_id)
        .ok_or_else(|| invalid(format!("cue {cue_id} not found")))?;
    cue.ensure_words();
    let total_words = cue.words.len();
    let cw = cue
        .words
        .get_mut(word_index)
        .ok_or_else(|| invalid(format!("word index {word_index} out of bounds for cue {cue_id} ({total_words} words)")))?;

    if let Some(v) = obj.get("word") {
        cw.word = v.as_str().ok_or_else(|| invalid("word must be a string"))?.to_string();
        cue.text = cue.words.iter().map(|w| w.word.as_str()).collect::<Vec<_>>().join(" ");
        // Re-borrow cw after updating cue.text
        return apply_word_patch_fields(&mut cue.words[word_index], &base_style, obj);
    }
    apply_word_patch_fields(cw, &base_style, obj)
}

fn apply_word_patch_fields(
    cw: &mut CueWord,
    base_style: &Style,
    obj: &Map<String, Value>,
) -> Result<(), CoreError> {
    if let Some(v) = obj.get("start") {
        cw.start = f32_field(v, "word.start")?.max(0.0);
    }
    if let Some(v) = obj.get("end") {
        cw.end = f32_field(v, "word.end")?.max(cw.start + 0.01);
    }
    if let Some(v) = obj.get("emphasis") {
        cw.emphasis = v.as_bool().ok_or_else(|| invalid("emphasis must be a boolean"))?;
    }

    // Apply nested `style` (WordStyleOverride) if provided, plus top-level shorthand keys.
    let style_obj = obj.get("style").and_then(Value::as_object);
    let get = |key: &str| -> Option<&Value> {
        style_obj.and_then(|m| m.get(key)).or_else(|| obj.get(key))
    };

    if let Some(v) = get("font_family") {
        cw.style.font_family = if v.is_null() {
            None
        } else {
            Some(v.as_str().ok_or_else(|| invalid("font_family must be a string or null"))?.to_string())
        };
    }
    if let Some(v) = get("bold") {
        cw.style.bold = if v.is_null() {
            None
        } else {
            Some(v.as_bool().ok_or_else(|| invalid("bold must be a boolean or null"))?)
        };
    }
    if let Some(v) = get("scale") {
        cw.style.scale = if v.is_null() { None } else { Some(f32_field(v, "scale")?.max(0.1)) };
    }
    if let Some(v) = get("color") {
        cw.style.color = if v.is_null() { None } else { Some(parse_color(v)?) };
    }
    if let Some(v) = get("rot_deg") {
        cw.style.rot_deg = if v.is_null() { None } else { Some(f32_field(v, "rot_deg")?) };
    }
    if let Some(v) = get("dx") {
        cw.style.dx = f32_field(v, "dx")?;
    }
    if let Some(v) = get("dy") {
        cw.style.dy = f32_field(v, "dy")?;
    }
    if let Some(v) = get("break_before") {
        cw.style.break_before = v.as_bool().ok_or_else(|| invalid("break_before must be a boolean"))?;
    }
    if let Some(v) = get("glow") {
        cw.style.glow = if v.is_null() { None } else { Some(f32_field(v, "glow")?.max(0.0)) };
    }
    if let Some(v) = get("anim") {
        cw.style.anim = if v.is_null() { None } else { Some(parse_word_anim(v)?) };
    }
    if let Some(v) = get("template") {
        cw.style.template = if v.is_null() {
            None
        } else {
            let tid = v.as_str().ok_or_else(|| invalid("word template must be a string or null"))?;
            let def = templates::find(tid).ok_or_else(|| invalid(format!("unknown template: {tid}")))?;
            Some(def.id.to_string())
        };
    }

    if let Some(v) = obj.get("full_style") {
        if v.is_null() {
            cw.full_style = None;
        } else {
            let fs = cw.full_style.get_or_insert_with(|| base_style.clone());
            apply_style_patch(fs, v)?;
        }
    }

    // If full-style-only keys are provided directly at top level, populate `full_style` automatically.
    let full_only_keys = [
        "italic", "font_weight", "text_case", "size", "fill", "opacity", "stroke", "shadow",
        "align", "pos", "letter_spacing", "line_height", "in_frac", "hold_sec", "out_frac",
        "speed", "duration_override", "curve", "anim_granularity", "seed", "params",
    ];
    if full_only_keys.iter().any(|k| obj.contains_key(*k)) {
        let fs = cw.full_style.get_or_insert_with(|| base_style.clone());
        apply_style_map(fs, obj)?;
    }

    Ok(())
}

/// Regroup project cues from word-level timecodes without losing sync or per-word overrides.
///
/// `ranges_json` accepts:
/// - Array of `[start_idx, end_idx]` (exclusive end) pairs over the flattened word list, e.g. `[[0, 3], [3, 6]]`
/// - Array of objects `{"start": 0, "end": 3}` or `{"count": 3}`
/// - Array of integers `[3, 3]` (word counts per cue)
pub fn regroup_cues(project: &mut Project, ranges_json: &Value) -> Result<usize, CoreError> {
    let arr = ranges_json
        .as_array()
        .ok_or_else(|| invalid("ranges must be a JSON array"))?;
    if arr.is_empty() {
        return Err(invalid("ranges must not be empty"));
    }

    // Flatten every word across existing cues into absolute timeline timings.
    struct AbsWord {
        abs_start: f64,
        abs_end: f64,
        cw: CueWord,
    }
    let mut flat: Vec<AbsWord> = Vec::new();
    for cue in &mut project.cues {
        cue.ensure_words();
        for w in &cue.words {
            let abs_start = (cue.start + w.start as f64).max(0.0);
            let abs_end = (cue.start + w.end as f64).max(abs_start + 0.05);
            flat.push(AbsWord { abs_start, abs_end, cw: w.clone() });
        }
    }
    if flat.is_empty() {
        return Err(invalid("project has no words to regroup"));
    }

    let mut slices: Vec<(usize, usize)> = Vec::with_capacity(arr.len());
    let mut cursor = 0usize;
    for item in arr {
        if let Some(count) = item.as_u64() {
            let count = count as usize;
            if count == 0 {
                return Err(invalid("range word count must be > 0"));
            }
            let start = cursor;
            let end = (cursor + count).min(flat.len());
            if start >= flat.len() {
                return Err(invalid(format!("range cursor {start} exceeds total words ({})", flat.len())));
            }
            slices.push((start, end));
            cursor = end;
        } else if let Some(pair) = item.as_array() {
            if pair.len() != 2 {
                return Err(invalid("range tuple must be [start, end]"));
            }
            let start = pair[0].as_u64().ok_or_else(|| invalid("range start must be integer"))? as usize;
            let end = pair[1].as_u64().ok_or_else(|| invalid("range end must be integer"))? as usize;
            if start >= end || end > flat.len() {
                return Err(invalid(format!("invalid range [{start}, {end}) for {} words", flat.len())));
            }
            slices.push((start, end));
            cursor = end;
        } else if let Some(obj) = item.as_object() {
            if let Some(count) = obj.get("count").and_then(Value::as_u64) {
                let count = count as usize;
                if count == 0 {
                    return Err(invalid("range count must be > 0"));
                }
                let start = cursor;
                let end = (cursor + count).min(flat.len());
                if start >= flat.len() {
                    return Err(invalid(format!("range cursor {start} exceeds total words ({})", flat.len())));
                }
                slices.push((start, end));
                cursor = end;
            } else {
                let start = obj.get("start").and_then(Value::as_u64).ok_or_else(|| invalid("range.start required"))? as usize;
                let end = obj.get("end").and_then(Value::as_u64).ok_or_else(|| invalid("range.end required"))? as usize;
                if start >= end || end > flat.len() {
                    return Err(invalid(format!("invalid range [{start}, {end}) for {} words", flat.len())));
                }
                slices.push((start, end));
                cursor = end;
            }
        } else {
            return Err(invalid(format!("unsupported range entry: {item}")));
        }
    }

    project.cues.clear();
    for (s, e) in slices {
        let group = &flat[s..e];
        let cue_start = group.first().unwrap().abs_start;
        let cue_end = group.last().unwrap().abs_end.max(cue_start + 0.1);
        let text = group.iter().map(|w| w.cw.word.as_str()).collect::<Vec<_>>().join(" ");
        let words: Vec<CueWord> = group
            .iter()
            .map(|w| {
                let mut cw = w.cw.clone();
                cw.start = (w.abs_start - cue_start).max(0.0) as f32;
                cw.end = (w.abs_end - cue_start).max(cw.start as f64 + 0.05) as f32;
                cw
            })
            .collect();
        project.add_cue_with_words(cue_start, cue_end, &text, words);
    }
    Ok(project.cues.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patches_global_cue_and_word_styles() {
        let mut p = Project::default();
        let id = p.add_cue(1.0, 3.0, "Hello amazing world");

        apply_global_patch(
            &mut p,
            &json!({
                "template": "karaoke_pop",
                "font_family": "Anton",
                "size": 124.0,
                "fill": "#FFCC00",
                "curve": "Overshoot",
                "anim_granularity": "by_word",
                "text_case": "uppercase"
            }),
        )
        .unwrap();
        assert_eq!(p.template, "karaoke_pop");
        assert_eq!(p.style.font_family, "Anton");
        assert_eq!(p.style.size, 124.0);
        assert_eq!(p.style.fill, Fill::Solid([255, 204, 0, 255]));
        assert_eq!(p.style.anim_granularity, AnimGranularity::ByWord);
        assert_eq!(p.style.text_case, TextCase::Uppercase);

        apply_cue_patch(
            &mut p,
            id,
            &json!({
                "template": "viral_mix",
                "start": 1.2,
                "end": 3.4,
                "style": { "size": 140.0, "stroke": { "color": "#000000", "width": 6.0, "origin": "outer" } }
            }),
        )
        .unwrap();
        assert_eq!(p.cues[0].template.as_deref(), Some("viral_mix"));
        assert_eq!(p.cues[0].style.as_ref().unwrap().size, 140.0);
        assert_eq!(p.cues[0].style.as_ref().unwrap().stroke.unwrap().width, 6.0);

        apply_word_patch(
            &mut p,
            id,
            1,
            &json!({
                "emphasis": true,
                "color": "#00FF88",
                "scale": 1.35,
                "rot_deg": -5.0,
                "italic": true,
                "template": "zoom_punch"
            }),
        )
        .unwrap();
        let w1 = &p.cues[0].words[1];
        assert!(w1.emphasis);
        assert_eq!(w1.style.color, Some([0, 255, 136, 255]));
        assert_eq!(w1.style.scale, Some(1.35));
        assert_eq!(w1.style.rot_deg, Some(-5.0));
        assert_eq!(w1.style.template.as_deref(), Some("zoom_punch"));
        assert!(w1.full_style.as_ref().unwrap().italic);
    }

    #[test]
    fn regroups_cues_preserving_word_sync_and_overrides() {
        let mut p = Project::default();
        let id = p.add_cue_with_words(
            1.0,
            3.0,
            "one two three four",
            vec![
                CueWord { word: "one".into(), start: 0.0, end: 0.5, emphasis: false, style: Default::default(), full_style: None },
                CueWord { word: "two".into(), start: 0.5, end: 1.0, emphasis: true, style: Default::default(), full_style: None },
                CueWord { word: "three".into(), start: 1.0, end: 1.5, emphasis: false, style: Default::default(), full_style: None },
                CueWord { word: "four".into(), start: 1.5, end: 2.0, emphasis: false, style: Default::default(), full_style: None },
            ],
        );
        assert_eq!(id, 1);

        let count = regroup_cues(&mut p, &json!([[0, 2], [2, 4]])).unwrap();
        assert_eq!(count, 2);
        assert_eq!(p.cues[0].text, "one two");
        assert!((p.cues[0].start - 1.0).abs() < 1e-5);
        assert!((p.cues[0].end - 2.0).abs() < 1e-5);
        assert!(p.cues[0].words[1].emphasis);

        assert_eq!(p.cues[1].text, "three four");
        assert!((p.cues[1].start - 2.0).abs() < 1e-5);
        assert!((p.cues[1].end - 3.0).abs() < 1e-5);
        assert!((p.cues[1].words[0].start - 0.0).abs() < 1e-5);
        assert!((p.cues[1].words[1].start - 0.5).abs() < 1e-5);
    }
}
