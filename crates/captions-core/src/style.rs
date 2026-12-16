//! Style model shared by every template.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Color = [u8; 4];

pub const WHITE: Color = [255, 255, 255, 255];
pub const BLACK: Color = [0, 0, 0, 255];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    Solid(Color),
    /// Linear gradient across the text block. `angle_deg` 0 = left→right.
    Gradient { stops: Vec<Color>, angle_deg: f32 },
}

impl Fill {
    pub fn first_color(&self) -> Color {
        match self {
            Fill::Solid(c) => *c,
            Fill::Gradient { stops, .. } => stops.first().copied().unwrap_or(WHITE),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextCase {
    #[default]
    Original,
    Capitalize,
    Uppercase,
    Lowercase,
}

impl TextCase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Normal",
            Self::Capitalize => "Capitalize",
            Self::Uppercase => "UPPERCASE",
            Self::Lowercase => "lowercase",
        }
    }

    pub fn apply(self, text: &str) -> String {
        match self {
            Self::Original => text.to_string(),
            Self::Uppercase => text.to_uppercase(),
            Self::Lowercase => text.to_lowercase(),
            Self::Capitalize => {
                let mut out = String::with_capacity(text.len());
                let mut start_word = true;
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        start_word = true;
                        out.push(ch);
                    } else if start_word {
                        for uc in ch.to_uppercase() {
                            out.push(uc);
                        }
                        start_word = false;
                    } else {
                        for lc in ch.to_lowercase() {
                            out.push(lc);
                        }
                    }
                }
                out
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokeOrigin {
    Inner,
    Center,
    #[default]
    Outer,
}

impl StrokeOrigin {
    pub fn label(self) -> &'static str {
        match self {
            Self::Inner => "Inner",
            Self::Center => "Center",
            Self::Outer => "Outer",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    pub color: Color,
    /// Width in px at 1080p.
    pub width: f32,
    #[serde(default)]
    pub origin: StrokeOrigin,
}

fn default_one() -> f32 {
    1.0
}

pub const DEFAULT_HOLD_SEC: f32 = 1.5;

fn default_hold_sec() -> f32 {
    DEFAULT_HOLD_SEC
}

/// Resolved entrance, reading hold, and exit durations (in seconds) for a cue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingBudget {
    /// Duration of the entrance animation in seconds.
    pub in_dur: f32,
    /// Fixed reading/hold pause between entrance and exit in seconds.
    pub hold_dur: f32,
    /// Duration of the exit fade-out in seconds (`0.0` when disabled).
    pub out_dur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowStyle {
    pub color: Color,
    pub dx: f32,
    pub dy: f32,
    #[serde(default)]
    pub blur: f32,
    #[serde(default = "default_one")]
    pub opacity: f32,
}

/// Cubic-bezier motion curve with control points `p1` and `p2` (`x` in `0..=1`, `y` may overshoot).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotionCurve {
    pub p1: [f32; 2],
    pub p2: [f32; 2],
}

impl Default for MotionCurve {
    fn default() -> Self {
        Self { p1: [0.0, 0.0], p2: [1.0, 1.0] }
    }
}

impl MotionCurve {
    pub const PRESETS: &'static [(&'static str, MotionCurve)] = &[
        ("Linear", MotionCurve { p1: [0.00, 0.00], p2: [1.00, 1.00] }),
        ("Ease Out", MotionCurve { p1: [0.16, 1.00], p2: [0.30, 1.00] }),
        ("Ease In", MotionCurve { p1: [0.55, 0.00], p2: [0.85, 0.20] }),
        ("In-Out", MotionCurve { p1: [0.45, 0.00], p2: [0.55, 1.00] }),
        ("Expo Out", MotionCurve { p1: [0.06, 0.98], p2: [0.22, 1.00] }),
        ("Expo In", MotionCurve { p1: [0.70, 0.00], p2: [0.94, 0.02] }),
        ("Expo In-Out", MotionCurve { p1: [0.87, 0.00], p2: [0.13, 1.00] }),
        ("Snappy", MotionCurve { p1: [0.20, 0.92], p2: [0.25, 1.00] }),
        ("Punch", MotionCurve { p1: [0.04, 1.00], p2: [0.12, 1.00] }),
        ("Overshoot", MotionCurve { p1: [0.34, 1.56], p2: [0.64, 1.00] }),
        ("Elastic Pop", MotionCurve { p1: [0.18, 1.65], p2: [0.42, 0.96] }),
        ("Anticipation", MotionCurve { p1: [0.68, -0.45], p2: [0.26, 1.35] }),
        ("Back In", MotionCurve { p1: [0.60, -0.40], p2: [0.74, 0.05] }),
        ("Whip", MotionCurve { p1: [0.82, 0.00], p2: [0.18, 1.25] }),
        ("Smooth", MotionCurve { p1: [0.25, 0.10], p2: [0.25, 1.00] }),
        ("Cinema", MotionCurve { p1: [0.33, 0.00], p2: [0.20, 1.00] }),
        ("Gravity", MotionCurve { p1: [0.55, 0.05], p2: [0.68, 0.19] }),
        ("Hard Brake", MotionCurve { p1: [0.08, 0.82], p2: [0.17, 1.00] }),
    ];

