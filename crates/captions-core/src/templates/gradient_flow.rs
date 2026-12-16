use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;
use crate::style::{Fill, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "gradient_flow",
    name: "Gradient Flow",
    description: "An animated gradient flows across the text.",
    sample_text: "Gradient flow",
    params: || {
        vec![
            ParamSpec::color("color1", "Color 1", [255, 77, 141, 255]),
            ParamSpec::color("color2", "Color 2", [122, 92, 255, 255]),
            ParamSpec::color("color3", "Color 3", [0, 212, 255, 255]),
            ParamSpec::float("flow_speed", "Flow speed", 0.0, 3.0, 0.6),
            ParamSpec::float("angle", "Angle", -90.0, 90.0, 15.0),
        ]
    },
    defaults: Some(default_gradient_style),
    render: render,
};

fn default_gradient_style(st: &mut Style) {
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let c1 = s.style.color("color1", [255, 77, 141, 255]);
    let c2 = s.style.color("color2", [122, 92, 255, 255]);
    let c3 = s.style.color("color3", [0, 212, 255, 255]);
    let flow = s.style.f("flow_speed", 0.6);
    s.fill_override = Some(Fill::Gradient {
        stops: vec![c1, c2, c3, c1],
        angle_deg: s.style.f("angle", 15.0),
    });
    s.fill_phase = s.time * flow * 0.5;
    let e = out_cubic(clamp01(s.p * 1.5));
    let rise = (1.0 - e) * 0.25 * s.size();
    s.draw_all(&GlyphXf::at(0.0, rise, e));
}
