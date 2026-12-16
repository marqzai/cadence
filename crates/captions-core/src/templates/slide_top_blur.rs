use super::{slide, slide_params, TemplateDef};
use crate::scene::Scene;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "slide_top_blur",
    name: "Slide To Top with Blur Reveal",
    description: "Slides upward while sharpening into focus.",
    sample_text: "Slide to top",
    params: slide_params,
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    slide(s, (0.0, 1.0))
}
