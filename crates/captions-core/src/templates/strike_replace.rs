use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "strike_replace",
    name: "Strike & Replace",
    description: "Use `old|new`: the old text is struck through and replaced.",
    sample_text: "Old idea|New idea",
    params: || {
        vec![ParamSpec::color(
            "strike_color",
            "Strike color",
            [255, 70, 70, 255],
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let (old, new) = match s.text.split_once('|') {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (s.text.to_string(), s.text.to_string()),
    };
    let lo = s.layout_for(&old);
    let ln = s.layout_for(&new);
    let size = s.size();
    let strike = s.style.color("strike_color", [255, 70, 70, 255]);
    let p = s.p;
    let a_in = out_cubic(seg(p, 0.0, 0.12));
    let sp = in_out_cubic(seg(p, 0.2, 0.5));
    let exit = in_expo(seg(p, 0.55, 0.72));
    let enter = out_back(seg(p, 0.6, 0.92));
    let old_alpha = a_in * (1.0 - exit);
    let dy_old = -exit * size * 0.6;
    for g in &lo.glyphs {
        s.draw_glyph(g, &GlyphXf::at(0.0, dy_old, old_alpha));
    }
    if sp > 0.0 && old_alpha > 0.0 {
        for l in &lo.lines {
            let y = l.baseline - lo.font.cap_height * size * 0.5 + dy_old;
            let x0 = l.x0 - size * 0.1;
            let x1 = x0 + (l.x1 - l.x0 + size * 0.2) * sp;
            s.stroke_points(
                &[(x0, y), (x1, y)],
                strike,
                (size * 0.07).max(2.0),
                old_alpha,
            );
        }
    }
    if p >= 0.6 {
        let a = clamp01(seg(p, 0.6, 0.75));
        for g in &ln.glyphs {
            s.draw_glyph(g, &GlyphXf::at(0.0, (1.0 - enter) * size * 0.7, a));
        }
    }
}
