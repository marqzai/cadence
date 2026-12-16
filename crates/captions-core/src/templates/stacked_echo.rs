use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::{Fill, ParamSpec, ShadowStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "stacked_echo",
    name: "Back + Front Impact",
    description: "Oversized vibrant background impact word with the rest of the phrase layered crisply in front.",
    sample_text: "you can *master* this",
    params: || {
        vec![
            ParamSpec::color("hero_color", "Background word color", [255, 28, 36, 255]),
            ParamSpec::float("hero_scale", "Background scale", 1.3, 3.0, 2.05),
            ParamSpec::float("overlap", "Vertical overlap", -0.4, 0.5, 0.14),
            ParamSpec::float("hero_glow", "Background word glow", 0.0, 1.0, 0.35),
            ParamSpec::choice(
                "hero_font",
                "Impact typeface",
                &["Heavy Sans", "Editorial Serif", "Condensed"],
                "Heavy Sans",
            ),
        ]
    },
    defaults: Some(stacked_defaults),
    render,
};

fn stacked_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 74.0;
    st.letter_spacing = -2.0;
    st.fill = Fill::Solid([255, 255, 255, 255]);
    st.stroke = None;
    st.shadow = Some(ShadowStyle { color: [0, 0, 0, 185], dx: 0.0, dy: 5.0, blur: 0.0, opacity: 1.0 });
}

fn clean_star(w: &str) -> (String, bool) {
    let t = w.trim();
    if t.len() >= 2 && t.starts_with('*') && t.ends_with('*') {
        (t[1..t.len() - 1].to_string(), true)
    } else {
        (t.to_string(), false)
    }
}

fn render(s: &mut Scene) {
    let raw: Vec<&str> = s.text.split_whitespace().collect();
    if raw.is_empty() {
        return;
    }
    let tokens: Vec<(String, bool)> = raw.iter().map(|w| clean_star(w)).collect();
    let hero_idx = tokens
        .iter()
        .enumerate()
        .position(|(i, (_, star))| *star || s.word_is_emphasized(i))
        .unwrap_or_else(|| {
            tokens
                .iter()
                .enumerate()
                .max_by_key(|(_, (w, _))| w.chars().filter(|c| c.is_alphanumeric()).count())
                .map(|(i, _)| i)
                .unwrap_or(0)
        });

    let hero_word = &tokens[hero_idx].0;
    let front_words: Vec<String> = tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != hero_idx)
        .map(|(_, (w, _))| w.clone())
        .collect();

    let hero_col = s.style.color("hero_color", [255, 28, 36, 255]);
    let hero_scale = s.style.f("hero_scale", 2.05);
    let overlap = s.style.f("overlap", 0.14);
    let hero_glow = s.style.f("hero_glow", 0.35);
    let hero_font = s.style.choice("hero_font", "Heavy Sans");

    // Build oversized background hero word layout
    let mut h_st = s.style.clone();
    h_st.size *= hero_scale;
    h_st.bold = true;
    h_st.letter_spacing = -3.0;
    match hero_font {
        "Editorial Serif" => h_st.font_family = "PlayfairDisplay".into(),
        "Condensed" => h_st.font_family = "BebasNeue".into(),
        _ => h_st.font_family = "Anton".into(),
    }
    if let Some(ov) = s.word_override(hero_idx) {
        if let Some(ref fam) = ov.font_family {
            h_st.font_family = fam.clone();
        }
        if let Some(sc) = ov.scale {
            h_st.size *= sc;
        }
    }
    let h_lay = s.layout_with_style(hero_word, &h_st);
    let hb = h_lay.bounds;

    // Hero slam animation (locked to hero word's timecode if available)
    let hp = s.word_progress(hero_idx, clamp01(s.p * 1.45));
    let he = out_back(hp);
    let h_alpha = clamp01(hp * 3.0);
    let h_scale_anim = 1.24 - 0.24 * he;
    let h_blur = (1.0 - out_cubic(hp)) * 18.0 * s.scale;
    let h_col = s.word_override(hero_idx).and_then(|o| o.color).unwrap_or(hero_col);
    let h_dy_off = overlap * hb.h();

    // Optional glow behind hero
    if hero_glow > 0.02 && h_alpha > 0.01 {
        s.layer(
            LayerOpts {
                blur: (18.0 + 22.0 * hero_glow) * s.scale,
                alpha: h_alpha * hero_glow * 0.75,
                ..Default::default()
            },
            |s| {
                for g in &h_lay.glyphs {
                    s.draw_glyph_direct(
                        g,
                        &GlyphXf {
                            dy: h_dy_off,
                            sx: h_scale_anim,
                            sy: h_scale_anim,
                            fill: Some(Fill::Solid(h_col)),
                            shadow: false,
                            ..Default::default()
                        },
                    );
                }
            },
        );
    }

    for g in &h_lay.glyphs {
        s.draw_glyph_direct(
            g,
            &GlyphXf {
                dy: h_dy_off,
                sx: h_scale_anim,
                sy: h_scale_anim,
                alpha: h_alpha,
                blur: h_blur,
                fill: Some(Fill::Solid(h_col)),
                shadow: false,
                ..Default::default()
            },
        );
    }

    // Foreground crisp phrase overlapping slightly above/across the hero word
    if !front_words.is_empty() {
        let front_text = front_words.join(" ");
        let f_lay = s.layout_for(&front_text);
        let fp = clamp01((s.p - 0.08) / 0.65);
        let fe = out_cubic(fp);
        let f_alpha = clamp01(fp * 2.5);
        let f_dy = -hb.h() * (0.28 - overlap * 0.6) + (1.0 - fe) * 16.0 * s.scale;

        for g in &f_lay.glyphs {
            s.draw_glyph_direct(
                g,
                &GlyphXf {
                    dy: f_dy,
                    alpha: f_alpha,
                    blur: (1.0 - fe) * 8.0 * s.scale,
                    ..Default::default()
                },
            );
        }
    }
}
