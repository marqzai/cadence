use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "word_stagger",
    name: "Word Stagger",
    description: "Words cascade in with a smooth fade and rise.",
    sample_text: "Words arrive one by one",
    params: || {
        vec![
            ParamSpec::float("stagger", "Stagger", 0.0, 0.9, 0.6),
            ParamSpec::float("rise", "Rise (×size)", 0.0, 2.0, 0.5),
        ]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let n = s.layout.words.len() as f32;
    let spread = s.style.f("stagger", 0.6);
    let rise = s.style.f("rise", 0.5) * s.size();
    let p = s.p;
    let glyphs = s.layout.glyphs.clone();
    for g in &glyphs {
        if g.is_space {
            continue;
        }
        let raw = s.word_progress(g.word, spread_local(p, g.word as f32, n, spread));
        let l = out_cubic(raw);
        s.draw_glyph(g, &GlyphXf::at(0.0, (1.0 - l) * rise, clamp01(l * 1.5)));
    }
}
