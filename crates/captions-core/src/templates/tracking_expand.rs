use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "tracking_expand",
    name: "Tracking Expand",
    description: "Letter spacing expands smoothly with a fade-in.",
    sample_text: "Expanding space",
    params: || {
        vec![ParamSpec::float(
            "start_tracking",
            "Initial tracking",
            -0.9,
            2.0,
            -0.45,
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let start = s.style.f("start_tracking", -0.45);
    let e = out_expo(s.p);
    let alpha = out_cubic(clamp01(s.p * 1.6));
    let lines = s.layout.lines.clone();
    s.draw_each(|g| {
        let lc = (lines[g.line].x0 + lines[g.line].x1) / 2.0;
        let k = start * (1.0 - e);
        Some(GlyphXf::at((g.cx - lc) * k, 0.0, alpha))
    });
}
