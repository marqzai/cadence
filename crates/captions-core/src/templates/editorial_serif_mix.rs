use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::{Color, Fill, ParamSpec, ShadowStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "editorial_serif_mix",
    name: "Editorial Sans + Serif",
    description: "Pairs clean sans-serif with italic serif on emphasized words, with a soft neon glow or editorial pill.",
    sample_text: "Add *motion* to your video",
    params: || {
        vec![
            ParamSpec::choice(
                "accent_mode",
                "Highlight mode",
                &["Neon Glow", "Editorial Pill", "Clean"],
                "Neon Glow",
            ),
            ParamSpec::color("accent_color", "Accent color", [255, 38, 52, 255]),
            ParamSpec::float("serif_scale", "Italic serif scale", 0.9, 1.45, 1.12),
            ParamSpec::float("glow", "Glow intensity", 0.0, 1.0, 0.72),
            ParamSpec::float("blur_in", "Entrance blur", 0.0, 32.0, 12.0),
            ParamSpec::float("spread", "Stagger spread", 0.0, 0.9, 0.55),
        ]
    },
    defaults: Some(editorial_defaults),
    render,
};

fn editorial_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = false;
    st.size = 78.0;
    st.letter_spacing = -1.5;
    st.fill = Fill::Solid([245, 247, 250, 255]);
    st.stroke = None;
    st.shadow = Some(ShadowStyle { color: [0, 0, 0, 135], dx: 0.0, dy: 4.0, blur: 0.0, opacity: 1.0 });
}

fn clean_token(raw: &str) -> (String, bool) {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('*') && trimmed.ends_with('*') {
        (trimmed[1..trimmed.len() - 1].to_string(), true)
    } else {
        (trimmed.to_string(), false)
    }
}

