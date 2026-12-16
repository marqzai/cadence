use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "letter_flip",
    name: "Letter Flip",
    description: "Letters flip around the horizontal axis in a cascade.",
    sample_text: "Flip it",
    params: || vec![ParamSpec::float("stagger", "Stagger", 0.0, 0.9, 0.6)],
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let n = s.layout.vis_count as f32;
    let spread = s.style.f("stagger", 0.6);
    let p = s.p;
    let glyphs = s.layout.glyphs.clone();
    for g in &glyphs {
        if g.is_space {
            continue;
        }
        let raw = s.glyph_progress(g, spread_local(p, g.vis as f32, n, spread));
        let l = in_out_cubic(raw);
        let angle = (1.0 - l) * std::f32::consts::PI;
        let sy = angle.cos();
        let mut xf = GlyphXf::at(0.0, 0.0, clamp01(l * 4.0));
        xf.sy = if sy.abs() < 0.02 { 0.02 } else { sy };
        s.draw_glyph(g, &xf);
    }
}
