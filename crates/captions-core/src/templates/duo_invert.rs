use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "duo_invert",
    name: "Duo Invert Manifesto",
    description: "High-contrast kinetic typography that flips polarity between background and text on every spoken word.",
    sample_text: "we don't just edit",
    params: || {
        vec![
            ParamSpec::color("dark_color", "Dark color", [34, 42, 28, 255]),
            ParamSpec::color("light_color", "Electric color", [225, 247, 117, 255]),
            ParamSpec::choice("plate_mode", "Plate shape", &["Fitted Plate", "Full Frame"], "Fitted Plate"),
            ParamSpec::float("blur_snap", "Impact blur", 0.0, 28.0, 12.0),
            ParamSpec::float("pad", "Plate padding", 16.0, 80.0, 38.0),
        ]
    },
    defaults: Some(duo_defaults),
    render,
};

fn duo_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 96.0;
    st.letter_spacing = -3.0;
    st.fill = Fill::Solid([225, 247, 117, 255]);
    st.stroke = None;
    st.shadow = None;
}

fn render(s: &mut Scene) {
    let words: Vec<&str> = s.text.split_whitespace().collect();
    if words.is_empty() {
        return;
    }
    let n = words.len();

    // Determine how many words are currently revealed (accumulating up to the active beat)
    let active_idx = if s.has_word_timings() {
        let mut idx = 0usize;
        for (i, w) in s.word_timings.iter().enumerate().take(n) {
            if s.t >= w.start {
                idx = i;
            }
        }
        idx
    } else {
        ((s.p * n as f32).floor() as usize).min(n - 1)
    };

    // Polarity flips cleanly on every new word beat!
    let inverted = active_idx % 2 == 1;
    let dark_col = s.style.color("dark_color", [34, 42, 28, 255]);
    let light_col = s.style.color("light_color", [225, 247, 117, 255]);
    let (bg_col, fg_col) = if inverted { (light_col, dark_col) } else { (dark_col, light_col) };

    let plate_mode = s.style.choice("plate_mode", "Fitted Plate");
    let blur_snap = s.style.f("blur_snap", 12.0) * s.scale;
    let pad = s.style.f("pad", 38.0) * s.scale;

    // Show up to 2 stacked lines: previous word smaller on top, current word big & snappy below (like v26 "we / don't")
    let curr_word = words[active_idx];
    let prev_word = if active_idx > 0 && active_idx % 2 == 1 {
        Some(words[active_idx - 1])
    } else {
        None
    };

    let wp = s.word_progress(active_idx, {
        let slot = 1.0 / n as f32;
        clamp01((s.p - active_idx as f32 * slot) / slot)
    });
    let snap = out_cubic(clamp01(wp * 2.4));
    let curr_blur = (1.0 - snap) * blur_snap;

    let mut curr_st = s.style.clone();
    curr_st.fill = Fill::Solid(fg_col);
    let curr_lay = s.layout_with_style(curr_word, &curr_st);
    let cb = curr_lay.bounds;

    let prev_lay = prev_word.map(|pw| {
        let mut p_st = s.style.clone();
        p_st.size *= 0.56;
        p_st.fill = Fill::Solid(fg_col);
        s.layout_with_style(pw, &p_st)
    });

    // Compute plate bounds
    let (px0, py0, px1, py1) = if plate_mode == "Full Frame" {
        (-s.anchor.0, -s.anchor.1, s.w as f32 - s.anchor.0, s.h as f32 - s.anchor.1)
    } else {
        let mut x0 = cb.x0;
        let mut x1 = cb.x1;
        let mut y0 = cb.y0;
        let y1 = cb.y1;
        if let Some(ref pl) = prev_lay {
            let pb = pl.bounds;
            x0 = x0.min(pb.x0);
            x1 = x1.max(pb.x1);
            y0 = cb.y0 - pb.h() - 6.0 * s.scale;
        }
        (x0 - pad * 1.25, y0 - pad * 0.85, x1 + pad * 1.25, y1 + pad * 0.85)
    };

    let radius = if plate_mode == "Full Frame" { 0.0 } else { 18.0 * s.scale };
    s.fill_rounded_rect(px0, py0, px1, py1, radius, bg_col, 1.0);

    // Draw stacked previous word tightly above current word
    if let Some(ref pl) = prev_lay {
        let pb = pl.bounds;
        let prev_dy = cb.y0 - pb.y1 - 4.0 * s.scale;
        for g in &pl.glyphs {
            s.draw_glyph_direct(
                g,
                &GlyphXf {
                    dy: prev_dy,
                    fill: Some(Fill::Solid(fg_col)),
                    shadow: false,
                    ..Default::default()
                },
            );
        }
    }

    // Draw current word with crisp blur-snap entrance
    let punch = 0.94 + 0.06 * out_back(clamp01(wp * 2.2));
    for g in &curr_lay.glyphs {
        s.draw_glyph_direct(
            g,
            &GlyphXf {
                sx: punch,
                sy: punch,
                blur: curr_blur,
                fill: Some(Fill::Solid(fg_col)),
                shadow: false,
                ..Default::default()
            },
        );
    }
}
