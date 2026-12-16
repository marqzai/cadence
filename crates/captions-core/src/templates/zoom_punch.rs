use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "zoom_punch",
    name: "Zoom Punch",
    description: "Oversized punch-in scale with impact shake.",
    sample_text: "PUNCH!",
    params: || {
        vec![
            ParamSpec::float("punch", "Initial scale", 1.2, 5.0, 2.4),
            ParamSpec::float("shake", "Shake", 0.0, 3.0, 1.0),
        ]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let punch = s.style.f("punch", 2.4);
    let shake = s.style.f("shake", 1.0);
    let e = out_expo(s.p);
    let dip = 0.05 * (std::f32::consts::PI * seg(s.p, 0.3, 0.75)).sin();
    s.block.scale = 1.0 + (punch - 1.0) * (1.0 - e) - dip;
    let frame = (s.time * 30.0) as u32;
    let amp = shake * 0.05 * s.size() * (1.0 - s.p).powi(2);
    let seed = s.style.seed;
    s.block.dx = (hash01(seed, frame, 1) - 0.5) * 2.0 * amp;
    s.block.dy = (hash01(seed, frame, 2) - 0.5) * 2.0 * amp;
    let alpha = clamp01(s.p * 6.0);
    s.draw_all(&GlyphXf::at(0.0, 0.0, alpha));
}
