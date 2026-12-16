use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::project::WordAnim;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::{Align, Color, Fill, ParamSpec, ShadowStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "viral_mix",
    name: "Viral Kinetic Mix",
    description: "Stacked editorial lockups with mixed typography, accent highlights, and word-synced blur-in reveals.",
    sample_text: "We're hiring *video* *editors*",
    params: || {
        vec![
            ParamSpec::choice(
                "preset",
                "Editorial style",
                &["Editorial (Sans+Serif)", "Impact (Sans+Condensed)", "Script (Sans+Handwritten)"],
                "Editorial (Sans+Serif)",
            ),
            ParamSpec::color("accent_color", "Accent color", [56, 189, 248, 255]),
            ParamSpec::float("contrast", "Scale contrast", 0.5, 1.5, 1.0),
            ParamSpec::float("blur_in", "Entrance blur", 0.0, 48.0, 20.0),
            ParamSpec::float("glow", "Highlight glow", 0.0, 1.0, 0.55),
            ParamSpec::float("tightness", "Vertical tightness", 0.65, 1.15, 0.84),
        ]
    },
    defaults: Some(viral_defaults),
    render: render,
};

fn viral_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 92.0;
    st.letter_spacing = -2.5;
    st.fill = Fill::Solid([248, 250, 252, 255]);
    st.stroke = None;
    st.shadow = Some(ShadowStyle { color: [0, 0, 0, 140], dx: 0.0, dy: 5.0, blur: 0.0, opacity: 1.0 });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WordRole {
    /// Short connector / preposition (small clean lead-in, e.g. "for", "of", "the").
    Micro,
    /// Standard bold sans word.
    Body,
    /// Large heavy impact word (key noun, number, or first explicit emphasis).
    Impact,
    /// Contrasting hero typeface (serif/script/condensed accent with subtle glow).
    Hero,
}

struct StyledToken {
    text: String,
    role: WordRole,
    use_accent: bool,
}

fn is_connector(word: &str) -> bool {
    let lower = word
        .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
        .to_lowercase();
    matches!(
        lower.as_str(),
        "a" | "o"
            | "as"
            | "os"
            | "e"
            | "ou"
            | "de"
            | "da"
            | "do"
            | "das"
            | "dos"
            | "em"
            | "no"
            | "na"
            | "nos"
            | "nas"
            | "um"
            | "uma"
            | "por"
            | "pra"
            | "para"
            | "com"
            | "que"
            | "se"
            | "ao"
            | "an"
            | "the"
            | "of"
            | "to"
            | "in"
            | "on"
            | "at"
            | "by"
            | "for"
            | "or"
            | "and"
            | "if"
            | "is"
            | "are"
            | "my"
            | "his"
            | "her"
            | "our"
            | "from"
            | "just"
            | "with"
            | "you're"
            | "we're"
            | "i'm"
            | "it's"
            | "of an"
    )
}

fn classify_tokens(raw: &str, s: &Scene) -> Vec<StyledToken> {
    let raw_words: Vec<&str> = raw.split_whitespace().collect();
    if raw_words.is_empty() {
        return Vec::new();
    }

    let mut explicit_indices = Vec::new();
    let mut cleaned = Vec::with_capacity(raw_words.len());
    for (i, w) in raw_words.iter().enumerate() {
        let star = w.len() >= 3 && w.starts_with('*') && w.ends_with('*');
        let text = if star { &w[1..w.len() - 1] } else { *w };
        let emp = star || s.word_is_emphasized(i);
        if emp {
            explicit_indices.push(i);
        }
        cleaned.push((text.to_string(), emp));
    }

    let n = cleaned.len();
    let mut tokens: Vec<StyledToken> = cleaned
        .iter()
        .map(|(text, _)| {
            let has_digit = text.chars().any(|c| c.is_ascii_digit());
            let role = if has_digit {
                WordRole::Impact
            } else if n >= 3 && is_connector(text) {
                WordRole::Micro
            } else {
                WordRole::Body
            };
            StyledToken { text: text.clone(), role, use_accent: has_digit }
        })
        .collect();

    if !explicit_indices.is_empty() {
        // Explicit user emphasis: last emphasized word becomes Hero (accent + contrasting typeface),
        // earlier emphasized words become Impact (oversized bold).
        let last_emp = *explicit_indices.last().unwrap();
        for &idx in &explicit_indices {
            if idx == last_emp {
                tokens[idx].role = WordRole::Hero;
                tokens[idx].use_accent = true;
            } else {
                tokens[idx].role = WordRole::Impact;
            }
        }
    } else if n == 1 {
        tokens[0].role = WordRole::Hero;
        tokens[0].use_accent = true;
    } else if n == 2 {
        // Classic 2-word viral lockup: e.g. "skilled / video" or "part / work"
        tokens[0].role = WordRole::Impact;
        tokens[0].use_accent = true;
        tokens[1].role = WordRole::Hero;
        tokens[1].use_accent = false;
    } else {
        // Multi-word editorial lockup:
        // Last non-connector word becomes Hero (accent + contrasting serif/script/condensed);
        // longest earlier non-connector word becomes oversized Impact!
        let hero_idx = (0..n)
            .rev()
            .find(|&i| !is_connector(&tokens[i].text))
            .unwrap_or(n - 1);
        tokens[hero_idx].role = WordRole::Hero;
        tokens[hero_idx].use_accent = true;

        let impact_candidate = (0..n)
            .filter(|&i| i != hero_idx && !is_connector(&tokens[i].text))
            .max_by_key(|&i| tokens[i].text.chars().filter(|c| c.is_alphanumeric()).count());
        if let Some(imp) = impact_candidate {
            tokens[imp].role = WordRole::Impact;
        }
    }

    tokens
}

