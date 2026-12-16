use super::{slide, slide_params, TemplateDef};
use crate::scene::Scene;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "slide_right_blur",
    name: "Slide To Right with Blur Reveal",
    description: "Slides right while sharpening into focus.",
    sample_text: "Slide to right",
    params: slide_params,
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    slide(s, (-1.0, 0.0))
}
