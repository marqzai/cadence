use super::{no_shadow, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::ParamSpec;
use crate::style::{Color, Fill};
use tiny_skia::BlendMode;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "rgb_glitch",
    name: "RGB Glitch",
    description: "Split RGB channels with displaced horizontal slices.",
    sample_text: "GLITCH",
    params: || vec![ParamSpec::float("intensity", "Intensity", 0.2, 3.0, 1.0)],
    defaults: Some(no_shadow),
    render: render,
};

fn render(s: &mut Scene) {
    let size = s.size();
    let seed = s.style.seed;
    let intensity = s.style.f("intensity", 1.0);
    let frame = (s.time * 12.0) as u32;
    let entry = 1.0 - seg(s.p, 0.0, 0.5);
    let chance = lerp(0.1, 0.95, entry);
    let active = hash01(seed, frame, 7) < chance;
    if s.p < 0.12 && hash01(seed, frame, 9) < 0.5 {
        return;
    }
    if !active {
        s.draw_all(&GlyphXf::default());
        return;
    }
    let amt = size * 0.05 * intensity * (0.4 + hash01(seed, frame, 1));
    let chans: [(Color, f32); 3] = [
        ([255, 0, 0, 255], -1.0),
        ([0, 255, 0, 255], 0.0),
        ([0, 0, 255, 255], 1.0),
    ];
    for (i, (col, sgn)) in chans.iter().enumerate() {
        let dy = (hash01(seed, frame, 20 + i as u32) - 0.5) * amt * 0.5;
        let opts = LayerOpts {
            blend: BlendMode::Plus,
            dx: (sgn * amt) as f32 as i32 as f32,
            dy,
            ..Default::default()
        };
        let col = *col;
        s.layer(opts, |s| {
            let xf = GlyphXf {
                fill: Some(Fill::Solid(col)),
                shadow: false,
                ..Default::default()
            };
            s.draw_all(&xf);
        });
    }
    let b = s.layout.bounds;
    for k in 0..3u32 {
        let y = b.y0 + hash01(seed, frame, 40 + k) * b.h();
        let hh = b.h() * (0.04 + 0.12 * hash01(seed, frame, 50 + k));
        let dx = (hash01(seed, frame, 60 + k) - 0.5) * amt * 5.0;
        let tint = if k % 2 == 0 {
            [0, 255, 255, 255]
        } else {
            [255, 0, 255, 255]
        };
        s.set_clip(Some((-(s.w as f32), y, s.w as f32, y + hh)));
        s.draw_all(&GlyphXf {
            dx,
            fill: Some(Fill::Solid(tint)),
            shadow: false,
            ..Default::default()
        });
    }
    s.set_clip(None);
}
