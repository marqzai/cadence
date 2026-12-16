use super::{no_shadow, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;
use crate::style::{Color, Fill};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "extrude_3d",
    name: "3D Extrude",
    description: "Stacked layers give the text 3D depth.",
    sample_text: "Extrude 3D",
    params: || {
        vec![
            ParamSpec::color("extrude_color", "Extrude color", [255, 59, 106, 255]),
            ParamSpec::float("depth", "Depth (×size)", 0.05, 1.0, 0.45),
        ]
    },
    defaults: Some(no_shadow),
    render: render,
};

fn mix(a: Color, b: Color, t: f32) -> Color {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), a[3]]
}

fn render(s: &mut Scene) {
    let size = s.size();
    let col = s.style.color("extrude_color", [255, 59, 106, 255]);
    let depth = s.style.f("depth", 0.45) * size;
    let layers = 18;
    let e = out_back(clamp01(s.p));
    let sway = (s.time * 1.4).sin() * 12.0;
    let ang = (-40.0f32 + sway).to_radians();
    let dir = (ang.cos().abs(), -ang.sin().abs());
    let alpha = clamp01(s.p * 5.0);
    let total = depth * e.max(0.0);
    for i in (1..=layers).rev() {
        let k = i as f32 / layers as f32;
        let c = mix(col, [0, 0, 0, 255], 0.55 * k);
        let xf = GlyphXf {
            dx: dir.0 * total * k,
            dy: dir.1 * total * k,
            alpha,
            fill: Some(Fill::Solid(c)),
            shadow: false,
            ..Default::default()
        };
        s.draw_all(&xf);
    }
    s.draw_all(&GlyphXf {
        dy: -(1.0 - clamp01(e)) * size * 0.2,
        alpha,
        shadow: false,
        ..Default::default()
    });
}
