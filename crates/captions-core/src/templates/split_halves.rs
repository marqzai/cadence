use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "split_halves",
    name: "Split Halves",
    description: "Top and bottom halves slide in and meet in the center.",
    sample_text: "Split in half",
    params: || {
        vec![ParamSpec::float(
            "offset",
            "Distance (×size)",
            0.5,
            8.0,
            3.0,
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let e = out_expo(s.p);
    let b = s.layout.bounds;
    let size = s.size();
    let dist = s.style.f("offset", 3.0) * size * (1.0 - e);
    let big = b.w() / 2.0 + size * 4.0;
    let mid = b.cy();
    let alpha = clamp01(s.p * 3.0);
    s.set_clip(Some((-big, b.y0 - size, big, mid)));
    s.draw_all(&GlyphXf::at(-dist, 0.0, alpha));
    s.set_clip(Some((-big, mid, big, b.y1 + size)));
    s.draw_all(&GlyphXf::at(dist, 0.0, alpha));
    s.set_clip(None);
    let line_a = (1.0 - e) * 0.9;
    if line_a > 0.01 {
        let half = (b.w() / 2.0 + size * 0.5) * (0.3 + 0.7 * e);
        s.fill_rect(
            -half,
            mid - 1.5 * s.scale,
            half,
            mid + 1.5 * s.scale,
            [255, 255, 255, 255],
            line_a,
        );
    }
}
