use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, StrokeStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "karaoke_pop",
    name: "Karaoke Pop Viral",
    description: "Instant pill highlight and punch on the spoken word in real time.",
    sample_text: "Speak right on beat",
    params: || {
        vec![
            ParamSpec::color("pill_color", "Pill color", [255, 55, 95, 255]),
            ParamSpec::color("active_color", "Active text color", [255, 255, 255, 255]),
            ParamSpec::float("pop_scale", "Pop scale", 1.0, 1.35, 1.14),
            ParamSpec::float("upcoming_alpha", "Upcoming opacity", 0.15, 1.0, 0.52),
        ]
    },
    defaults: Some(karaoke_defaults),
    render: render,
};

fn karaoke_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 96.0;
    st.fill = Fill::Solid([245, 247, 252, 255]);
    st.stroke = Some(StrokeStyle { color: [10, 12, 18, 230], width: 5.0, origin: Default::default() });
}

fn render(s: &mut Scene) {
    let pill_color = s.style.color("pill_color", [255, 55, 95, 255]);
    let active_color = s.style.color("active_color", [255, 255, 255, 255]);
    let pop_scale = s.style.f("pop_scale", 1.14);
    let upcoming_alpha = s.style.f("upcoming_alpha", 0.52);

    let size = s.size();
    let words = s.layout.words.clone();
    let lines = s.layout.lines.clone();
    let glyphs = s.layout.glyphs.clone();
    let n = words.len();
    if n == 0 {
        return;
    }

    // 1. Draw rounded pill behind the currently spoken word (exact timecode lock)
    let pad_x = size * 0.22;
    let pad_y = size * 0.14;
    for (k, w) in words.iter().enumerate() {
        let active = s.word_active(k, n);
        if active <= 0.01 {
            continue;
        }
        let l = &lines[w.line];
        let cx = (w.x0 + w.x1) * 0.5;
        let cy = l.baseline - size * 0.32;
        let hw = ((w.x1 - w.x0) * 0.5 + pad_x) * lerp(0.92, pop_scale, out_back(active));
        let hh = (size * 0.52 + pad_y) * lerp(0.92, pop_scale, out_back(active));
        let rad = (hh * 0.65).max(8.0);
        s.fill_rounded_rect(cx - hw, cy - hh, cx + hw, cy + hh, rad, pill_color, active * 0.95);
    }

    // 2. Draw glyphs with active bounce + spoken/upcoming contrast
    for g in &glyphs {
        if g.is_space {
            continue;
        }
        let active = s.word_active(g.word, n);
        let prog = s.word_progress(g.word, clamp01(s.p * n as f32 - g.word as f32));
        let emp = s.word_is_emphasized(g.word);

        let alpha = if active > 0.01 || prog >= 0.99 {
            1.0
        } else if prog > 0.0 {
            lerp(upcoming_alpha, 1.0, prog)
        } else {
            upcoming_alpha
        };

        let sc = if active > 0.01 {
            lerp(1.0, pop_scale, out_back(active))
        } else if emp {
            1.06
        } else {
            1.0
        };

        let mut xf = GlyphXf::at(0.0, -active * size * 0.04, alpha);
        xf.sx = sc;
        xf.sy = sc;
        if active > 0.01 {
            xf.fill = Some(Fill::Solid(active_color));
        } else if emp {
            xf.fill = Some(Fill::Solid(pill_color));
        }
        s.draw_glyph(g, &xf);
    }
}
