use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "squiggle_underline",
    name: "Squiggle Underline",
    description: "A wavy underline draws smoothly beneath the text.",
    sample_text: "Underline me",
    params: || {
        vec![
            ParamSpec::color("underline_color", "Underline color", [255, 200, 0, 255]),
            ParamSpec::float("amplitude", "Amplitude", 0.01, 0.2, 0.07),
            ParamSpec::float("wavelength", "Wavelength", 0.1, 2.0, 0.55),
        ]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let size = s.size();
    let e = out_cubic(seg(s.p, 0.0, 0.5));
    s.draw_all(&GlyphXf::at(0.0, (1.0 - e) * 0.25 * size, e));
    let color = s.style.color("underline_color", [255, 200, 0, 255]);
    let amp = s.style.f("amplitude", 0.07) * size;
    let wl = (s.style.f("wavelength", 0.55) * size).max(4.0);
    let up = in_out_cubic(seg(s.p, 0.3, 1.0));
    let lines = s.layout.lines.clone();
    for l in &lines {
        let y0 = l.baseline + size * 0.2;
        let x_end = l.x0 + (l.x1 - l.x0) * up;
        let mut pts = Vec::new();
        let mut x = l.x0;
        while x < x_end {
            pts.push((
                x,
                y0 + (std::f32::consts::TAU * (x - l.x0) / wl).sin() * amp,
            ));
            x += 2.0 * s.scale.max(0.5);
        }
        pts.push((
            x_end,
            y0 + (std::f32::consts::TAU * (x_end - l.x0) / wl).sin() * amp,
        ));
        s.stroke_points(&pts, color, (size * 0.065).max(2.0), e);
    }
}
