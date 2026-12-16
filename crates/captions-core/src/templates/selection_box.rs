use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, ShadowStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "selection_box",
    name: "Selection Box",
    description: "Italic serif highlight word framed by a design-tool selection box with 4 corner handles.",
    sample_text: "you need this *framework*",
    params: || {
        vec![
            ParamSpec::color("box_color", "Selection color", [56, 189, 248, 255]),
            ParamSpec::float("border_width", "Border width", 1.0, 5.0, 2.0),
            ParamSpec::float("handle_size", "Handle size", 4.0, 14.0, 7.5),
            ParamSpec::float("fill_alpha", "Tint opacity", 0.0, 0.45, 0.16),
            ParamSpec::float("spread", "Word cadence", 0.0, 0.9, 0.60),
        ]
    },
    defaults: Some(selection_defaults),
    render,
};

fn selection_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = false;
    st.size = 66.0;
    st.letter_spacing = -1.0;
    st.fill = Fill::Solid([242, 244, 248, 255]);
    st.stroke = None;
    st.shadow = Some(ShadowStyle { color: [0, 0, 0, 150], dx: 0.0, dy: 3.0, blur: 0.0, opacity: 1.0 });
}

fn clean_word(raw: &str) -> (String, bool) {
    let t = raw.trim();
    if t.len() >= 2 && t.starts_with('*') && t.ends_with('*') {
        (t[1..t.len() - 1].to_string(), true)
    } else {
        (t.to_string(), false)
    }
}

fn render(s: &mut Scene) {
    let raw_words: Vec<&str> = s.text.split_whitespace().collect();
    if raw_words.is_empty() {
        return;
    }
    let tokens: Vec<(String, bool)> = raw_words.iter().map(|w| clean_word(w)).collect();
    let n = tokens.len();

    let box_col = s.style.color("box_color", [56, 189, 248, 255]);
    let border_w = s.style.f("border_width", 2.0) * s.scale;
    let handle_sz = s.style.f("handle_size", 7.5) * s.scale;
    let fill_a = s.style.f("fill_alpha", 0.16);
    let spread = s.style.f("spread", 0.60);

    let has_explicit = tokens.iter().enumerate().any(|(i, (_, st))| *st || s.word_is_emphasized(i));
    let default_target = n.saturating_sub(1);

    let mut layouts = Vec::with_capacity(n);
    let mut selected = Vec::with_capacity(n);
    let mut space_w = s.size() * 0.27;

    for (i, (word, star)) in tokens.iter().enumerate() {
        let is_sel = if has_explicit {
            *star || s.word_is_emphasized(i)
        } else {
            i == default_target
        };
        selected.push(is_sel);

        let mut st = s.style.clone();
        if let Some(ov) = s.word_override(i) {
            if let Some(ref fam) = ov.font_family {
                st.font_family = fam.clone();
            } else if is_sel {
                st.font_family = "PlayfairDisplay".into();
            }
            if let Some(b) = ov.bold {
                st.bold = b;
            }
            if let Some(sc) = ov.scale {
                st.size *= sc;
            } else if is_sel {
                st.size *= 1.08;
            }
        } else if is_sel {
            st.font_family = "PlayfairDisplay".into();
            st.size *= 1.08;
        }
        let lay = s.layout_with_style(word, &st);
        if i == 0 {
            space_w = lay.size * 0.27;
        }
        layouts.push(lay);
    }

    let max_w = (s.w as f32 * s.style.max_width_frac.clamp(0.3, 0.95)).max(240.0 * s.scale);
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut cur_w = 0.0f32;
    for i in 0..n {
        let w = layouts[i].bounds.w().max(8.0 * s.scale);
        let forced = s.word_override(i).is_some_and(|ov| ov.break_before);
        let add = if lines.last().unwrap().is_empty() { w } else { space_w + w };
        if !lines.last().unwrap().is_empty() && (forced || cur_w + add > max_w) {
            lines.push(vec![i]);
            cur_w = w;
        } else {
            lines.last_mut().unwrap().push(i);
            cur_w += add;
        }
    }

    let line_h = s.size() * s.style.line_height.max(1.15);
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
            let alpha = clamp01(wp * 2.5);
            let blur = (1.0 - e) * 10.0 * s.scale;
            let ov = s.word_override(wi);
            let extra_dx = ov.map_or(0.0, |o| o.dx * s.scale);
            let extra_dy = ov.map_or(0.0, |o| o.dy * s.scale);
            let extra_rot = ov.and_then(|o| o.rot_deg).unwrap_or(0.0).to_radians();
            let custom_col = ov.and_then(|o| o.color);

            if selected[wi] {
                // Design-tool bounding box springs in cleanly around the word
                let box_e = out_back(clamp01((wp - 0.10) / 0.85));
                let pad_x = 10.0 * s.scale;
                let pad_y = 6.0 * s.scale;
                let cx = offset_x + b.cx() + extra_dx;
                let cy = offset_y + b.cy() + extra_dy;
                let hw = (b.w() * 0.5 + pad_x) * (0.88 + 0.12 * box_e);
                let hh = (b.h() * 0.5 + pad_y) * (0.88 + 0.12 * box_e);
                let (x0, x1) = (cx - hw, cx + hw);
                let (y0, y1) = (cy - hh, cy + hh);
                let col = custom_col.unwrap_or(box_col);

                // Translucent selection tint
                if fill_a > 0.005 {
                    s.fill_rect(x0, y0, x1, y1, col, fill_a * alpha);
                }
                // Crisp 1-2px outline
                s.stroke_rounded_rect(x0, y0, x1, y1, 0.0, col, border_w, 0.95 * alpha);
                // 4 corner anchor handles (white core + colored outline)
                let h2 = handle_sz * 0.5;
                for (hx, hy) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                    s.fill_rect(hx - h2, hy - h2, hx + h2, hy + h2, [255, 255, 255, 255], alpha);
                    s.stroke_rounded_rect(
                        hx - h2,
                        hy - h2,
                        hx + h2,
                        hy + h2,
                        0.0,
                        col,
                        (border_w * 0.85).max(1.2 * s.scale),
                        alpha,
                    );
                }
            }

            let skew = if selected[wi] { -0.20 } else { 0.0 };
            let fill = if let Some(c) = custom_col {
                Fill::Solid(c)
            } else {
                s.style.fill.clone()
            };

            for g in &lay.glyphs {
                s.draw_glyph_direct(
                    g,
                    &GlyphXf {
                        dx: offset_x + extra_dx,
                        dy: offset_y + extra_dy,
                        rot: extra_rot,
                        skew_x: skew,
                        alpha,
                        blur,
                        fill: Some(fill.clone()),
                        ..Default::default()
                    },
                );
            }

            cursor_x += w_box + space_w;
        }
    }
}
