//! The 41 animated text templates and their registry.

mod blur_in;
mod box_flick;
mod corner_crosshair;
mod curved_arc;
mod dark_pill_caption;
mod duo_invert;
mod editorial_serif_mix;
mod extrude_3d;
mod gradient_flow;
mod karaoke_pop;
mod letter_bounce;
mod letter_flip;
mod marker_highlight;
mod mask_rise;
mod number_count_up;
mod numbered_badge;
mod outline_to_fill;
mod reveal;
mod rgb_glitch;
mod rotating_word;
mod saas_rack_focus;
mod scramble_decode;
mod selection_box;
mod slide_bottom_blur;
mod slide_left_blur;
mod slide_right_blur;
mod slide_top_blur;
mod split_halves;
mod split_tier_headline;
mod spotlight_sweep;
mod squiggle_underline;
mod stacked_echo;
mod strike_replace;
mod torn_paper;
mod tracking_expand;
mod typewriter;
mod viral_mix;
mod wave;
mod word_stagger;
mod write_on;
mod zoom_punch;

use crate::ease::*;
use crate::scene::{GlyphXf, LayerOpts, Scene};
use crate::style::{ParamSpec, Style};

pub struct TemplateDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub sample_text: &'static str,
    pub params: fn() -> Vec<ParamSpec>,
    pub defaults: Option<fn(&mut Style)>,
    pub render: fn(&mut Scene),
}

impl TemplateDef {
    /// Style with this template's parameter defaults applied.
    pub fn default_style(&self) -> Style {
        let mut st = Style::default();
        for p in (self.params)() {
            st.params.insert(p.key, p.default);
        }
        if let Some(f) = self.defaults {
            f(&mut st);
        }
        st
    }
}

fn none() -> Vec<ParamSpec> {
    vec![]
}

fn no_shadow(st: &mut Style) {
    st.shadow = None;
}

fn spread_local(p: f32, k: f32, n: f32, spread: f32) -> f32 {
    let spread = spread.clamp(0.0, 0.95);
    let delay = if n > 1.0 { k / (n - 1.0) * spread } else { 0.0 };
    clamp01((p - delay) / (1.0 - spread))
}

fn slide(s: &mut Scene, dir: (f32, f32)) {
    let e = out_cubic(s.p);
    let size = s.size();
    let dist = s.style.f("distance", 1.2) * size * (1.0 - e);
    let blur = (1.0 - e) * s.style.f("blur_radius", 36.0) * s.scale;
    let alpha = clamp01(s.p * 2.0);
    s.layer(
        LayerOpts {
            blur,
            alpha,
            ..Default::default()
        },
        |s| {
            s.block.dx = dir.0 * dist;
            s.block.dy = dir.1 * dist;
            s.draw_all(&GlyphXf::default());
        },
    );
}

pub static TEMPLATES: &[TemplateDef] = &[
    typewriter::DEF,
    mask_rise::DEF,
    scramble_decode::DEF,
    gradient_flow::DEF,
    word_stagger::DEF,
    blur_in::DEF,
    letter_bounce::DEF,
    marker_highlight::DEF,
    number_count_up::DEF,
    rotating_word::DEF,
    reveal::DEF,
    tracking_expand::DEF,
    outline_to_fill::DEF,
    rgb_glitch::DEF,
    wave::DEF,
    letter_flip::DEF,
    slide_left_blur::DEF,
    slide_right_blur::DEF,
    slide_top_blur::DEF,
    slide_bottom_blur::DEF,
    squiggle_underline::DEF,
    extrude_3d::DEF,
    zoom_punch::DEF,
    strike_replace::DEF,
    split_halves::DEF,
    write_on::DEF,
    box_flick::DEF,
    viral_mix::DEF,
    karaoke_pop::DEF,
    editorial_serif_mix::DEF,
    selection_box::DEF,
    torn_paper::DEF,
    spotlight_sweep::DEF,
    stacked_echo::DEF,
    duo_invert::DEF,
    corner_crosshair::DEF,
    numbered_badge::DEF,
    dark_pill_caption::DEF,
    curved_arc::DEF,
    split_tier_headline::DEF,
    saas_rack_focus::DEF,
];

fn slide_params() -> Vec<ParamSpec> {
    vec![
        ParamSpec::float("distance", "Distance (×size)", 0.1, 4.0, 1.2),
        ParamSpec::float("blur_radius", "Blur", 0.0, 120.0, 36.0),
    ]
}

pub fn all() -> &'static [TemplateDef] {
    TEMPLATES
}

pub fn find(id: &str) -> Option<&'static TemplateDef> {
    TEMPLATES.iter().find(|t| t.id == id)
}
