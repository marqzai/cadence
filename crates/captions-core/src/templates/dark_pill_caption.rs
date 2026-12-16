use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "dark_pill_caption",
    name: "Dark Pill",
    description: "Compact translucent dark pill caption with dynamic highlight on the spoken word (solid box or active color).",
    sample_text: "PRICING PSYCHOLOGY",
    params: || {
        vec![
            ParamSpec::choice(
                "active_mode",
                "Active word highlight",
                &["Solid Box", "Active Color", "Clean"],
                "Solid Box",
            ),
            ParamSpec::color("accent_color", "Accent color", [255, 107, 0, 255]),
            ParamSpec::color("pill_color", "Pill color", [20, 22, 26, 200]),
            ParamSpec::float("radius", "Corner radius", 4.0, 40.0, 14.0),
        ]
    },
    defaults: Some(pill_defaults),
    render,
};

fn pill_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 64.0;
    st.letter_spacing = 0.0;
    st.fill = Fill::Solid([255, 255, 255, 255]);
    st.stroke = None;
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let b = s.layout.bounds;
    if b.w() < 1.0 {
        return;
    }

    let active_mode = s.style.choice("active_mode", "Solid Box");
    let accent = s.style.color("accent_color", [255, 107, 0, 255]);
    let pill_col = s.style.color("pill_color", [20, 22, 26, 200]);
    let radius = s.style.f("radius", 14.0) * s.scale;

    let e = out_cubic(clamp01(s.p * 2.2));
    let alpha = clamp01(s.p * 3.5);
    s.block.scale = 0.94 + 0.06 * e;

    let pad_x = 24.0 * s.scale;
    let pad_y = 12.0 * s.scale;

    // Outer compact dark rounded pill hugging the phrase
    s.fill_rounded_rect(
        b.x0 - pad_x,
        b.y0 - pad_y,
        b.x1 + pad_x,
        b.y1 + pad_y,
        radius,
        pill_col,
        alpha,
    );

    let total_words = s.layout.words.len().max(1);
    let mut active_word: Option<usize> = None;
    let mut active_strength = 0.0f32;
    for wi in 0..total_words {
        let a = s.word_active(wi, total_words);
        if a > active_strength {
            active_strength = a;
            active_word = Some(wi);
        }
    }

    // If Solid Box mode, draw bright solid pill behind the active word!
    if active_mode == "Solid Box" {
        if let Some(aw) = active_word {
            let mut wx0 = f32::INFINITY;
            let mut wy0 = f32::INFINITY;
            let mut wx1 = f32::NEG_INFINITY;
            let mut wy1 = f32::NEG_INFINITY;
            for g in &s.layout.glyphs {
                if !g.is_space && g.word == aw {
                    wx0 = wx0.min(g.x);
                    wy0 = wy0.min(g.cy - g.size * 0.45);
                    wx1 = wx1.max(g.x + g.shape.advance * g.size);
                    wy1 = wy1.max(g.cy + g.size * 0.45);
                }
            }
            if wx1 > wx0 {
                let wp_x = 10.0 * s.scale;
                let wp_y = 6.0 * s.scale;
                s.fill_rounded_rect(
                    wx0 - wp_x,
                    wy0 - wp_y,
                    wx1 + wp_x,
                    wy1 + wp_y,
                    (radius * 0.72).max(6.0 * s.scale),
                    accent,
                    alpha * active_strength.clamp(0.5, 1.0),
                );
            }
        }
    }

    let glyphs = s.layout.glyphs.clone();
    for g in &glyphs {
        let is_act = active_word == Some(g.word) && active_strength > 0.1;
        let fill = if is_act {
            match active_mode {
                "Solid Box" => Fill::Solid([16, 18, 22, 255]),
                "Active Color" => Fill::Solid(accent),
                _ => s.style.fill.clone(),
            }
        } else {
            s.style.fill.clone()
        };
        s.draw_glyph(
            g,
            &GlyphXf {
                alpha,
                fill: Some(fill),
                shadow: false,
                ..Default::default()
            },
        );
    }
}
