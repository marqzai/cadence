use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "box_flick",
    name: "Box Flick with Text",
    description: "A colored box sweeps in, reveals the text, and flicks away.",
    sample_text: "Box flick",
    params: || {
        vec![ParamSpec::color(
            "box_color",
            "Box color",
            [255, 59, 106, 255],
        )]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let b = s.layout.bounds;
    let size = s.size();
    let padx = size * 0.22;
    let pady = size * 0.06;
    let (x0, x1, y0, y1) = (
        b.x0 - padx,
        b.x1 + padx,
        b.y0 + pady * 0.0,
        b.y1 - pady * 0.0,
    );
    let e1 = out_expo(seg(s.p, 0.0, 0.35));
    let e2 = in_out_cubic(seg(s.p, 0.35, 0.72));
    let color = s.style.color("box_color", [255, 59, 106, 255]);
    let br = lerp(x0, x1, e1);
    let bl = lerp(x0, x1, e2);
    if e2 < 1.0 {
        s.fill_rect(bl, y0, br, y1, color, 1.0);
    }
    if s.p < 0.35 {
        s.set_clip(Some((x0, y0 - size, br, y1 + size)));
    }
    s.draw_all(&GlyphXf::default());
    s.set_clip(None);
}
