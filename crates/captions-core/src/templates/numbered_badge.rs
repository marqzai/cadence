use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "numbered_badge",
    name: "Numbered Badge",
    description: "Dark pill or chapter card with a numbered badge (01, 02...) and automatic [bracket] highlights.",
    sample_text: "01 Authority [hook]",
    params: || {
        vec![
            ParamSpec::float("badge_num", "Number (0 = auto)", 0.0, 99.0, 0.0),
            ParamSpec::choice("badge_style", "Badge style", &["Dark Pill", "Solid Square"], "Dark Pill"),
            ParamSpec::color("accent_color", "Badge color", [245, 166, 35, 255]),
            ParamSpec::color("pill_color", "Background color", [18, 20, 26, 228]),
        ]
    },
    defaults: Some(badge_defaults),
    render,
};

fn badge_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 56.0;
    st.letter_spacing = -0.5;
    st.fill = Fill::Solid([248, 250, 252, 255]);
    st.stroke = None;
    st.shadow = None;
}

fn split_leading_number(text: &str, override_num: i64) -> (String, String) {
    let trimmed = text.trim();
    if override_num > 0 {
        return (format!("{:02}", override_num), trimmed.to_string());
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    if let (Some(first), Some(rest)) = (parts.next(), parts.next()) {
        let clean = first.trim_matches(|c: char| !c.is_ascii_digit());
        if !clean.is_empty() && clean.len() <= 3 {
            return (clean.to_string(), rest.trim().to_string());
        }
    }
    ("01".to_string(), trimmed.to_string())
}

fn render(s: &mut Scene) {
    if s.text.trim().is_empty() {
        return;
    }
    let badge_num = s.style.f("badge_num", 0.0).round() as i64;
    let badge_style = s.style.choice("badge_style", "Dark Pill");
    let accent = s.style.color("accent_color", [245, 166, 35, 255]);
    let pill_bg = s.style.color("pill_color", [18, 20, 26, 228]);

    let (num_str, label_str) = split_leading_number(s.text, badge_num);
    let label_lay = s.layout_for(&label_str);
    let lb = label_lay.bounds;

    let mut num_st = s.style.clone();
    num_st.font_family = "RobotoMono".into();
    num_st.bold = true;
    num_st.size = s.style.size * 0.78;
    let num_lay = s.layout_with_style(&num_str, &num_st);
    let nb = num_lay.bounds;

    let e = out_back(clamp01(s.p * 1.45));
    let alpha = clamp01(s.p * 3.5);
    s.block.scale = 0.88 + 0.12 * e;
    s.block.dy = (1.0 - out_cubic(clamp01(s.p * 1.6))) * 16.0 * s.scale;

    let badge_d = (s.size() * 1.15).max(nb.w() + 24.0 * s.scale);
    let gap = 18.0 * s.scale;
    let pad_x = 24.0 * s.scale;
    let pad_y = 14.0 * s.scale;
    let total_w = badge_d + gap + lb.w();
    let content_h = badge_d.max(lb.h());

    let left_x = -total_w * 0.5;
    let pill_x0 = left_x - pad_x * 0.65;
    let pill_x1 = left_x + total_w + pad_x;
    let pill_y0 = -content_h * 0.5 - pad_y;
    let pill_y1 = content_h * 0.5 + pad_y;

    let pill_radius = if badge_style == "Dark Pill" {
        (pill_y1 - pill_y0) * 0.5
    } else {
        16.0 * s.scale
    };

    // Outer frosted dark pill container
    s.fill_rounded_rect(pill_x0, pill_y0, pill_x1, pill_y1, pill_radius, pill_bg, alpha);
    s.stroke_rounded_rect(
        pill_x0,
        pill_y0,
        pill_x1,
        pill_y1,
        pill_radius,
        [255, 255, 255, 55],
        (1.6 * s.scale).max(1.0),
        alpha,
    );

    // Numbered circle or rounded-square badge
    let bx0 = left_x;
    let by0 = -badge_d * 0.5;
    let bx1 = left_x + badge_d;
    let by1 = badge_d * 0.5;
    let b_rad = if badge_style == "Dark Pill" {
        badge_d * 0.5
    } else {
        12.0 * s.scale
    };
    s.fill_rounded_rect(bx0, by0, bx1, by1, b_rad, accent, alpha);

    // Number inside badge (dark ink for contrast)
    let num_dx = (bx0 + bx1) * 0.5 - nb.cx();
    let num_dy = (by0 + by1) * 0.5 - nb.cy();
    for g in &num_lay.glyphs {
        s.draw_glyph_direct(
            g,
            &GlyphXf {
                dx: num_dx,
                dy: num_dy,
                alpha,
                fill: Some(Fill::Solid([16, 18, 22, 255])),
                shadow: false,
                ..Default::default()
            },
        );
    }

    // Label words — highlight any token wrapped in [brackets] with the accent color!
    let label_words: Vec<&str> = label_str.split_whitespace().collect();
    let label_dx = left_x + badge_d + gap - lb.x0;
    let label_dy = -lb.cy();
    for g in &label_lay.glyphs {
        let is_var = label_words
            .get(g.word)
            .is_some_and(|w| (w.starts_with('[') && w.ends_with(']')) || (w.starts_with('*') && w.ends_with('*')));
        let fill = if is_var {
            Fill::Solid(accent)
        } else {
            s.style.fill.clone()
        };
        s.draw_glyph(
            g,
            &GlyphXf {
                dx: label_dx,
                dy: label_dy,
                alpha,
                fill: Some(fill),
                shadow: false,
                ..Default::default()
            },
        );
    }
}
