use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "mask_rise",
    name: "Mask Rise",
    description: "Each line rises smoothly out of a mask.",
    sample_text: "Rise from the mask",
    params: || {
        vec![ParamSpec::float(
            "stagger",
            "Line stagger",
            0.0,
            0.8,
            0.35,
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let lines = s.layout.lines.clone();
    let n = lines.len().max(1) as f32;
    let stagger = s.style.f("stagger", 0.35);
    let size = s.size();
    let wide = s.layout.bounds.w() / 2.0 + size * 2.0;
    let glyphs = s.layout.glyphs.clone();
    for (li, l) in lines.iter().enumerate() {
        let delay = if n > 1.0 {
            li as f32 / (n - 1.0) * stagger
        } else {
            0.0
        };
        let lp = out_expo(clamp01((s.p - delay) / (1.0 - stagger)));
        let lh = l.bottom - l.top;
        s.set_clip(Some((
            -wide,
            l.top - size * 0.05,
            wide,
            l.bottom + size * 0.12,
        )));
        for g in glyphs.iter().filter(|g| g.line == li) {
            s.draw_glyph(g, &GlyphXf::at(0.0, (1.0 - lp) * lh * 1.1, 1.0));
        }
    }
    s.set_clip(None);
}
