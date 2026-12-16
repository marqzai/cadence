use super::TemplateDef;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "typewriter",
    name: "Typewriter",
    description: "Letters appear one by one with a blinking cursor.",
    sample_text: "Typewriter in action",
    params: || {
        vec![
            ParamSpec::boolean("cursor", "Cursor", true),
            ParamSpec::float(
                "cursor_blink",
                "Cursor blink (Hz; 0 = steady)",
                0.0,
                5.0,
                2.0,
            ),
        ]
    },
    defaults: None,
    render: render,
};

fn render(s: &mut Scene) {
    let n = s.layout.vis_count;
    let glyphs = s.layout.glyphs.clone();
    let mut shown = 0usize;
    let mut last_shown_glyph: Option<usize> = None;
    if s.has_word_timings() {
        for (idx, g) in glyphs.iter().enumerate() {
            if !g.is_space && s.glyph_progress(g, 0.0) > 0.0 {
                s.draw_glyph(g, &GlyphXf::default());
                shown += 1;
                last_shown_glyph = Some(idx);
            }
        }
    } else {
        shown = ((s.p * (n as f32 + 0.999)) as usize).min(n);
        for (idx, g) in glyphs.iter().enumerate() {
            if !g.is_space && g.vis < shown {
                s.draw_glyph(g, &GlyphXf::default());
                if g.vis == shown - 1 {
                    last_shown_glyph = Some(idx);
                }
            }
        }
    }
    if !s.style.b("cursor", true) || n == 0 {
        return;
    }
    let typing = if s.has_word_timings() { shown < n } else { s.p < 1.0 };
    let blink = s.style.f("cursor_blink", 2.0).max(0.0);
    let on = typing || blink == 0.0 || (s.time * blink).fract() < 0.5;
    if !on {
        return;
    }
    let size = s.size();
    let (x, base) = if shown == 0 {
        let g = glyphs.iter().find(|g| !g.is_space).unwrap_or(&glyphs[0]);
        (g.x, g.y)
    } else if let Some(idx) = last_shown_glyph {
        let g = &glyphs[idx];
        (g.x + g.adv, g.y)
    } else {
        let g = glyphs
            .iter()
            .filter(|g| !g.is_space && g.vis == shown - 1)
            .max_by(|a, b| (a.x + a.adv).total_cmp(&(b.x + b.adv)))
            .unwrap_or(&glyphs[0]);
        (g.x + g.adv, g.y)
    };
    let c = s.style.fill.first_color();
    let w = (size * 0.07).max(2.0);
    s.fill_rect(
        x + size * 0.04,
        base - size * 0.78,
        x + size * 0.04 + w,
        base + size * 0.16,
        c,
        1.0,
    );
}

#[cfg(test)]
mod tests {
    use crate::{render::render_frame, templates};

    #[test]
    fn typewriter_blink_rate_can_be_disabled() {
        let def = templates::find("typewriter").unwrap();
        let mut style = def.default_style();
        style.out_frac = 0.0;
        style.in_frac = 0.1;
        style
            .params
            .insert("cursor_blink".into(), crate::style::ParamValue::Float(0.0));
        let first = render_frame(def, "Hello", &style, 320, 180, 1.0, 4.0);
        let second = render_frame(def, "Hello", &style, 320, 180, 1.25, 4.0);
        assert_eq!(first.data(), second.data());
        style
            .params
            .insert("cursor_blink".into(), crate::style::ParamValue::Float(2.0));
        let blinking = render_frame(def, "Hello", &style, 320, 180, 1.25, 4.0);
        assert_ne!(first.data(), blinking.data());
    }
}
