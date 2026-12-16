use super::TemplateDef;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "spotlight_sweep",
    name: "Spotlight Sweep",
    description: "A swinging light beam sweeps across the title, revealing metallic lettering with an optional glowing kicker bar.",
    sample_text: "Get ready for the\nBLACKOUT",
    params: || {
        vec![
            ParamSpec::color("kicker_color", "Kicker bar color", [225, 29, 46, 255]),
            ParamSpec::float("beam_width", "Beam width", 0.25, 1.2, 0.52),
            ParamSpec::float("ambient", "Shadow visibility", 0.0, 0.35, 0.08),
            ParamSpec::float("cycles", "Sweep cycles", 0.5, 3.0, 1.0),
        ]
    },
    defaults: Some(spotlight_defaults),
    render,
};

fn spotlight_defaults(st: &mut Style) {
    st.font_family = "BebasNeue".into();
    st.bold = true;
    st.size = 152.0;
    st.letter_spacing = 4.0;
    st.fill = Fill::Gradient {
        stops: vec![[250, 250, 252, 255], [160, 166, 178, 255]],
        angle_deg: 90.0,
    };
    st.stroke = None;
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let kicker_col = s.style.color("kicker_color", [225, 29, 46, 255]);
    let beam_w = s.style.f("beam_width", 0.52);
    let ambient = s.style.f("ambient", 0.08);
    let cycles = s.style.f("cycles", 1.0);

    // If user entered 2+ lines, line 1 is the glowing kicker bar and the rest is the hero title.
    let mut raw_lines: Vec<&str> = s.text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    if raw_lines.is_empty() {
        return;
    }

    let (kicker, hero) = if raw_lines.len() >= 2 {
        let k = raw_lines.remove(0);
        (Some(k), raw_lines.join("\n"))
    } else {
        (None, raw_lines[0].to_string())
    };

    let hero_lay = s.layout_for(&hero);
    let hb = hero_lay.bounds;

    // Render hero + kicker onto a dedicated layer, then apply the swinging radial spotlight mask.
    s.layer(LayerOpts::default(), |s| {
        if let Some(k_text) = kicker {
            let mut k_st = s.style.clone();
            k_st.font_family = "Poppins".into();
            k_st.bold = false;
            k_st.size = (s.style.size * 0.24).clamp(24.0, 56.0);
            k_st.letter_spacing = 0.0;
            k_st.fill = Fill::Solid([255, 255, 255, 255]);
            let k_lay = s.layout_with_style(k_text, &k_st);
            let kb = k_lay.bounds;
            let gap = 18.0 * s.scale;
            let k_dy = hb.y0 - gap - kb.y1;
            let pad_x = 18.0 * s.scale;
            let pad_y = 7.0 * s.scale;

            // Soft red glow behind kicker bar
            s.layer(
                LayerOpts {
                    blur: 22.0 * s.scale,
                    alpha: 0.85,
                    ..Default::default()
                },
                |s| {
                    s.fill_rounded_rect(
                        kb.x0 - pad_x,
                        kb.y0 + k_dy - pad_y,
                        kb.x1 + pad_x,
                        kb.y1 + k_dy + pad_y,
                        8.0 * s.scale,
                        kicker_col,
                        1.0,
                    );
                },
            );
            s.fill_rounded_rect(
                kb.x0 - pad_x,
                kb.y0 + k_dy - pad_y,
                kb.x1 + pad_x,
                kb.y1 + k_dy + pad_y,
                6.0 * s.scale,
                kicker_col,
                0.96,
            );
            for g in &k_lay.glyphs {
                s.draw_glyph_direct(
                    g,
                    &GlyphXf {
                        dy: k_dy,
                        fill: Some(Fill::Solid([255, 255, 255, 255])),
                        shadow: false,
                        ..Default::default()
                    },
                );
            }
        }

        for g in &hero_lay.glyphs {
            s.draw_glyph(g, &GlyphXf { shadow: false, ..Default::default() });
        }

        // Pendulum sweep from right -> left -> right smoothly across the text width
        let norm_t = (s.t / s.dur.max(0.2)).clamp(0.0, 1.0);
        let phase = (norm_t * cycles * std::f32::consts::TAU).cos();
        let half_span = (hb.w() * 0.56).max(120.0 * s.scale);
        let beam_cx = hb.cx() + phase * half_span;
        let beam_cy = hb.cy() - hb.h() * 0.25 + phase.abs() * 14.0 * s.scale;

        let outer_r = (hb.w().max(260.0 * s.scale)) * beam_w;
        let inner_r = outer_r * 0.28;
        s.apply_spotlight_mask(beam_cx, beam_cy, inner_r, outer_r, ambient);
    });
}
