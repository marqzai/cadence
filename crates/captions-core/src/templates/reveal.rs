use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "reveal",
    name: "Reveal",
    description: "A directional wipe reveals the text.",
    sample_text: "Reveal the title",
    params: || {
        vec![ParamSpec::choice(
            "direction",
            "Direction",
            &["left", "right", "up", "down"],
            "left",
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let e = in_out_cubic(s.p);
    let b = s.layout.bounds;
    let pad = s.size() * 0.3;
    let (x0, y0, x1, y1) = (b.x0 - pad, b.y0 - pad, b.x1 + pad, b.y1 + pad);
    let dir = s.style.choice("direction", "left").to_string();
    let slide = (1.0 - e) * s.size() * 0.25;
    let (clip, dx, dy) = match dir.as_str() {
        "right" => ((x1 - (x1 - x0) * e, y0, x1, y1), slide, 0.0),
        "up" => ((x0, y1 - (y1 - y0) * e, x1, y1), 0.0, slide),
        "down" => ((x0, y0, x1, y0 + (y1 - y0) * e), 0.0, -slide),
        _ => ((x0, y0, x0 + (x1 - x0) * e, y1), -slide, 0.0),
    };
    s.set_clip(Some(clip));
    s.draw_all(&GlyphXf::at(dx, dy, 1.0));
    s.set_clip(None);
}
