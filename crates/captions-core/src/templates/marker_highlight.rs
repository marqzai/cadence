use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;
use crate::style::{Fill, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "marker_highlight",
    name: "Marker Highlight",
    description: "A highlighter sweeps behind the words.",
    sample_text: "Highlight what matters",
    params: || {
        vec![
            ParamSpec::color("marker_color", "Marker color", [255, 214, 10, 255]),
            ParamSpec::float("marker_alpha", "Opacity", 0.1, 1.0, 0.9),
        ]
    },
    defaults: Some(marker_defaults),
    render: render,
};

fn marker_defaults(st: &mut Style) {
    st.fill = Fill::Solid([20, 20, 20, 255]);
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let color = s.style.color("marker_color", [255, 214, 10, 255]);
    let ma = s.style.f("marker_alpha", 0.9);
    let size = s.size();
    let words = s.layout.words.clone();
    let lines = s.layout.lines.clone();
    let n = words.len() as f32;
    let mp = seg(s.p, 0.1, 0.9);
    let pad = size * 0.12;
    for (k, w) in words.iter().enumerate() {
        let raw = s.word_progress(k, clamp01(mp * n - k as f32));
        let lp = out_cubic(raw);
        if lp <= 0.0 {
            continue;
        }
        let l = &lines[w.line];
        let x0 = w.x0 - pad;
        let x1 = x0 + (w.x1 - w.x0 + pad * 2.0) * lp;
        s.fill_rect(
            x0,
            l.baseline - size * 0.8,
            x1,
            l.baseline + size * 0.2,
            color,
            ma,
        );
    }
    let a = out_cubic(clamp01(s.p * 3.0));
    s.draw_all(&GlyphXf::at(0.0, 0.0, a));
}
