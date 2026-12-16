use super::TemplateDef;
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};
use crate::style::{Fill, ParamSpec, Style};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "torn_paper",
    name: "Torn Paper",
    description: "Editorial cutout paper strip with jagged torn edges, subtle tilt, and a crimson highlight word.",
    sample_text: "RAZOR *SHARP*",
    params: || {
        vec![
            ParamSpec::color("paper_color", "Paper color", [248, 245, 238, 255]),
            ParamSpec::color("accent_color", "Accent color", [185, 28, 28, 255]),
            ParamSpec::float("tilt_deg", "Tilt (°)", -8.0, 8.0, -1.8),
            ParamSpec::float("jagged", "Torn edge roughness", 0.0, 12.0, 4.5),
            ParamSpec::float("pad_x", "Horizontal padding", 12.0, 56.0, 28.0),
        ]
    },
    defaults: Some(torn_defaults),
    render,
};

fn torn_defaults(st: &mut Style) {
    st.font_family = "Anton".into();
    st.bold = true;
    st.size = 76.0;
    st.letter_spacing = 1.0;
    st.fill = Fill::Solid([24, 24, 27, 255]);
    st.stroke = None;
    st.shadow = None;
}

fn hash_jitter(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277_803_737);
    let v = (x ^ (x >> 22)) as f32 / u32::MAX as f32;
    v * 2.0 - 1.0
}

fn build_torn_strip(x0: f32, y0: f32, x1: f32, y1: f32, jagged: f32, seed: u32) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let w = (x1 - x0).max(4.0);
    let h = (y1 - y0).max(4.0);
    let top_steps = ((w / 14.0).round() as usize).clamp(8, 48);
    let side_steps = ((h / 10.0).round() as usize).clamp(4, 16);

    // Top edge (subtle deckle)
    for i in 0..=top_steps {
        let u = i as f32 / top_steps as f32;
        let x = x0 + u * w;
        let y = y0 + hash_jitter(seed.wrapping_add(i as u32 * 13)) * jagged * 0.45;
        pts.push((x, y));
    }
    // Right torn edge (stronger organic tear)
    for i in 1..side_steps {
        let u = i as f32 / side_steps as f32;
        let x = x1 + hash_jitter(seed.wrapping_add(1000 + i as u32 * 29)) * jagged;
        let y = y0 + u * h;
        pts.push((x, y));
    }
    // Bottom edge
    for i in (0..=top_steps).rev() {
        let u = i as f32 / top_steps as f32;
        let x = x0 + u * w;
        let y = y1 + hash_jitter(seed.wrapping_add(2000 + i as u32 * 17)) * jagged * 0.45;
        pts.push((x, y));
    }
    // Left torn edge
    for i in (1..side_steps).rev() {
        let u = i as f32 / side_steps as f32;
        let x = x0 + hash_jitter(seed.wrapping_add(3000 + i as u32 * 31)) * jagged;
        let y = y0 + u * h;
        pts.push((x, y));
    }
    pts
}

fn render(s: &mut Scene) {
    let raw_words: Vec<&str> = s.text.split_whitespace().collect();
    if raw_words.is_empty() {
        return;
    }

    let mut clean_words = Vec::with_capacity(raw_words.len());
    let mut emph_flags = Vec::with_capacity(raw_words.len());
    for (i, w) in raw_words.iter().enumerate() {
        let t = w.trim();
        let (clean, star) = if t.len() >= 2 && t.starts_with('*') && t.ends_with('*') {
            (&t[1..t.len() - 1], true)
        } else {
            (t, false)
        };
        clean_words.push(clean.to_uppercase());
        emph_flags.push(star || s.word_is_emphasized(i));
    }
    if !emph_flags.iter().any(|&f| f) && !emph_flags.is_empty() {
        let last = emph_flags.len() - 1;
        emph_flags[last] = true;
    }

    let joined = clean_words.join(" ");
    let lay = s.layout_for(&joined);
    let b = lay.bounds;

    let paper_col = s.style.color("paper_color", [248, 245, 238, 255]);
    let accent = s.style.color("accent_color", [185, 28, 28, 255]);
    let tilt_deg = s.style.f("tilt_deg", -1.8);
    let jagged = s.style.f("jagged", 4.5) * s.scale;
    let pad_x = s.style.f("pad_x", 28.0) * s.scale;
    let pad_y = 14.0 * s.scale;

    let e = out_back(clamp01(s.p * 1.4));
    let alpha = clamp01(s.p * 4.0);
    s.block.scale = 0.86 + 0.14 * e;
    s.block.rot = (tilt_deg * (0.5 + 0.5 * e)).to_radians();
    s.block.dy = (1.0 - out_cubic(clamp01(s.p * 1.5))) * 18.0 * s.scale;

    let seed = joined.bytes().fold(0x811c_9dc5u32, |acc, byte| {
        acc.wrapping_mul(16_777_619) ^ byte as u32
    });

    // Subtle paper drop shadow
    let shadow_pts = build_torn_strip(
        b.x0 - pad_x + 3.0 * s.scale,
        b.y0 - pad_y + 6.0 * s.scale,
        b.x1 + pad_x + 3.0 * s.scale,
        b.y1 + pad_y + 6.0 * s.scale,
        jagged,
        seed,
    );
    s.fill_polygon(&shadow_pts, [0, 0, 0, 110], alpha);

    // Torn paper strip
    let strip_pts = build_torn_strip(b.x0 - pad_x, b.y0 - pad_y, b.x1 + pad_x, b.y1 + pad_y, jagged, seed);
    s.fill_polygon(&strip_pts, paper_col, alpha);

    // Draw words with dark charcoal + crimson emphasis
    for g in &lay.glyphs {
        let is_emph = emph_flags.get(g.word).copied().unwrap_or(false);
        let fill = if is_emph {
            Fill::Solid(accent)
        } else {
            s.style.fill.clone()
        };
        s.draw_glyph(
            g,
            &GlyphXf {
                alpha,
                fill: Some(fill),
                shadow: false,
                ..Default::default()
            },
        );
    }
}
