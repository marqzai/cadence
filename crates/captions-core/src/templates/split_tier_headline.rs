use super::{spread_local, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::{Fill, ParamSpec, ShadowStyle, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "split_tier_headline",
    name: "3-Tier Headline",
    description: "Viral 3-tier lockup: subtle lead-in, oversized glowing center keyword, and compact closing line.",
    sample_text: "with at least\n*3 YEARS*\nof real experience",
    params: || {
        vec![
            ParamSpec::color("accent_color", "Center accent color", [255, 214, 10, 255]),
            ParamSpec::float("hero_scale", "Center line scale", 1.3, 2.6, 1.85),
            ParamSpec::float("glow", "Highlight glow", 0.0, 1.0, 0.50),
            ParamSpec::float("blur_in", "Entrance blur", 0.0, 36.0, 18.0),
        ]
    },
    defaults: Some(tier_defaults),
    render,
};

fn tier_defaults(st: &mut Style) {
    st.font_family = "Poppins".into();
    st.bold = true;
    st.size = 64.0;
    st.letter_spacing = -1.5;
    st.fill = Fill::Solid([248, 250, 252, 255]);
    st.stroke = None;
    st.shadow = Some(ShadowStyle { color: [0, 0, 0, 165], dx: 0.0, dy: 5.0, blur: 0.0, opacity: 1.0 });
}

fn auto_split_tiers(text: &str) -> Vec<String> {
    let explicit: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if explicit.len() >= 2 {
        return explicit;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 2 {
        return vec![words.join(" ")];
    }
    if words.len() == 3 {
        return vec![words[0].into(), words[1].into(), words[2].into()];
    }
    let mid_start = words.len() / 3;
    let mid_end = (words.len() * 2 / 3).max(mid_start + 1);
    vec![
        words[..mid_start].join(" "),
        words[mid_start..mid_end].join(" "),
        words[mid_end..].join(" "),
    ]
}

fn render(s: &mut Scene) {
    let tiers = auto_split_tiers(s.text);
    if tiers.is_empty() {
        return;
    }
    let accent = s.style.color("accent_color", [255, 214, 10, 255]);
    let hero_scale = s.style.f("hero_scale", 1.85);
    let glow_amt = s.style.f("glow", 0.50);
    let blur_in = s.style.f("blur_in", 18.0) * s.scale;

    let hero_tier = if tiers.len() == 3 {
        1
    } else if tiers.len() == 2 {
        1
    } else {
        0
    };

    let mut layouts = Vec::with_capacity(tiers.len());
    for (ti, raw_line) in tiers.iter().enumerate() {
        let clean = raw_line.replace('*', "");
        let is_hero = ti == hero_tier;
        let mut st = s.style.clone();
        if is_hero {
            st.font_family = "Anton".into();
            st.bold = true;
            st.size *= hero_scale;
            st.letter_spacing = 0.5;
        } else {
            st.bold = false;
            st.size *= 0.78;
        }
        layouts.push((s.layout_with_style(&clean, &st), is_hero));
    }

    let gap = 10.0 * s.scale;
    let total_h: f32 = layouts.iter().map(|(l, _)| l.bounds.h().max(24.0 * s.scale)).sum::<f32>()
        + gap * layouts.len().saturating_sub(1) as f32;
    let mut cur_y = -total_h * 0.5;
    let n_tiers = layouts.len() as f32;

    for (ti, (lay, is_hero)) in layouts.iter().enumerate() {
        let b = lay.bounds;
        let h = b.h().max(24.0 * s.scale);
        let center_y = cur_y + h * 0.5;
        let base_dy = center_y - b.cy();

        let lp = spread_local(s.p, ti as f32, n_tiers, 0.45);
        if lp <= 0.001 {
            cur_y += h + gap;
            continue;
        }
        let e = if *is_hero { out_back(lp) } else { out_cubic(lp) };
        let alpha = clamp01(lp * 2.5);
        let blur = (1.0 - out_cubic(lp)) * blur_in;
        let sc = if *is_hero { 0.82 + 0.18 * e } else { 1.0 };
        let dy_in = (1.0 - out_cubic(lp)) * 18.0 * s.scale;

        if *is_hero && glow_amt > 0.02 {
            s.layer(
                LayerOpts {
                    blur: (14.0 + 18.0 * glow_amt) * s.scale,
                    alpha: alpha * glow_amt * 0.75,
                    ..Default::default()
                },
                |s| {
                    for g in &lay.glyphs {
                        s.draw_glyph_direct(
                            g,
                            &GlyphXf {
                                dy: base_dy + dy_in,
                                sx: sc,
                                sy: sc,
                                fill: Some(Fill::Solid(accent)),
                                shadow: false,
                                ..Default::default()
                            },
                        );
                    }
                },
            );
        }

        let fill = if *is_hero {
            Fill::Solid(accent)
        } else {
            s.style.fill.clone()
        };

        for g in &lay.glyphs {
            s.draw_glyph_direct(
                g,
                &GlyphXf {
                    dy: base_dy + dy_in,
                    sx: sc,
                    sy: sc,
                    alpha,
                    blur,
                    fill: Some(fill.clone()),
                    ..Default::default()
                },
            );
        }

        cur_y += h + gap;
    }
}