fn pick_emphasis_word(tokens: &[(String, bool)], s: &Scene) -> usize {
    if let Some(i) = tokens.iter().enumerate().position(|(i, (_, star))| *star || s.word_is_emphasized(i)) {
        return i;
    }
    tokens
        .iter()
        .enumerate()
        .max_by_key(|(_, (w, _))| w.chars().filter(|c| c.is_alphanumeric()).count())
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn render(s: &mut Scene) {
    let raw_words: Vec<&str> = s.text.split_whitespace().collect();
    if raw_words.is_empty() {
        return;
    }
    let tokens: Vec<(String, bool)> = raw_words.iter().map(|w| clean_token(w)).collect();
    let has_explicit = tokens.iter().enumerate().any(|(i, (_, star))| *star || s.word_is_emphasized(i));
    let auto_idx = pick_emphasis_word(&tokens, s);

    let mode = s.style.choice("accent_mode", "Neon Glow");
    let accent = s.style.color("accent_color", [255, 38, 52, 255]);
    let serif_scale = s.style.f("serif_scale", 1.12);
    let glow_amt = s.style.f("glow", 0.72);
    let blur_in = s.style.f("blur_in", 12.0) * s.scale;
    let spread = s.style.f("spread", 0.55);

    let n = tokens.len();
    let mut layouts = Vec::with_capacity(n);
    let mut is_emph = Vec::with_capacity(n);
    let mut space_w = s.size() * 0.28;

    for (i, (word, star)) in tokens.iter().enumerate() {
        let emph = if has_explicit {
            *star || s.word_is_emphasized(i)
        } else {
            i == auto_idx
        };
        is_emph.push(emph);

        let mut st = s.style.clone();
        if let Some(ov) = s.word_override(i) {
            if let Some(ref fam) = ov.font_family {
                st.font_family = fam.clone();
            } else if emph {
                st.font_family = "PlayfairDisplay".into();
            }
            if let Some(b) = ov.bold {
                st.bold = b;
            }
            if let Some(sc) = ov.scale {
                st.size *= sc;
            } else if emph {
                st.size *= serif_scale;
            }
        } else if emph {
            st.font_family = "PlayfairDisplay".into();
            st.size *= serif_scale;
        }
        let lay = s.layout_with_style(word, &st);
        if i == 0 {
            space_w = lay.size * 0.28;
        }
        layouts.push(lay);
    }

    // Wrap into balanced lines respecting max_width_frac.
    let max_w = (s.w as f32 * s.style.max_width_frac.clamp(0.3, 0.95)).max(240.0 * s.scale);
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut cur_w = 0.0f32;
    for i in 0..n {
        let w = layouts[i].bounds.w().max(8.0 * s.scale);
        let forced_break = s.word_override(i).is_some_and(|ov| ov.break_before);
        let add = if lines.last().unwrap().is_empty() { w } else { space_w + w };
        if !lines.last().unwrap().is_empty() && (forced_break || cur_w + add > max_w) {
            lines.push(vec![i]);
            cur_w = w;
        } else {
            lines.last_mut().unwrap().push(i);
            cur_w += add;
        }
    }

    let line_h = s.size() * s.style.line_height.max(1.08);
    let total_h = line_h * lines.len() as f32;
    let y_start = -total_h * 0.5 + line_h * 0.55;

    for (li, line) in lines.iter().enumerate() {
        let line_w: f32 = line.iter().map(|&i| layouts[i].bounds.w()).sum::<f32>()
            + space_w * line.len().saturating_sub(1) as f32;
        let mut cursor_x = -line_w * 0.5;
        let line_y = y_start + li as f32 * line_h;

        for &wi in line {
            let lay = &layouts[wi];
            let b = lay.bounds;
            let w_box = b.w();
            if s.is_word_skipped(wi) {
                cursor_x += w_box + space_w;
                continue;
            }
            let word_cx = cursor_x + w_box * 0.5;
            let offset_x = word_cx - b.cx();
            let offset_y = line_y - b.cy();

            let fallback = spread_local(s.p, wi as f32, n as f32, spread);
            let wp = s.word_progress(wi, fallback);
            if wp <= 0.001 {
                cursor_x += w_box + space_w;
                continue;
            }
            let e = out_cubic(wp);
            let alpha = clamp01(wp * 2.2);
            let dy_in = (1.0 - e) * 14.0 * s.scale;
            let blur = (1.0 - e) * blur_in;
            let emph = is_emph[wi];

            let ov = s.word_override(wi);
            let custom_color: Option<Color> = ov.and_then(|o| o.color);
            let extra_dx = ov.map_or(0.0, |o| o.dx * s.scale);
            let extra_dy = ov.map_or(0.0, |o| o.dy * s.scale);
            let extra_rot = ov.and_then(|o| o.rot_deg).unwrap_or(0.0).to_radians();
            let word_glow = ov.and_then(|o| o.glow).unwrap_or(if emph { glow_amt } else { 0.0 });

            // Optional terracotta / editorial pill behind emphasis word
            if emph && mode == "Editorial Pill" {
                let pad_x = 18.0 * s.scale;
                let pad_y = 10.0 * s.scale;
                let pill_col = custom_color.unwrap_or(accent);
                let px0 = offset_x + b.x0 - pad_x + extra_dx;
                let py0 = offset_y + b.y0 - pad_y + dy_in + extra_dy;
                let px1 = offset_x + b.x1 + pad_x + extra_dx;
                let py1 = offset_y + b.y1 + pad_y + dy_in + extra_dy;
                s.fill_rounded_rect(px0, py0, px1, py1, 14.0 * s.scale, pill_col, alpha * 0.96);
            }

            let word_fill = if let Some(c) = custom_color {
                if emph && mode == "Editorial Pill" {
                    Fill::Solid([255, 255, 255, 255])
                } else {
                    Fill::Solid(c)
                }
            } else if emph {
                match mode {
                    "Editorial Pill" => Fill::Solid([255, 255, 255, 255]),
                    _ => Fill::Solid(accent),
                }
            } else {
                s.style.fill.clone()
            };

            let skew = if emph { -0.21 } else { 0.0 };

            // Soft outer neon bloom for glowing emphasis words
            if word_glow > 0.02 && mode != "Editorial Pill" {
                let glow_col = custom_color.unwrap_or(accent);
                s.layer(
                    LayerOpts {
                        blur: (14.0 + 18.0 * word_glow) * s.scale,
                        alpha: alpha * (0.45 + 0.45 * word_glow),
                        ..Default::default()
                    },
                    |s| {
                        for g in &lay.glyphs {
                            s.draw_glyph_direct(
                                g,
                                &GlyphXf {
                                    dx: offset_x + extra_dx,
                                    dy: offset_y + dy_in + extra_dy,
                                    rot: extra_rot,
                                    skew_x: skew,
                                    alpha: 1.0,
                                    fill: Some(Fill::Solid(glow_col)),
                                    shadow: false,
                                    ..Default::default()
                                },
                            );
                        }
                    },
                );
            }

            for g in &lay.glyphs {
                s.draw_glyph_direct(
                    g,
                    &GlyphXf {
                        dx: offset_x + extra_dx,
                        dy: offset_y + dy_in + extra_dy,
                        rot: extra_rot,
                        skew_x: skew,
                        alpha,
                        blur,
                        fill: Some(word_fill.clone()),
                        ..Default::default()
                    },
                );
            }

            cursor_x += w_box + space_w;
        }
    }
}
