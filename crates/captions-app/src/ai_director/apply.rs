use super::heuristic::project_has_word_timings;
use super::{AiDirectionRequest, AiDirectorPlan, AiRegroupRange, ApplyReport, BUNDLED_FAMILIES};
use captions_core::font;
use captions_core::project::{Cue, CueWord, Project, WordStyleOverride};
use captions_core::style::{
    Color, Fill, MotionCurve, ShadowStyle, StrokeOrigin, StrokeStyle, TextCase, WHITE,
};
use captions_core::templates;
use std::collections::HashSet;

pub fn apply_plan_to_project(
    project: &mut Project,
    plan: &AiDirectorPlan,
    req: &AiDirectionRequest,
    used_llm: bool,
    note: Option<String>,
) -> ApplyReport {
    let mut regrouped = false;
    if req.regroup_cues && !plan.regroup.is_empty() && project_has_word_timings(project) {
        if apply_regroup(project, &plan.regroup) {
            regrouped = true;
        }
    }

    let allowed_sys: HashSet<String> = if req.allow_system_fonts {
        font::library().families().iter().cloned().collect()
    } else {
        HashSet::new()
    };

    let base_color = plan
        .palette
        .base_hex
        .as_deref()
        .and_then(parse_hex_color)
        .unwrap_or(WHITE);
    let accent_color = plan
        .palette
        .accent_hex
        .as_deref()
        .and_then(parse_hex_color)
        .unwrap_or([255, 224, 71, 255]);
    let stroke_color = plan
        .palette
        .stroke_hex
        .as_deref()
        .and_then(parse_hex_color)
        .unwrap_or([10, 12, 18, 255]);

    // 1. Apply Global
    let global_tpl_id = plan
        .global
        .template
        .as_deref()
        .and_then(|id| templates::find(id).map(|d| d.id))
        .unwrap_or("karaoke_pop");
    let tpl_def = templates::find(global_tpl_id).unwrap_or(&templates::TEMPLATES[0]);
    let mut global_style = tpl_def.default_style();
    global_style.font_family = resolve_font(plan.global.font.as_deref(), &allowed_sys, "Poppins");
    global_style.fill = Fill::Solid(base_color);
    if let Some(sz) = plan.global.size {
        global_style.size = sz.clamp(36.0, 220.0);
    }
    if let Some(w) = plan.global.weight {
        global_style.font_weight = w.clamp(300, 900);
        global_style.bold = global_style.font_weight >= 700;
    }
    if let Some(ref tc) = plan.global.text_case {
        global_style.text_case = parse_text_case(tc);
    }
    if let Some(ref c) = plan.global.curve {
        if let Some(curve) = resolve_curve(c) {
            global_style.curve = curve;
        }
    }
    if let Some(py) = plan.global.pos_y {
        global_style.pos[1] = py.clamp(0.18, 0.86);
    }
    if let Some(sw) = plan.global.stroke_width {
        let sw = sw.clamp(0.0, 18.0);
        if sw > 0.1 {
            global_style.stroke = Some(StrokeStyle {
                color: stroke_color,
                width: sw,
                origin: StrokeOrigin::Outer,
            });
        } else {
            global_style.stroke = None;
        }
    }
    if let Some(sb) = plan.global.shadow_blur {
        let sb = sb.clamp(0.0, 48.0);
        if sb > 0.1 {
            global_style.shadow = Some(ShadowStyle {
                color: [0, 0, 0, 190],
                dx: 0.0,
                dy: 4.0,
                blur: sb,
                opacity: 0.85,
            });
        }
    }
    // Sync template accent color params if present
    for key in ["highlight", "accent", "bar_color", "box_color", "pill_color", "marker_color"] {
        if let Some(captions_core::style::ParamValue::Color(c)) = global_style.params.get_mut(key) {
            *c = accent_color;
        }
    }

    project.template = global_tpl_id.to_string();
    project.style = global_style.clone();

    // Clear previous overrides cleanly so the new direction is coherent
    for cue in &mut project.cues {
        cue.template = None;
        cue.style = None;
        for w in &mut cue.words {
            w.emphasis = false;
            w.style = WordStyleOverride::default();
            w.full_style = None;
        }
    }

    // 2. Apply Cue Overrides
    let mut cues_styled = 0usize;
    for co in &plan.cue_overrides {
        let Some(cue) = project.cues.get_mut(co.cue_index) else {
            continue;
        };
        let cue_tpl = co
            .template
            .as_deref()
            .and_then(|id| templates::find(id).map(|d| d.id));
        let mut st = if let Some(tid) = cue_tpl {
            let mut merged = global_style.clone();
            if let Some(def) = templates::find(tid) {
                for spec in (def.params)() {
                    merged.params.entry(spec.key).or_insert(spec.default);
                }
            }
            merged
        } else {
            global_style.clone()
        };

        if let Some(ref f) = co.font {
            st.font_family = resolve_font(Some(f), &allowed_sys, &global_style.font_family);
        }
        if let Some(col) = co.color_hex.as_deref().and_then(parse_hex_color) {
            if let Some(col2) = co.gradient_to_hex.as_deref().and_then(parse_hex_color) {
                st.fill = Fill::Gradient {
                    stops: vec![col, col2],
                    angle_deg: 25.0,
                };
            } else {
                st.fill = Fill::Solid(col);
            }
        }
        if let Some(sc) = co.size_scale {
            st.size = (global_style.size * sc.clamp(0.7, 1.8)).clamp(36.0, 240.0);
        }
        if let Some(w) = co.weight {
            st.font_weight = w.clamp(300, 900);
            st.bold = st.font_weight >= 700;
        }
        if let Some(it) = co.italic {
            st.italic = it;
        }
        if let Some(ref tc) = co.text_case {
            st.text_case = parse_text_case(tc);
        }
        if let Some(py) = co.pos_y {
            st.pos[1] = py.clamp(0.18, 0.86);
        }
        if let Some(ref c) = co.curve {
            if let Some(curve) = resolve_curve(c) {
                st.curve = curve;
            }
        }
        if let Some(sw) = co.stroke_width {
            let sw = sw.clamp(0.0, 18.0);
            if sw > 0.1 {
                st.stroke = Some(StrokeStyle {
                    color: stroke_color,
                    width: sw,
                    origin: StrokeOrigin::Outer,
                });
            }
        }

        cue.template = cue_tpl.map(str::to_string);
        cue.style = Some(st);
        cues_styled += 1;
    }

    // 3. Apply Word Overrides
    let mut words_styled = 0usize;
    for wo in &plan.word_overrides {
        let Some(cue) = project.cues.get_mut(wo.cue_index) else {
            continue;
        };
        cue.ensure_words();
        let base_cue_style = cue.style.clone().unwrap_or_else(|| global_style.clone());
        let Some(cw) = cue.words.get_mut(wo.word_index) else {
            continue;
        };

        let mut ov = WordStyleOverride::default();
        let mut full = base_cue_style.clone();
        let mut needs_full = false;

        if let Some(tid) = wo.template.as_deref().and_then(|id| templates::find(id).map(|d| d.id)) {
            ov.template = Some(tid.to_string());
        }
        if let Some(ref f) = wo.font {
            let resolved = resolve_font(Some(f), &allowed_sys, &base_cue_style.font_family);
            if resolved != base_cue_style.font_family {
                ov.font_family = Some(resolved.clone());
                full.font_family = resolved;
            }
        }
        if let Some(col) = wo.color_hex.as_deref().and_then(parse_hex_color) {
            if let Some(col2) = wo.gradient_to_hex.as_deref().and_then(parse_hex_color) {
                full.fill = Fill::Gradient {
                    stops: vec![col, col2],
                    angle_deg: 25.0,
                };
                ov.color = Some(col);
                needs_full = true;
            } else {
                ov.color = Some(col);
                full.fill = Fill::Solid(col);
            }
        }
        if let Some(sc) = wo.scale {
            let sc = sc.clamp(0.65, 2.0);
            ov.scale = Some(sc);
            full.size = (base_cue_style.size * sc).clamp(24.0, 260.0);
        }
        if let Some(w) = wo.weight {
            let w = w.clamp(300, 900);
            ov.bold = Some(w >= 700);
            if w != base_cue_style.font_weight {
                full.font_weight = w;
                needs_full = true;
            }
        }
        if let Some(it) = wo.italic {
            if it != base_cue_style.italic {
                full.italic = it;
                needs_full = true;
            }
        }
        if let Some(ref tc) = wo.text_case {
            let parsed = parse_text_case(tc);
            if parsed != base_cue_style.text_case {
                full.text_case = parsed;
                needs_full = true;
            }
        }
        if let Some(ref c) = wo.curve {
            if let Some(curve) = resolve_curve(c) {
                if curve != base_cue_style.curve {
                    full.curve = curve;
                    needs_full = true;
                }
            }
        }
        if !ov.is_empty() || needs_full {
            cw.emphasis = true;
            cw.style = ov;
            cw.full_style = if needs_full { Some(full) } else { None };
            words_styled += 1;
        }
    }

    let summary = plan.summary.clone().unwrap_or_else(|| {
        format!(
            "Direction applied: {} highlighted cues and {} emphasized words.",
            cues_styled, words_styled
        )
    });

    ApplyReport {
        summary,
        cues_styled,
        words_styled,
        regrouped,
        used_llm,
        note,
    }
}

