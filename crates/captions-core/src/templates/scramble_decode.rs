use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "scramble_decode",
    name: "Scramble Decode",
    description: "Random characters resolve into the final text.",
    sample_text: "DECODE THE SIGNAL",
    params: || {
        vec![ParamSpec::choice(
            "charset",
            "Character set",
            &["mixed", "upper", "symbols", "binary"],
            "mixed",
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let pool: Vec<char> = match s.style.choice("charset", "mixed") {
        "upper" => "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect(),
        "symbols" => "#$%&@*+=<>/\\|~^?!".chars().collect(),
        "binary" => "01".chars().collect(),
        _ => "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#$%&@"
            .chars()
            .collect(),
    };
    let n = s.layout.vis_count.max(1) as f32;
    let seed = s.style.seed;
    let frame = (s.time * 24.0) as u32;
    let p = s.p;
    let font = s.layout.font.clone();
    let glyphs = s.layout.glyphs.clone();
    let fade = clamp01(p * 12.0);
    let mut last_scrambled = None;
    for g in &glyphs {
        if g.is_space {
            continue;
        }
        let resolved = if s.has_word_timings() {
            s.glyph_progress(g, 0.0) >= 0.85
        } else {
            let resolve = (g.vis as f32 / n) * 0.72 + hash01(seed, g.vis as u32, 0) * 0.2;
            p >= resolve
        };
        if resolved {
            s.draw_glyph(g, &GlyphXf::at(0.0, 0.0, 1.0));
        } else {
            if last_scrambled == Some(g.vis) { continue; }
            last_scrambled = Some(g.vis);
            let c = pool
                [(hash01(seed, g.vis as u32, frame + 1) * pool.len() as f32) as usize % pool.len()];
            let shape = font.glyph(c);
            let mut g2 = g.clone();
            g2.ch = c;
            g2.x = g.cx - shape.advance * g.size / 2.0;
            g2.shape = shape;
            s.draw_glyph(&g2, &GlyphXf::at(0.0, 0.0, 0.55 * fade));
        }
    }
}