fn render(s: &mut Scene) {
    let tokens = classify_tokens(s.text, s);
    if tokens.is_empty() {
        return;
    }

    let preset = s.style.choice("preset", "Editorial (Sans+Serif)");
    let accent = s.style.color("accent_color", [56, 189, 248, 255]);
    let contrast = s.style.f("contrast", 1.0).clamp(0.4, 1.6);
    let blur_max = s.style.f("blur_in", 20.0) * s.scale;
    let glow_amt = s.style.f("glow", 0.55).clamp(0.0, 1.0);
    let tightness = s.style.f("tightness", 0.84).clamp(0.6, 1.2);

    // Choose contrasting typeface families & typographic transforms per preset
    let (hero_font, hero_upper, hero_tilt_deg, impact_font, impact_upper) = match preset {
        "Impact (Sans+Condensed)" => ("Bebas Neue", true, 0.0_f32, "Bebas Neue", true),
        "Script (Sans+Handwritten)" => ("Caveat", false, -3.5_f32, s.style.font_family.as_str(), false),
        _ => ("Playfair Display", false, -2.8_f32, s.style.font_family.as_str(), false),
    };

    // Scale factors for the 4 editorial hierarchy tiers
    let micro_scale = (1.0 - 0.44 * contrast).clamp(0.44, 0.72);
    let body_scale = (1.0 - 0.14 * contrast).clamp(0.76, 0.96);
    let impact_scale = (1.0 + 0.30 * contrast).clamp(1.08, 1.50);
    let hero_scale = match preset {
        "Impact (Sans+Condensed)" => (1.0 + 0.40 * contrast).clamp(1.15, 1.65),
        "Script (Sans+Handwritten)" => (1.0 + 0.36 * contrast).clamp(1.12, 1.60),
        _ => (1.0 + 0.26 * contrast).clamp(1.10, 1.48),
    };

    // Build per-word vector layouts with their exact contrasting typefaces & per-word overrides
    struct WordBox {
        layout: std::sync::Arc<crate::layout::Layout>,
        role: WordRole,
        color_override: Option<Color>,
        font_px: f32,
        tilt_rad: f32,
        dx: f32,
        dy: f32,
        break_before: bool,
        glow: f32,
        anim: Option<WordAnim>,
    }

    let mut boxes = Vec::with_capacity(tokens.len());
    for (idx, tok) in tokens.iter().enumerate() {
        let ov = s.word_override(idx);
        let mut st = s.style.clone();
        st.max_lines = 1;
        st.max_words_per_line = 0;

        let (display, mut scale_f, mut tilt_deg) = match tok.role {
            WordRole::Micro => {
                st.font_family = s.style.font_family.clone();
                st.bold = false;
                st.letter_spacing = s.style.letter_spacing * 0.4;
                (tok.text.clone(), micro_scale, 0.0)
            }
            WordRole::Body => {
                st.font_family = s.style.font_family.clone();
                st.bold = true;
                st.letter_spacing = s.style.letter_spacing - 1.5;
                (tok.text.clone(), body_scale, 0.0)
            }
            WordRole::Impact => {
                st.font_family = impact_font.to_string();
                st.bold = true;
                st.letter_spacing = if impact_upper { 1.0 } else { s.style.letter_spacing - 3.0 };
                let txt = if impact_upper { tok.text.to_uppercase() } else { tok.text.clone() };
                (txt, impact_scale, 0.0)
            }
            WordRole::Hero => {
                st.font_family = hero_font.to_string();
                st.bold = true;
                st.letter_spacing = if hero_upper { 1.2 } else { -1.0 };
                let txt = if hero_upper { tok.text.to_uppercase() } else { tok.text.clone() };
                (txt, hero_scale, hero_tilt_deg)
            }
        };

        let mut color_override = if tok.use_accent { Some(accent) } else { None };
        let mut word_dx = 0.0_f32;
        let mut word_dy = 0.0_f32;
        let mut break_before = false;
        let mut word_glow = if tok.use_accent { glow_amt } else { 0.0 };
        let mut word_anim = None;

        if let Some(ov) = ov {
            if let Some(fam) = &ov.font_family {
                st.font_family = fam.clone();
            }
            if let Some(b) = ov.bold {
                st.bold = b;
            }
            if let Some(sc) = ov.scale {
                scale_f *= sc.clamp(0.3, 3.0);
            }
            if let Some(c) = ov.color {
                color_override = Some(c);
            }
            if let Some(deg) = ov.rot_deg {
                tilt_deg = deg;
            }
            word_dx = ov.dx * s.scale;
            word_dy = ov.dy * s.scale;
            break_before = ov.break_before;
            if let Some(g) = ov.glow {
                word_glow = g.clamp(0.0, 1.0);
            }
            word_anim = ov.anim;
        }

        st.size = (s.style.size * scale_f).max(16.0);
        let lay = s.layout_with_style(&display, &st);
        boxes.push(WordBox {
            font_px: lay.size,
            layout: lay,
            role: tok.role,
            color_override,
            tilt_rad: tilt_deg.to_radians(),
            dx: word_dx,
            dy: word_dy,
            break_before,
            glow: word_glow,
            anim: word_anim,
        });
    }

    // Editorial poster line packing (respects explicit per-word `break_before` too!)
    let max_w = s.w as f32 * s.style.max_width_frac.clamp(0.25, 0.96);
    let max_tiers = (s.style.max_lines as usize).max(2).min(4);
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut line_w = 0.0_f32;

    for (idx, wb) in boxes.iter().enumerate() {
        let w = wb.layout.bounds.w().max(wb.font_px * 0.25);
        let sp = wb.font_px * 0.24;
        let cur_line = lines.last().unwrap();

        let should_break = if cur_line.is_empty() {
            false
        } else if wb.break_before {
            true
        } else if lines.len() >= max_tiers {
            false
        } else {
            let prev_role = boxes[*cur_line.last().unwrap()].role;
            let width_overflow = line_w + sp + w > max_w * 0.78;
            let role_shift = (matches!(prev_role, WordRole::Micro | WordRole::Body)
                && matches!(wb.role, WordRole::Impact | WordRole::Hero)
                && cur_line.len() >= 1)
                || (prev_role == WordRole::Impact && wb.role == WordRole::Hero);
            width_overflow || role_shift
        };

        if should_break {
            lines.push(vec![idx]);
            line_w = w;
        } else {
            lines.last_mut().unwrap().push(idx);
            line_w = if line_w == 0.0 { w } else { line_w + sp + w };
        }
    }

    // Compute tight vertical stack coordinates (negative/compact leading for true poster lockup)
    let mut line_heights: Vec<f32> = Vec::with_capacity(lines.len());
    for word_indices in &lines {
        let max_h = word_indices
            .iter()
            .map(|&i| boxes[i].font_px)
            .fold(0.0_f32, f32::max);
        line_heights.push(max_h);
    }

    let mut line_ys = Vec::with_capacity(lines.len());
    let mut y_acc = 0.0_f32;
    for (li, &lh) in line_heights.iter().enumerate() {
        if li == 0 {
            line_ys.push(0.0);
        } else {
            let prev_h = line_heights[li - 1];
            let step = (prev_h * 0.5 + lh * 0.5) * tightness;
            y_acc += step;
            line_ys.push(y_acc);
        }
    }
    let y_mid = y_acc * 0.5;
    for y in &mut line_ys {
        *y -= y_mid;
    }

    let n_words = boxes.len();

    // Render each word synced to its exact spoken timecode with cinematic blur-in + scale settle + glow
    for (li, word_indices) in lines.iter().enumerate() {
        let total_line_w: f32 = word_indices
            .iter()
            .enumerate()
            .map(|(j, &idx)| {
                let w = boxes[idx].layout.bounds.w().max(boxes[idx].font_px * 0.22);
                let sp = boxes[idx].font_px * 0.24;
                if j == 0 { w } else { sp + w }
            })
            .sum();

        let mut cursor_x = match s.style.align {
            Align::Left => -max_w * 0.5,
            Align::Center => -total_line_w * 0.5,
            Align::Right => max_w * 0.5 - total_line_w,
        };
        let line_cy = line_ys[li];

        for (j, &idx) in word_indices.iter().enumerate() {
            let wb = &boxes[idx];
            let w_width = wb.layout.bounds.w().max(wb.font_px * 0.22);
            let sp = wb.font_px * 0.24;
            if j > 0 {
                cursor_x += sp;
            }
            if s.is_word_skipped(idx) {
                cursor_x += w_width;
                continue;
            }

            // Exact spoken word timing (or smooth staggered fallback when manual text)
            let raw_p = s.word_progress(idx, spread_local(s.p, idx as f32, n_words as f32, 0.72));
            if raw_p <= 0.001 {
                cursor_x += w_width;
                continue;
            }

            let e = out_cubic(raw_p);
            let alpha = clamp01(raw_p * 2.6);
            let (cur_blur, rise, sc) = match wb.anim {
                Some(WordAnim::SlideUp) => (0.0, (1.0 - e) * wb.font_px * 0.42, 1.0),
                Some(WordAnim::ZoomPunch) => (0.0, 0.0, lerp(0.55, 1.0, out_back(raw_p))),
                Some(WordAnim::Fade) => (0.0, 0.0, 1.0),
                Some(WordAnim::BlurIn) | None => (
                    (1.0 - e) * blur_max,
                    (1.0 - e) * wb.font_px * 0.14,
                    match wb.role {
                        WordRole::Hero | WordRole::Impact => lerp(1.09, 1.0, e),
                        _ => lerp(0.95, 1.0, e),
                    },
                ),
            };

            let word_cx = cursor_x + w_width * 0.5;
            let shift_x = word_cx - wb.layout.bounds.cx() + wb.dx;
            let shift_y = line_cy - wb.layout.bounds.cy() + rise + wb.dy;

            let word_fill = wb.color_override.map(Fill::Solid);
            let glow_color = wb.color_override.unwrap_or(accent);
            let tilt = wb.tilt_rad;

            // Optional soft colored glow behind accent / custom-glow words
            if wb.glow > 0.02 {
                let glow_blur = (14.0 * wb.glow + cur_blur * 0.5) * s.scale.max(0.4);
                let glow_alpha = alpha * wb.glow * 0.55;
                let glyphs_ref = &wb.layout.glyphs;
                s.layer(
                    LayerOpts { blur: glow_blur, alpha: glow_alpha, ..Default::default() },
                    |s| {
                        for g in glyphs_ref {
                            if g.is_space {
                                continue;
                            }
                            let mut g2 = g.clone();
                            g2.x += shift_x;
                            g2.y += shift_y;
                            g2.cx += shift_x;
                            g2.cy += shift_y;
                            let mut xf = GlyphXf::at(0.0, 0.0, 1.0);
                            xf.sx = sc;
                            xf.sy = sc;
                            xf.rot = tilt;
                            xf.fill = Some(Fill::Solid(glow_color));
                            xf.shadow = false;
                            s.draw_glyph_direct(&g2, &xf);
                        }
                    },
                );
            }

            // Main word draw: uses blurred layer ONLY during entrance reveal; crisp direct draw at rest
            if cur_blur > 0.35 {
                let glyphs_ref = &wb.layout.glyphs;
                s.layer(
                    LayerOpts { blur: cur_blur, alpha, ..Default::default() },
                    |s| {
                        for g in glyphs_ref {
                            if g.is_space {
                                continue;
                            }
                            let mut g2 = g.clone();
                            g2.x += shift_x;
                            g2.y += shift_y;
                            g2.cx += shift_x;
                            g2.cy += shift_y;
                            let mut xf = GlyphXf::at(0.0, 0.0, 1.0);
                            xf.sx = sc;
                            xf.sy = sc;
                            xf.rot = tilt;
                            xf.fill = word_fill.clone();
                            s.draw_glyph_direct(&g2, &xf);
                        }
                    },
                );
            } else {
                for g in &wb.layout.glyphs {
                    if g.is_space {
                        continue;
                    }
                    let mut g2 = g.clone();
                    g2.x += shift_x;
                    g2.y += shift_y;
                    g2.cx += shift_x;
                    g2.cy += shift_y;
                    let mut xf = GlyphXf::at(0.0, 0.0, alpha);
                    xf.sx = sc;
                    xf.sy = sc;
                    xf.rot = tilt;
                    xf.fill = word_fill.clone();
                    s.draw_glyph_direct(&g2, &xf);
                }
            }

            cursor_x += w_width;
        }
    }
}
