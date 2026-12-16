use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "wave",
    name: "Wave",
    description: "Letters ripple continuously in a wave.",
    sample_text: "Ride the wave",
    params: || {
        vec![
            ParamSpec::float("amplitude", "Amplitude (×size)", 0.0, 0.6, 0.12),
            ParamSpec::float("wavelength", "Wavelength", 1.0, 15.0, 5.0),
            ParamSpec::float("frequency", "Frequency (Hz)", 0.1, 4.0, 1.2),
        ]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let size = s.size();
    let amp = s.style.f("amplitude", 0.12) * size;
    let wl = (s.style.f("wavelength", 5.0) * size).max(1.0);
    let freq = s.style.f("frequency", 1.2);
    let time = s.time;
    let e = out_cubic(clamp01(s.p * 2.0));
    s.draw_each(|g| {
        let ph = std::f32::consts::TAU * (time * freq - g.cx / wl);
        Some(GlyphXf::at(0.0, ph.sin() * amp * e, e))
    });
}
