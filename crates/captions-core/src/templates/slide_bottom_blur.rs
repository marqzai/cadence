use super::{slide, slide_params, TemplateDef};
use crate::scene::Scene;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "slide_bottom_blur",
    name: "Slide To Bottom with Blur Reveal",
    description: "Slides downward while sharpening into focus.",
    sample_text: "Slide to bottom",
    params: slide_params,
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    slide(s, (0.0, -1.0))
}