    pub fn is_linear(&self) -> bool {
        (self.p1[0] - self.p1[1]).abs() < 1e-3 && (self.p2[0] - self.p2[1]).abs() < 1e-3
    }

    /// Evaluate the cubic-bezier `y(x)` at `t` (`0..=1`).
    pub fn eval(&self, t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0);
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        if self.is_linear() {
            return x;
        }
        let x1 = self.p1[0].clamp(0.0, 1.0);
        let y1 = self.p1[1];
        let x2 = self.p2[0].clamp(0.0, 1.0);
        let y2 = self.p2[1];

        let sample_x = |u: f32| {
            let inv = 1.0 - u;
            3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u
        };
        let sample_dx = |u: f32| {
            let inv = 1.0 - u;
            3.0 * inv * inv * x1 + 6.0 * inv * u * (x2 - x1) + 3.0 * u * u * (1.0 - x2)
        };
        let sample_y = |u: f32| {
            let inv = 1.0 - u;
            3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
        };

        // Newton-Raphson with bisection fallback
        let mut u = x;
        for _ in 0..6 {
            let err = sample_x(u) - x;
            if err.abs() < 1e-5 {
                return sample_y(u);
            }
            let d = sample_dx(u);
            if d.abs() < 1e-5 {
                break;
            }
            u = (u - err / d).clamp(0.0, 1.0);
        }
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        for _ in 0..10 {
            let mid = 0.5 * (lo + hi);
            if sample_x(mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        sample_y(0.5 * (lo + hi))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Bool(bool),
    Float(f32),
    Color(Color),
    Choice(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimGranularity {
    /// Animate the entire cue together as one unit.
    #[default]
    ByCue,
    /// Animate each word individually at its spoken timecode (or evenly spaced if untimed).
    ByWord,
}

impl AnimGranularity {
    pub fn label(self) -> &'static str {
        match self {
            Self::ByCue => "By cue",
            Self::ByWord => "By word",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub font_family: String,
    pub bold: bool,
    pub italic: bool,
    /// Numeric font weight (100..=900).
    pub font_weight: u16,
    pub text_case: TextCase,
    /// Font size in px at 1080p.
    pub size: f32,
    pub fill: Fill,
    /// Master text opacity (0.0..=1.0).
    pub opacity: f32,
    pub stroke: Option<StrokeStyle>,
    pub shadow: Option<ShadowStyle>,
    pub align: Align,
    /// Block centre, normalised over the frame (unbounded for offscreen/fine placement).
    pub pos: [f32; 2],
    /// Maximum text width as a fraction of the frame width.
    pub max_width_frac: f32,
    /// 1..=3.
    pub max_lines: u8,
    /// 0 = automatic (by width).
    pub max_words_per_line: u8,
    /// Extra px between letters at 1080p.
    pub letter_spacing: f32,
    /// Line height multiplier.
    pub line_height: f32,
    /// Fraction of the cue spent animating in (capped at 1.5 s).
    pub in_frac: f32,
    /// Minimum fixed reading/hold time (in seconds) kept between entrance and exit.
    #[serde(default = "default_hold_sec")]
    pub hold_sec: f32,
    /// Fraction of the cue spent fading out (capped at 0.6 s). 0 disables.
    pub out_frac: f32,
    /// Animation speed multiplier.
    pub speed: f32,
    /// Optional custom animation duration in seconds (0 = inherit cue/word duration).
    pub duration_override: f32,
    /// Custom or preset cubic-bezier motion curve.
    pub curve: MotionCurve,
    /// Whether the animation runs on the whole cue at once or word-by-word at each word's timecode.
    pub anim_granularity: AnimGranularity,
    pub seed: u32,
    pub params: BTreeMap<String, ParamValue>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font_family: crate::font::DEFAULT_FAMILY.to_string(),
            bold: true,
            italic: false,
            font_weight: 700,
            text_case: TextCase::Original,
            size: 110.0,
            fill: Fill::Solid(WHITE),
            opacity: 1.0,
            stroke: None,
            shadow: Some(ShadowStyle { color: [0, 0, 0, 140], dx: 0.0, dy: 6.0, blur: 0.0, opacity: 1.0 }),
            align: Align::Center,
            pos: [0.5, 0.5],
            max_width_frac: 0.8,
            max_lines: 3,
            max_words_per_line: 0,
            letter_spacing: 0.0,
            line_height: 1.15,
            in_frac: 0.30,
            hold_sec: DEFAULT_HOLD_SEC,
            out_frac: 0.15,
            speed: 1.0,
            duration_override: 0.0,
            curve: MotionCurve::default(),
            anim_granularity: AnimGranularity::ByCue,
            seed: 1,
            params: BTreeMap::new(),
        }
    }
}

impl Style {
    pub fn f(&self, key: &str, default: f32) -> f32 {
        match self.params.get(key) {
            Some(ParamValue::Float(v)) => *v,
            Some(ParamValue::Bool(b)) => *b as u8 as f32,
            _ => default,
        }
    }

    pub fn b(&self, key: &str, default: bool) -> bool {
        match self.params.get(key) {
            Some(ParamValue::Bool(v)) => *v,
            Some(ParamValue::Float(v)) => *v != 0.0,
            _ => default,
        }
    }

    pub fn color(&self, key: &str, default: Color) -> Color {
        match self.params.get(key) {
            Some(ParamValue::Color(c)) => *c,
            _ => default,
        }
    }

    pub fn choice<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        match self.params.get(key) {
            Some(ParamValue::Choice(c)) => c.as_str(),
            _ => default,
        }
    }

    pub fn set(&mut self, key: &str, v: ParamValue) {
        self.params.insert(key.to_string(), v);
    }

    /// Resolve entrance, fixed reading hold, and exit durations so entrance and exit
    /// never overlap and the viewer always gets readable hold time between them.
    pub fn timing_budget(&self, dur: f32) -> TimingBudget {
        let total = dur.max(0.05);
        let eff_dur = if self.duration_override > 0.05 { self.duration_override } else { total };
        let want_in = (eff_dur * self.in_frac.clamp(0.02, 1.0)).min(1.5).max(0.05);
        let want_out = if self.out_frac > 0.0 {
            (total * self.out_frac.clamp(0.0, 0.5)).min(0.6).max(0.01)
        } else {
            0.0
        };
        let want_hold = self.hold_sec.max(0.0);

        if want_in + want_hold + want_out <= total {
            return TimingBudget {
                in_dur: want_in,
                hold_dur: (total - want_in - want_out).max(0.0),
                out_dur: want_out,
            };
        }

        let min_in = want_in.min(0.18).min(total * 0.25).max(0.05);
        let min_out = if want_out > 0.0 {
            want_out.min(0.15).min(total * 0.20).max(0.01)
        } else {
            0.0
        };

        if want_hold + min_in + min_out <= total {
            let avail = total - want_hold;
            let extra_avail = (avail - min_in - min_out).max(0.0);
            let extra_in = (want_in - min_in).max(0.0);
            let extra_out = (want_out - min_out).max(0.0);
            let extra_sum = extra_in + extra_out;
            let (in_dur, out_dur) = if extra_sum > 1e-5 {
                let k = (extra_avail / extra_sum).min(1.0);
                (min_in + extra_in * k, min_out + extra_out * k)
            } else {
                (min_in, min_out)
            };
            TimingBudget {
                in_dur,
                hold_dur: (total - in_dur - out_dur).max(0.0),
                out_dur,
            }
        } else {
            TimingBudget {
                in_dur: min_in,
                hold_dur: (total - min_in - min_out).max(0.0),
                out_dur: min_out,
            }
        }
    }

    /// Propagate ONLY the fields that changed from `old` to `new` into `self`,
    /// preserving any field where `self` already diverged from `old` (custom override).
    pub fn propagate_diff(&mut self, old: &Style, new: &Style) {
        if old.font_family != new.font_family && self.font_family == old.font_family {
            self.font_family = new.font_family.clone();
        }
        if old.bold != new.bold && self.bold == old.bold {
            self.bold = new.bold;
        }
        if old.italic != new.italic && self.italic == old.italic {
            self.italic = new.italic;
        }
        if old.font_weight != new.font_weight && self.font_weight == old.font_weight {
            self.font_weight = new.font_weight;
        }
        if old.text_case != new.text_case && self.text_case == old.text_case {
            self.text_case = new.text_case;
        }
        if (old.size - new.size).abs() > 1e-4 && (self.size - old.size).abs() <= 1e-4 {
            self.size = new.size;
        }
        if old.fill != new.fill && self.fill == old.fill {
            self.fill = new.fill.clone();
        }
        if (old.opacity - new.opacity).abs() > 1e-4 && (self.opacity - old.opacity).abs() <= 1e-4 {
            self.opacity = new.opacity;
        }
        if old.stroke != new.stroke && self.stroke == old.stroke {
            self.stroke = new.stroke;
        }
        if old.shadow != new.shadow && self.shadow == old.shadow {
            self.shadow = new.shadow;
        }
        if old.align != new.align && self.align == old.align {
            self.align = new.align;
        }
        if (old.pos[0] - new.pos[0]).abs() > 1e-4 && (self.pos[0] - old.pos[0]).abs() <= 1e-4 {
            self.pos[0] = new.pos[0];
        }
        if (old.pos[1] - new.pos[1]).abs() > 1e-4 && (self.pos[1] - old.pos[1]).abs() <= 1e-4 {
            self.pos[1] = new.pos[1];
        }
        if (old.max_width_frac - new.max_width_frac).abs() > 1e-4
            && (self.max_width_frac - old.max_width_frac).abs() <= 1e-4
        {
            self.max_width_frac = new.max_width_frac;
        }
        if old.max_lines != new.max_lines && self.max_lines == old.max_lines {
            self.max_lines = new.max_lines;
        }
        if old.max_words_per_line != new.max_words_per_line && self.max_words_per_line == old.max_words_per_line {
            self.max_words_per_line = new.max_words_per_line;
        }
        if (old.letter_spacing - new.letter_spacing).abs() > 1e-4
            && (self.letter_spacing - old.letter_spacing).abs() <= 1e-4
        {
            self.letter_spacing = new.letter_spacing;
        }
        if (old.line_height - new.line_height).abs() > 1e-4 && (self.line_height - old.line_height).abs() <= 1e-4 {
            self.line_height = new.line_height;
        }
        if (old.in_frac - new.in_frac).abs() > 1e-4 && (self.in_frac - old.in_frac).abs() <= 1e-4 {
            self.in_frac = new.in_frac;
        }
        if (old.hold_sec - new.hold_sec).abs() > 1e-4 && (self.hold_sec - old.hold_sec).abs() <= 1e-4 {
            self.hold_sec = new.hold_sec;
        }
        if (old.out_frac - new.out_frac).abs() > 1e-4 && (self.out_frac - old.out_frac).abs() <= 1e-4 {
            self.out_frac = new.out_frac;
        }
        if (old.speed - new.speed).abs() > 1e-4 && (self.speed - old.speed).abs() <= 1e-4 {
            self.speed = new.speed;
        }
        if (old.duration_override - new.duration_override).abs() > 1e-4
            && (self.duration_override - old.duration_override).abs() <= 1e-4
        {
            self.duration_override = new.duration_override;
        }
        if old.curve != new.curve && self.curve == old.curve {
            self.curve = new.curve;
        }
        if old.anim_granularity != new.anim_granularity && self.anim_granularity == old.anim_granularity {
            self.anim_granularity = new.anim_granularity;
        }
        for (k, new_v) in &new.params {
            let old_v = old.params.get(k);
            if old_v != Some(new_v) && self.params.get(k) == old_v {
                self.params.insert(k.clone(), new_v.clone());
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParamKind {
    Float { min: f32, max: f32 },
    Bool,
    Color,
    Choice(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct ParamSpec {
    pub key: String,
    pub label: String,
    pub kind: ParamKind,
    pub default: ParamValue,
}

impl ParamSpec {
    pub fn float(key: &str, label: &str, min: f32, max: f32, default: f32) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: ParamKind::Float { min, max },
            default: ParamValue::Float(default),
        }
    }
    pub fn boolean(key: &str, label: &str, default: bool) -> Self {
        Self { key: key.into(), label: label.into(), kind: ParamKind::Bool, default: ParamValue::Bool(default) }
    }
    pub fn color(key: &str, label: &str, default: Color) -> Self {
        Self { key: key.into(), label: label.into(), kind: ParamKind::Color, default: ParamValue::Color(default) }
    }
    pub fn choice(key: &str, label: &str, options: &[&str], default: &str) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: ParamKind::Choice(options.iter().map(|s| s.to_string()).collect()),
            default: ParamValue::Choice(default.into()),
        }
    }
}
