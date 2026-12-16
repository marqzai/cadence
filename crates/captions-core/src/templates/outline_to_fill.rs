use super::{no_shadow, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "outline_to_fill",
    name: "Outline to Fill",
    description: "The outline draws in and then fills with color.",
    sample_text: "Outline to fill",
    params: || {
        vec![ParamSpec::float(
            "outline_width",
            "Outline width",
            1.0,
            12.0,
            3.0,
        )]
    },
    defaults: Some(no_shadow),
    render: render,
};

fn render(s: &mut Scene) {
    let w = s.style.f("outline_width", 3.0);
    let color = s.style.fill.first_color();
    let prog = out_cubic(seg(s.p, 0.0, 0.5));
    let fa = out_cubic(seg(s.p, 0.45, 0.95));
    let glyphs = s.layout.glyphs.clone();
    for g in &glyphs {
        let xf = GlyphXf {
            fill_alpha: fa,
            ..Default::default()
        };
        s.stroke_glyph_progress(g, &xf, prog, w, color, 1.0);
        s.draw_glyph(g, &xf);
    }
}
