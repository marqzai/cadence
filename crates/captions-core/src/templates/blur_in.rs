use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "blur_in",
    name: "Blur In",
    description: "Blurred text sharpens into focus.",
    sample_text: "Come into focus",
    params: || {
        vec![ParamSpec::float(
            "blur_radius",
            "Blur",
            0.0,
            120.0,
            40.0,
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let e = out_cubic(s.p);
    let blur = (1.0 - e) * s.style.f("blur_radius", 40.0) * s.scale;
    let alpha = clamp01(s.p * 1.6);
    s.layer(
        LayerOpts {
            blur,
            alpha,
            ..Default::default()
        },
        |s| {
            s.block.scale = lerp(1.08, 1.0, e);
            s.draw_all(&GlyphXf::default());
        },
    );
}