fn apply_regroup(project: &mut Project, ranges: &[AiRegroupRange]) -> bool {
    // Flatten all words with absolute start/end timestamps
    let flat: Vec<(String, f64, f64)> = project
        .cues
        .iter()
        .flat_map(|c| {
            c.words
                .iter()
                .map(move |w| (w.word.clone(), c.start + w.start as f64, c.start + w.end as f64))
        })
        .collect();
    if flat.is_empty() {
        return false;
    }

    // Validate full, monotonic coverage
    let mut new_cues = Vec::new();
    let mut expected = 0usize;
    let mut next_id = 1u64;
    for r in ranges {
        if r.word_start != expected || r.word_end <= r.word_start || r.word_end > flat.len() {
            return false;
        }
        let slice = &flat[r.word_start..r.word_end];
        let cue_start = slice.first().unwrap().1;
        let cue_end = slice
            .last()
            .unwrap()
            .2
            .max(cue_start + 0.12);
        let text = slice
            .iter()
            .map(|(t, _, _)| t.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let words: Vec<CueWord> = slice
            .iter()
            .map(|(t, ws, we)| {
                let s = (ws - cue_start).max(0.0) as f32;
                let e = ((we - cue_start) as f32).max(s + 0.04);
                CueWord {
                    word: t.clone(),
                    start: s,
                    end: e,
                    emphasis: false,
                    style: WordStyleOverride::default(),
                    full_style: None,
                }
            })
            .collect();
        new_cues.push(Cue {
            id: next_id,
            start: cue_start,
            end: cue_end,
            text,
            words,
            template: None,
            style: None,
        });
        next_id += 1;
        expected = r.word_end;
    }

    if expected != flat.len() || new_cues.is_empty() {
        return false;
    }
    project.cues = new_cues;
    true
}

fn resolve_font(requested: Option<&str>, allowed_sys: &HashSet<String>, fallback: &str) -> String {
    let Some(req) = requested.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback.to_string();
    };
    if let Some(&bundled) = BUNDLED_FAMILIES
        .iter()
        .find(|f| f.eq_ignore_ascii_case(req))
    {
        return bundled.to_string();
    }
    if let Some(sys) = allowed_sys.iter().find(|f| f.eq_ignore_ascii_case(req)) {
        return sys.clone();
    }
    fallback.to_string()
}

fn resolve_curve(name: &str) -> Option<MotionCurve> {
    let target = name.trim().to_lowercase();
    MotionCurve::PRESETS
        .iter()
        .find(|(n, _)| n.to_lowercase() == target)
        .map(|(_, c)| *c)
}

fn parse_text_case(s: &str) -> TextCase {
    match s.trim().to_ascii_lowercase().as_str() {
        "upper" | "uppercase" | "caps" | "all_caps" => TextCase::Uppercase,
        "lower" | "lowercase" => TextCase::Lowercase,
        "capitalize" | "title" => TextCase::Capitalize,
        _ => TextCase::Original,
    }
}

pub fn parse_hex_color(s: &str) -> Option<Color> {
    let hex = s.trim().trim_start_matches('#');
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some([r, g, b, 255])
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some([r, g, b, a])
        }
        _ => None,
    }
}

