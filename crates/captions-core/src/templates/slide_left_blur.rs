use super::{slide, slide_params, TemplateDef};
use crate::scene::Scene;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "slide_left_blur",
    name: "Slide To Left with Blur Reveal",
    description: "Slides left while sharpening into focus.",
    sample_text: "Slide to left",
    params: slide_params,
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    slide(s, (1.0, 0.0))
}
