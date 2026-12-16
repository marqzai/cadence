use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "letter_bounce",
    name: "Letter Bounce",
    description: "Letters drop in and bounce in a cascade.",
    sample_text: "Bounce bounce",
    params: || {
        vec![
            ParamSpec::float("height", "Height (×size)", 0.2, 3.0, 1.1),
            ParamSpec::float("stagger", "Stagger", 0.0, 0.9, 0.6),
        ]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let n = s.layout.vis_count as f32;
    let height = s.style.f("height", 1.1) * s.size();
    let spread = s.style.f("stagger", 0.6);
    let p = s.p;
    let glyphs = s.layout.glyphs.clone();
    for g in &glyphs {
        if g.is_space {
            continue;
        }
        let l = s.glyph_progress(g, spread_local(p, g.vis as f32, n, spread));
        s.draw_glyph(
            g,
            &GlyphXf::at(0.0, -(1.0 - out_bounce(l)) * height, clamp01(l * 6.0)),
        );
    }
}
