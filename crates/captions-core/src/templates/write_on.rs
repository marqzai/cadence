use super::{no_shadow, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "write_on",
    name: "Write On",
    description: "A stroke traces the letter outlines and then fills them in.",
    sample_text: "Written by hand",
    params: || {
        vec![ParamSpec::float(
            "stroke_width",
            "Stroke width",
            1.0,
            16.0,
            4.0,
        )]
    },
    defaults: Some(no_shadow),
    render: render,
};

fn render(s: &mut Scene) {
    let w = s.style.f("stroke_width", 4.0);
    let color = s.style.fill.first_color();
    let n = s.layout.vis_count as f32;
    let q = seg(s.p, 0.0, 0.75) * (n + 2.0);
    let fa = out_cubic(seg(s.p, 0.6, 1.0));
    let glyphs = s.layout.glyphs.clone();
    for g in &glyphs {
        if g.is_space {
            continue;
        }
        let lp = clamp01((q - g.vis as f32) / 2.0);
        let xf = GlyphXf {
            fill_alpha: fa,
            ..Default::default()
        };
        s.stroke_glyph_progress(g, &xf, in_out_cubic(lp), w, color, 1.0 - 0.8 * fa);
        s.draw_glyph(g, &xf);
    }
}
