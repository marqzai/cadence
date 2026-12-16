use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, ShadowStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "curved_arc",
    name: "Editorial Arc",
    description: "Elegant circular arc title with tangent per-letter rotation and an optional cinema-style eyebrow pill.",
    sample_text: "EPISODE 10\nTHE PRESENTATION.",
    params: || {
        vec![
            ParamSpec::float("curvature", "Arc curvature", -1.0, 1.0, 0.48),
            ParamSpec::color("pill_border", "Label border color", [245, 245, 248, 220]),
            ParamSpec::float("blur_in", "Entrance blur", 0.0, 32.0, 14.0),
        ]
    },
    defaults: Some(arc_defaults),
    render,
};

fn arc_defaults(st: &mut Style) {
    st.font_family = "PlayfairDisplay".into();
    st.bold = true;
    st.size = 86.0;
    st.letter_spacing = 3.5;
    st.fill = Fill::Solid([248, 246, 240, 255]);
    st.stroke = None;
    st.shadow = Some(ShadowStyle { color: [0, 0, 0, 145], dx: 0.0, dy: 4.0, blur: 0.0, opacity: 1.0 });
}

fn render(s: &mut Scene) {
    let lines: Vec<&str> = s.text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return;
    }
    let (eyebrow, main_text) = if lines.len() >= 2 {
        (Some(lines[0]), lines[1..].join(" "))
    } else {
        (None, lines[0].to_string())
    };

    let curvature = s.style.f("curvature", 0.48);
    let pill_border = s.style.color("pill_border", [245, 245, 248, 220]);
    let blur_in = s.style.f("blur_in", 14.0) * s.scale;

    let e = out_cubic(clamp01(s.p * 1.3));
    let alpha = clamp01(s.p * 2.4);
    let blur = (1.0 - e) * blur_in;

    let lay = s.layout_for(&main_text);
    let b = lay.bounds;
    let span = b.w().max(120.0 * s.scale);
    let mid_x = b.cx();

    // Optional thin-bordered eyebrow pill above the arc (like v19 "LA META / Episode 10")
    if let Some(eye) = eyebrow {
        let mut e_st = s.style.clone();
        e_st.font_family = "Poppins".into();
        e_st.bold = true;
        e_st.size = (s.style.size * 0.28).clamp(20.0, 40.0);
        e_st.letter_spacing = 2.5;
        let e_lay = s.layout_with_style(eye, &e_st);
        let eb = e_lay.bounds;
        let eye_dy = b.y0 - 44.0 * s.scale - eb.y1;
        let px = 18.0 * s.scale;
        let py = 7.0 * s.scale;
        let rad = (eb.h() + py * 2.0) * 0.5;
        s.stroke_rounded_rect(
            eb.x0 - px,
            eb.y0 + eye_dy - py,
            eb.x1 + px,
            eb.y1 + eye_dy + py,
            rad,
            pill_border,
            (1.6 * s.scale).max(1.0),
            alpha * 0.85,
        );
        for g in &e_lay.glyphs {
            s.draw_glyph_direct(
                g,
                &GlyphXf {
                    dy: eye_dy,
                    alpha: alpha * 0.92,
                    blur: blur * 0.5,
                    shadow: false,
                    ..Default::default()
                },
            );
        }
    }

    // Place each glyph along a circular arc whose sagitta scales with `curvature`
    let max_angle = curvature * 0.65 * (0.45 + 0.55 * e);
    for g in &lay.glyphs {
        if g.is_space {
            continue;
        }
        let rel = (g.cx - mid_x) / (span * 0.5);
        let theta = rel * max_angle;
        let (dx, dy) = if max_angle.abs() > 1e-4 {
            let radius = (span * 0.5) / max_angle;
            let arc_x = radius * theta.sin();
            let arc_y = radius * (1.0 - theta.cos());
            (arc_x - (g.cx - mid_x), arc_y)
        } else {
            (0.0, 0.0)
        };
        s.draw_glyph(
            g,
            &GlyphXf {
                dx,
                dy: dy + (1.0 - e) * 18.0 * s.scale,
                rot: theta,
                alpha,
                blur,
                ..Default::default()
            },
        );
    }
}
