use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "saas_rack_focus",
    name: "Optical Focus + Card",
    description: "SaaS-style entrance with progressive word-by-word optical focus, accent color, and an optional frosted card.",
    sample_text: "Meet the new *studio*",
    params: || {
        vec![
            ParamSpec::color("accent_color", "Accent color", [99, 102, 241, 255]),
            ParamSpec::float("max_blur", "Initial blur", 6.0, 48.0, 26.0),
            ParamSpec::float("spread", "Stagger spread", 0.0, 0.9, 0.52),
            ParamSpec::choice("card_mode", "Frosted card", &["With Card", "No Card"], "With Card"),
            ParamSpec::color("card_color", "Card color", [255, 255, 255, 36]),
        ]
    },
    defaults: Some(saas_defaults),
    render,
};

fn saas_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 76.0;
    st.letter_spacing = -2.0;
    st.fill = Fill::Solid([248, 250, 252, 255]);
    st.stroke = None;
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let raw_words: Vec<&str> = s.text.split_whitespace().collect();
    if raw_words.is_empty() {
        return;
    }

    let accent = s.style.color("accent_color", [99, 102, 241, 255]);
    let max_blur = s.style.f("max_blur", 26.0) * s.scale;
    let spread = s.style.f("spread", 0.52);
    let card_mode = s.style.choice("card_mode", "With Card");
    let card_col = s.style.color("card_color", [255, 255, 255, 36]);

    let mut clean_words = Vec::with_capacity(raw_words.len());
    let mut emph = Vec::with_capacity(raw_words.len());
    for (i, w) in raw_words.iter().enumerate() {
        let t = w.trim();
        let (c, star) = if t.len() >= 2 && t.starts_with('*') && t.ends_with('*') {
            (&t[1..t.len() - 1], true)
        } else {
            (t, false)
        };
        clean_words.push(c);
        emph.push(star || s.word_is_emphasized(i));
    }
    if !emph.iter().any(|&f| f) && !emph.is_empty() {
        let last = emph.len() - 1;
        emph[last] = true;
    }

    let clean_text = clean_words.join(" ");
    let lay = s.layout_for(&clean_text);
    let b = lay.bounds;
    if b.w() < 1.0 {
        return;
    }

    // Optional frosted translucent card behind the lockup (like v11 / v22)
    if card_mode == "With Card" {
        let ce = out_cubic(clamp01(s.p * 1.6));
        let ca = clamp01(s.p * 2.2);
        let pad_x = 42.0 * s.scale;
        let pad_y = 26.0 * s.scale;
        let rad = 24.0 * s.scale;
        let sc = 0.94 + 0.06 * ce;
        let hw = (b.w() * 0.5 + pad_x) * sc;
        let hh = (b.h() * 0.5 + pad_y) * sc;
        let (x0, x1) = (b.cx() - hw, b.cx() + hw);
        let (y0, y1) = (b.cy() - hh, b.cy() + hh);
        s.fill_rounded_rect(x0, y0, x1, y1, rad, card_col, ca);
        s.stroke_rounded_rect(x0, y0, x1, y1, rad, [255, 255, 255, 92], (1.6 * s.scale).max(1.0), ca);
    }

    let n = lay.words.len().max(1) as f32;
    for g in &lay.glyphs {
        let fallback = spread_local(s.p, g.word as f32, n, spread);
        let wp = s.word_progress(g.word, fallback);
        if wp <= 0.001 {
            continue;
        }
        let e = out_cubic(wp);
        let alpha = clamp01(wp * 1.9);
        let blur = (1.0 - e) * max_blur;
        let scale = 0.95 + 0.05 * e;
        let is_e = emph.get(g.word).copied().unwrap_or(false);
        let fill = if is_e {
            Fill::Solid(accent)
        } else {
            s.style.fill.clone()
        };
        s.draw_glyph(
            g,
            &GlyphXf {
                sx: scale,
                sy: scale,
                alpha,
                blur,
                fill: Some(fill),
                shadow: false,
                ..Default::default()
            },
        );
    }
}
