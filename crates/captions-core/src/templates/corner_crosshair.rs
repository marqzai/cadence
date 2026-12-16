use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "corner_crosshair",
    name: "Highlighter + Crosshairs",
    description: "Lime highlighter strip sweeping behind the text, framed by 4 corner registration crosshairs (+).",
    sample_text: "AI does the work",
    params: || {
        vec![
            ParamSpec::color("highlight_color", "Highlighter color", [229, 243, 60, 255]),
            ParamSpec::color("crosshair_color", "Crosshair color", [235, 242, 248, 235]),
            ParamSpec::float("crosshair_size", "Crosshair size", 6.0, 24.0, 12.0),
            ParamSpec::float("pad_x", "Horizontal padding", 10.0, 48.0, 24.0),
            ParamSpec::float("pad_y", "Vertical padding", 6.0, 32.0, 14.0),
        ]
    },
    defaults: Some(crosshair_defaults),
    render,
};

fn crosshair_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 64.0;
    st.letter_spacing = -1.0;
    st.fill = Fill::Solid([20, 22, 26, 255]);
    st.stroke = None;
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let b = s.layout.bounds;
    if b.w() < 1.0 {
        return;
    }

    let hl_col = s.style.color("highlight_color", [229, 243, 60, 255]);
    let ch_col = s.style.color("crosshair_color", [235, 242, 248, 235]);
    let ch_sz = s.style.f("crosshair_size", 12.0) * s.scale;
    let pad_x = s.style.f("pad_x", 24.0) * s.scale;
    let pad_y = s.style.f("pad_y", 14.0) * s.scale;

    let sweep = out_cubic(clamp01(s.p * 1.45));
    let ch_e = out_back(clamp01((s.p - 0.12) / 0.65));
    let alpha = clamp01(s.p * 3.5);

    let x0 = b.x0 - pad_x;
    let y0 = b.y0 - pad_y;
    let x1 = b.x1 + pad_x;
    let y1 = b.y1 + pad_y;

    // Sweeping highlighter strip left-to-right
    let cur_x1 = x0 + (x1 - x0) * sweep;
    s.fill_rounded_rect(x0, y0, cur_x1, y1, 4.0 * s.scale, hl_col, 0.96 * alpha);

    // Subtle hairline frame
    let stroke_w = (1.5 * s.scale).max(1.0);
    s.stroke_rounded_rect(
        x0 - 8.0 * s.scale,
        y0 - 8.0 * s.scale,
        x1 + 8.0 * s.scale,
        y1 + 8.0 * s.scale,
        0.0,
        ch_col,
        stroke_w * 0.65,
        0.22 * ch_e,
    );

    // 4 precision '+' registration crosshairs at the outer corners
    let arm = ch_sz * 0.5 * ch_e;
    let off = 8.0 * s.scale;
    let ch_w = (2.2 * s.scale).max(1.4);
    for (cx, cy) in [(x0 - off, y0 - off), (x1 + off, y0 - off), (x0 - off, y1 + off), (x1 + off, y1 + off)] {
        s.stroke_points(&[(cx - arm, cy), (cx + arm, cy)], ch_col, ch_w, 0.92 * ch_e);
        s.stroke_points(&[(cx, cy - arm), (cx, cy + arm)], ch_col, ch_w, 0.92 * ch_e);
    }

    // Crisp text clipped gently to sweep or faded in
    let text_alpha = clamp01((s.p - 0.08) / 0.45);
    s.draw_all(&GlyphXf {
        alpha: text_alpha,
        shadow: false,
        ..Default::default()
    });
}
