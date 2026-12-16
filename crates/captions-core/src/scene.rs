//! Drawing surface handed to templates. Coordinates are px relative to the text anchor.

use crate::layout::{Bounds, GlyphPos, Layout};
use crate::project::{CueWord, WordStyleOverride};
use crate::style::{Color, Fill, Style};
use std::sync::Arc;
use tiny_skia::{
    BlendMode, FillRule, FilterQuality, GradientStop, LineCap, LinearGradient, Mask, Paint, Path, PathBuilder,
    PathSegment, Pixmap, PixmapPaint, Point, Rect, SpreadMode, Stroke, StrokeDash, Transform,
};

/// Per-glyph transform / look. Rotation and scale are about the glyph centre.
#[derive(Clone, Debug)]
pub struct GlyphXf {
    pub dx: f32,
    pub dy: f32,
    pub sx: f32,
    pub sy: f32,
    pub rot: f32,
    pub skew_x: f32,
    pub alpha: f32,
    pub fill_alpha: f32,
    pub blur: f32,
    /// Outline drawn on top of the fill: colour, width (px at 1080p), alpha.
    pub outline: Option<(Color, f32, f32)>,
    pub fill: Option<Fill>,
    pub shadow: bool,
}

impl Default for GlyphXf {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot: 0.0,
            skew_x: 0.0,
            alpha: 1.0,
            fill_alpha: 1.0,
            blur: 0.0,
            outline: None,
            fill: None,
            shadow: true,
        }
    }
}

impl GlyphXf {
    pub fn at(dx: f32, dy: f32, alpha: f32) -> Self {
        Self { dx, dy, alpha, ..Default::default() }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BlockXf {
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub rot: f32,
}

impl Default for BlockXf {
    fn default() -> Self {
        Self { dx: 0.0, dy: 0.0, scale: 1.0, rot: 0.0 }
    }
}

pub struct LayerOpts {
    pub blur: f32,
    pub alpha: f32,
    pub dx: f32,
    pub dy: f32,
    pub blend: BlendMode,
}

impl Default for LayerOpts {
    fn default() -> Self {
        Self { blur: 0.0, alpha: 1.0, dx: 0.0, dy: 0.0, blend: BlendMode::SourceOver }
    }
}

pub struct Scene<'a> {
    pub pm: Pixmap,
    pub style: &'a Style,
    pub layout: Arc<Layout>,
    pub text: &'a str,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
    /// Seconds into the cue.
    pub t: f32,
    /// `t * speed`.
    pub time: f32,
    pub dur: f32,
    /// Linear intro progress 0..1 (speed applied).
    pub p: f32,
    /// Optional word-level spoken timings (relative to cue start, seconds).
    pub word_timings: &'a [CueWord],
    /// Word indices skipped by the base template because they render with their own per-word template.
    pub skip_words: Vec<bool>,
    pub anchor: (f32, f32),
    pub block: BlockXf,
    pub fill_phase: f32,
    pub fill_override: Option<Fill>,
    clip: Option<Mask>,
}

pub fn rgba(c: Color, alpha: f32) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c[0], c[1], c[2], (c[3] as f32 * alpha.clamp(0.0, 1.0)).round() as u8)
}

fn solid_paint(c: Color, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, alpha));
    p.anti_alias = true;
    p
}

impl<'a> Scene<'a> {
    pub fn new(text: &'a str, style: &'a Style, w: u32, h: u32, t: f32, dur: f32) -> Scene<'a> {
        Self::new_with_words(text, style, &[], w, h, t, dur)
    }

    pub fn new_with_words(
        text: &'a str,
        style: &'a Style,
        word_timings: &'a [CueWord],
        w: u32,
        h: u32,
        t: f32,
        dur: f32,
    ) -> Scene<'a> {
        let layout = Layout::build_arc(text, style, w, h);
        let speed = style.speed.max(0.05);
        let time = t * speed;
        let eff_dur = if style.duration_override > 0.05 { style.duration_override } else { dur };
        let budget = style.timing_budget(dur);
        let raw_p = (time / budget.in_dur).clamp(0.0, 1.0);
        let curved = style.curve.eval(raw_p);
        let p = curved.clamp(0.0, 1.0);
        let overshoot_scale = if curved > 1.0 {
            1.0 + (curved - 1.0).min(0.6) * 0.22
        } else if curved < 0.0 {
            (1.0 + curved.max(-0.5) * 0.20).max(0.75)
        } else {
            1.0
        };
        Scene {
            pm: Pixmap::new(w, h).expect("canvas"),
            style,
            layout,
            text,
            w,
            h,
            scale: h as f32 / 1080.0,
            t,
            time,
            dur: eff_dur,
            p,
            word_timings,
            skip_words: Vec::new(),
            anchor: (style.pos[0] * w as f32, style.pos[1] * h as f32),
            block: BlockXf { scale: overshoot_scale, ..Default::default() },
            fill_phase: 0.0,
            fill_override: None,
            clip: None,
        }
    }

    /// True when exact spoken word-level timings are attached to this cue.
    pub fn has_word_timings(&self) -> bool {
        !self.word_timings.is_empty()
    }

    /// Progress `0.0..=1.0` for `word_idx` locked to its exact spoken `[start..end]` window,
    /// shaped by the word's own `full_style.curve`, `speed`, and `duration_override` when present.
    /// Falls back to `fallback` when no word timings are available.
    pub fn word_progress(&self, word_idx: usize, fallback: f32) -> f32 {
        let Some(w) = self.word_timings.get(word_idx) else {
            return fallback;
        };
        let (speed, dur_ov, curve) = if let Some(ref fs) = w.full_style {
            (fs.speed.max(0.05), fs.duration_override, Some(fs.curve))
        } else {
            (1.0, 0.0, None)
        };
        let span = if dur_ov > 0.05 { dur_ov } else { (w.end - w.start).max(0.10) };
        let raw = (((self.t - w.start) * speed) / span).clamp(0.0, 1.0);
        match curve {
            Some(c) if !c.is_linear() => c.eval(raw).clamp(0.0, 1.0),
            _ => raw,
        }
    }

    /// Progress `0.0..=1.0` for glyph `g` distributed evenly across its spoken word's `[start..end]`,
    /// shaped by the word's own `full_style.curve` and `speed` when present.
    pub fn glyph_progress(&self, g: &GlyphPos, fallback: f32) -> f32 {
        let Some(w) = self.word_timings.get(g.word) else {
            return fallback;
        };
        let (speed, dur_ov, curve) = if let Some(ref fs) = w.full_style {
            (fs.speed.max(0.05), fs.duration_override, Some(fs.curve))
        } else {
            (1.0, 0.0, None)
        };
        let mut first = usize::MAX;
        let mut count = 0usize;
        for other in &self.layout.glyphs {
            if !other.is_space && other.word == g.word {
                if other.vis < first {
                    first = other.vis;
                }
                count += 1;
            }
        }
        let span = if dur_ov > 0.05 { dur_ov } else { (w.end - w.start).max(0.08) };
        let raw = if count <= 1 || first == usize::MAX {
            (((self.t - w.start) * speed) / span).clamp(0.0, 1.0)
        } else {
            let local_idx = g.vis.saturating_sub(first).min(count - 1);
            let frac0 = local_idx as f32 / count as f32;
            let g_start = w.start + frac0 * span * 0.72;
            let g_dur = (span * 0.35).max(0.06);
            (((self.t - g_start) * speed) / g_dur).clamp(0.0, 1.0)
        };
        match curve {
            Some(c) if !c.is_linear() => c.eval(raw).clamp(0.0, 1.0),
            _ => raw,
        }
    }

    /// Returns `0.0..=1.0` indicating whether `word_idx` is currently being spoken.
    pub fn word_active(&self, word_idx: usize, total_words: usize) -> f32 {
        if let Some(w) = self.word_timings.get(word_idx) {
            let end = w.end.max(w.start + 0.12);
            if self.t >= w.start && self.t <= end {
                let in_ramp = ((self.t - w.start) / 0.06).clamp(0.0, 1.0);
                let out_ramp = ((end - self.t) / 0.06).clamp(0.0, 1.0);
                return in_ramp.min(out_ramp).max(0.35);
            }
            return 0.0;
        }
        if total_words == 0 {
            return 0.0;
        }
        let slot = 1.0 / total_words as f32;
        let start = word_idx as f32 * slot;
        let end = start + slot;
        if self.p >= start && self.p <= end {
            1.0
        } else {
            0.0
        }
    }

    /// True if `word_idx` has explicit manual emphasis enabled.
    pub fn word_is_emphasized(&self, word_idx: usize) -> bool {
        self.word_timings.get(word_idx).is_some_and(|w| w.emphasis)
    }

    /// Optional per-word style override for `word_idx`.
    pub fn word_override(&self, word_idx: usize) -> Option<&'a WordStyleOverride> {
        self.word_timings
            .get(word_idx)
            .map(|w| &w.style)
            .filter(|st| !st.is_empty())
    }

    pub fn size(&self) -> f32 {
        self.layout.size
    }

    pub fn layout_for(&self, text: &str) -> Arc<Layout> {
        Layout::build_arc(text, self.style, self.w, self.h)
    }

    pub fn layout_with_style(&self, text: &str, style: &Style) -> Arc<Layout> {
        Layout::build_arc(text, style, self.w, self.h)
    }

    /// Draw a crisp antialiased rounded rectangle (anchor-relative coordinates).
    pub fn fill_rounded_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        color: Color,
        alpha: f32,
    ) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        let w = x1 - x0;
        let h = y1 - y0;
        if w < 0.5 || h < 0.5 || alpha <= 0.001 {
            return;
        }
        let r = radius.clamp(0.0, (w * 0.5).min(h * 0.5));
        let k = r * 0.552_284_8;
        let mut pb = PathBuilder::new();
        pb.move_to(x0 + r, y0);
        pb.line_to(x1 - r, y0);
        pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
        pb.line_to(x1, y1 - r);
        pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
        pb.line_to(x0 + r, y1);
        pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
        pb.line_to(x0, y0 + r);
        pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
        pb.close();
        if let Some(path) = pb.finish() {
            let paint = solid_paint(color, alpha);
            self.pm.fill_path(&path, &paint, FillRule::Winding, self.base(), self.clip.as_ref());
        }
    }

    /// Stroke a crisp antialiased rounded rectangle (anchor-relative coordinates).
    pub fn stroke_rounded_rect(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        color: Color,
        width: f32,
        alpha: f32,
    ) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        let w = x1 - x0;
        let h = y1 - y0;
        if w < 0.5 || h < 0.5 || alpha <= 0.001 || width <= 0.05 {
            return;
        }
        let r = radius.clamp(0.0, (w * 0.5).min(h * 0.5));
        let k = r * 0.552_284_8;
        let mut pb = PathBuilder::new();
        pb.move_to(x0 + r, y0);
        pb.line_to(x1 - r, y0);
        pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
        pb.line_to(x1, y1 - r);
        pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
        pb.line_to(x0 + r, y1);
        pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
        pb.line_to(x0, y0 + r);
        pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
        pb.close();
        if let Some(path) = pb.finish() {
            let paint = solid_paint(color, alpha);
            let stroke = Stroke { width, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
            self.pm.stroke_path(&path, &paint, &stroke, self.base(), self.clip.as_ref());
        }
    }

    /// Fill a closed polygon given in anchor-relative coordinates.
    pub fn fill_polygon(&mut self, pts: &[(f32, f32)], color: Color, alpha: f32) {
        if pts.len() < 3 || alpha <= 0.001 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            pb.line_to(p.0, p.1);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let paint = solid_paint(color, alpha);
            self.pm.fill_path(&path, &paint, FillRule::Winding, self.base(), self.clip.as_ref());
        }
    }

    /// Modulate the current pixmap's premultiplied RGBA by a smooth radial spotlight centered at
    /// `(cx, cy)` (anchor-relative px), illuminating within `inner_r..outer_r` and keeping `ambient`
    /// visibility outside the beam.
    pub fn apply_spotlight_mask(&mut self, cx: f32, cy: f32, inner_r: f32, outer_r: f32, ambient: f32) {
        let w = self.w as usize;
        let h = self.h as usize;
        let ax = self.anchor.0 + self.block.dx + cx * self.block.scale;
        let ay = self.anchor.1 + self.block.dy + cy * self.block.scale;
        let r0 = inner_r.max(1.0);
        let r1 = outer_r.max(r0 + 1.0);
        let inv_span = 1.0 / (r1 - r0);
        let amb = ambient.clamp(0.0, 1.0);
        let data = self.pm.data_mut();
        for y in 0..h {
            let dy = y as f32 - ay;
            let dy2 = dy * dy;
            let row = y * w * 4;
            for x in 0..w {
                let idx = row + x * 4;
                if data[idx + 3] == 0 {
                    continue;
                }
                let dx = x as f32 - ax;
                let dist = (dx * dx + dy2).sqrt();
                let u = ((dist - r0) * inv_span).clamp(0.0, 1.0);
                let smooth = 1.0 - (u * u * (3.0 - 2.0 * u));
                let factor = amb + (1.0 - amb) * smooth;
                data[idx] = (data[idx] as f32 * factor).round() as u8;
                data[idx + 1] = (data[idx + 1] as f32 * factor).round() as u8;
                data[idx + 2] = (data[idx + 2] as f32 * factor).round() as u8;
                data[idx + 3] = (data[idx + 3] as f32 * factor).round() as u8;
            }
        }
    }

    fn base(&self) -> Transform {
        Transform::from_translate(self.anchor.0 + self.block.dx, self.anchor.1 + self.block.dy)
            .pre_rotate(self.block.rot)
            .pre_scale(self.block.scale, self.block.scale)
    }

    /// Restrict drawing to a rect (anchor-relative px). `None` clears.
    pub fn set_clip(&mut self, rect: Option<(f32, f32, f32, f32)>) {
        self.clip = rect.and_then(|(x0, y0, x1, y1)| {
            let (x0, x1) = (x0.min(x1), x0.max(x1));
            let (y0, y1) = (y0.min(y1), y0.max(y1));
            let r = Rect::from_ltrb(
                x0 + self.anchor.0,
                y0 + self.anchor.1,
                (x1 + self.anchor.0).max(x0 + self.anchor.0 + 0.01),
                (y1 + self.anchor.1).max(y0 + self.anchor.1 + 0.01),
            )?;
            let mut m = Mask::new(self.w, self.h)?;
            m.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
            Some(m)
        });
        if rect.is_some() && self.clip.is_none() {
            // degenerate rect: clip everything
            let mut m = Mask::new(self.w, self.h).expect("mask");
            m.clear();
            self.clip = Some(m);
        }
    }

    fn canvas_bounds(&self) -> Bounds {
        let b = self.layout.bounds;
        Bounds {
            x0: b.x0 + self.anchor.0,
            y0: b.y0 + self.anchor.1,
            x1: b.x1 + self.anchor.0,
            y1: b.y1 + self.anchor.1,
        }
    }

    fn fill_paint(&self, fill: &Fill, alpha: f32) -> Paint<'static> {
        match fill {
            Fill::Solid(c) => solid_paint(*c, alpha),
            Fill::Gradient { stops, angle_deg } => {
                if stops.len() < 2 {
                    return solid_paint(stops.first().copied().unwrap_or([255; 4]), alpha);
                }
                let b = self.canvas_bounds();
                let a = angle_deg.to_radians();
                let dir = (a.cos(), a.sin());
                let half = 0.5 * (dir.0.abs() * b.w() + dir.1.abs() * b.h()).max(1.0);
                let shift = self.fill_phase * 2.0 * half;
                let c = (b.cx(), b.cy());
                let p0 = Point::from_xy(c.0 - dir.0 * (half - shift), c.1 - dir.1 * (half - shift));
                let p1 = Point::from_xy(c.0 + dir.0 * (half + shift), c.1 + dir.1 * (half + shift));
                let n = stops.len();
                let gs: Vec<GradientStop> =
                    stops.iter().enumerate().map(|(i, c)| GradientStop::new(i as f32 / (n - 1) as f32, rgba(*c, alpha))).collect();
                match LinearGradient::new(p0, p1, gs, SpreadMode::Repeat, Transform::identity()) {
                    Some(shader) => {
                        let mut p = Paint::default();
                        p.shader = shader;
                        p.anti_alias = true;
                        p
                    }
                    None => solid_paint(stops[0], alpha),
                }
            }
        }
    }

    fn glyph_path(&self, g: &GlyphPos, xf: &GlyphXf) -> Option<Path> {
        let shape = g.shape.path.as_ref()?;
        let mut t = self
            .base()
            .pre_translate(xf.dx, xf.dy)
            .pre_translate(g.cx, g.cy)
            .pre_rotate(xf.rot)
            .pre_scale(xf.sx, xf.sy);
        let skew = xf.skew_x + if self.style.italic { -0.20 } else { 0.0 };
        if skew.abs() > 1e-4 {
            t = t.pre_concat(Transform::from_skew(skew, 0.0));
        }
        let t = t
            .pre_translate(-g.cx, -g.cy)
            .pre_translate(g.x, g.y)
            .pre_scale(g.size, g.size);
        shape.clone().transform(t)
    }

    /// True when `word_idx` is delegated to its own per-word template and should be skipped by the base template.
    pub fn is_word_skipped(&self, word_idx: usize) -> bool {
        self.skip_words.get(word_idx).copied().unwrap_or(false)
    }

    /// Draw one glyph with the style's fill / stroke / shadow, automatically applying any per-word style override.
    pub fn draw_glyph(&mut self, g: &GlyphPos, xf: &GlyphXf) {
        if xf.alpha <= 0.002 || g.is_space || self.is_word_skipped(g.word) {
            return;
        }
        let ov = self.word_override(g.word);
        let full = self.word_timings.get(g.word).and_then(|w| w.full_style.as_ref());
        if ov.is_some() || full.is_some() {
            let mut merged = xf.clone();
            if let Some(fs) = full {
                if fs.fill != self.style.fill {
                    merged.fill = Some(fs.fill.clone());
                }
                if (fs.opacity - self.style.opacity).abs() > 1e-3 {
                    let ratio = if self.style.opacity > 1e-3 { fs.opacity / self.style.opacity } else { fs.opacity };
                    merged.alpha *= ratio.clamp(0.0, 1.0);
                }
                if fs.italic && !self.style.italic {
                    merged.skew_x += -0.20;
                }
                merged.dx += (fs.pos[0] - self.style.pos[0]) * self.w as f32;
                merged.dy += (fs.pos[1] - self.style.pos[1]) * self.h as f32;
                // Apply subtle curve overshoot/anticipation scale directly to this word
                if !fs.curve.is_linear() {
                    if let Some(w) = self.word_timings.get(g.word) {
                        let span = if fs.duration_override > 0.05 { fs.duration_override } else { (w.end - w.start).max(0.10) };
                        let raw = (((self.t - w.start) * fs.speed.max(0.05)) / span).clamp(0.0, 1.0);
                        let ev = fs.curve.eval(raw);
                        if ev > 1.0 {
                            let s = 1.0 + (ev - 1.0).min(0.6) * 0.22;
                            merged.sx *= s;
                            merged.sy *= s;
                        } else if ev < 0.0 {
                            let s = (1.0 + ev.max(-0.5) * 0.20).max(0.75);
                            merged.sx *= s;
                            merged.sy *= s;
                        }
                    }
                }
            }
            if let Some(ov) = ov {
                if let Some(c) = ov.color {
                    merged.fill = Some(Fill::Solid(c));
                }
                if let Some(sc) = ov.scale {
                    merged.sx *= sc;
                    merged.sy *= sc;
                }
                if let Some(deg) = ov.rot_deg {
                    merged.rot += deg.to_radians();
                }
                merged.dx += ov.dx * self.scale;
                merged.dy += ov.dy * self.scale;
            }
            self.draw_glyph_direct(g, &merged);
        } else {
            self.draw_glyph_direct(g, xf);
        }
    }

    /// Draw one glyph directly without merging `word_override` (used by templates that apply per-word layout/overrides themselves).
    pub fn draw_glyph_direct(&mut self, g: &GlyphPos, xf: &GlyphXf) {
        if xf.alpha <= 0.002 || g.is_space {
            return;
        }
        let Some(path) = self.glyph_path(g, xf) else { return };
        let master_alpha = xf.alpha * self.style.opacity.clamp(0.0, 1.0);
        if master_alpha <= 0.002 {
            return;
        }
        let mut xf_eff = xf.clone();
        xf_eff.alpha = master_alpha;
        if xf_eff.blur > 0.6 {
            self.draw_blurred(&path, &xf_eff);
            return;
        }
        let fill = xf_eff.fill.clone().or_else(|| self.fill_override.clone()).unwrap_or_else(|| self.style.fill.clone());
        let paint = self.fill_paint(&fill, xf_eff.alpha * xf_eff.fill_alpha);
        self.paint_path(&path, &xf_eff, &paint);
    }

    fn paint_path(&mut self, path: &Path, xf: &GlyphXf, fill_paint: &Paint<'static>) {
        let scale = self.scale * self.block.scale;
        let mask = self.clip.as_ref();
        if xf.shadow {
            if let Some(sh) = self.style.shadow {
                let sh_alpha = xf.alpha * xf.fill_alpha * sh.opacity.clamp(0.0, 1.0);
                if sh_alpha > 0.002 {
                    if let Some(sp) = path.clone().transform(Transform::from_translate(sh.dx * scale, sh.dy * scale)) {
                        let sh_blur = sh.blur * scale;
                        if sh_blur > 0.6 {
                            let b = sp.bounds();
                            let pad = sh_blur * 2.4 + 4.0;
                            let x0 = (b.left() - pad).floor().max(0.0) as i32;
                            let y0 = (b.top() - pad).floor().max(0.0) as i32;
                            let x1 = ((b.right() + pad).ceil() as i32).min(self.w as i32);
                            let y1 = ((b.bottom() + pad).ceil() as i32).min(self.h as i32);
                            if x1 > x0 && y1 > y0 {
                                if let Some(mut sub) = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32) {
                                    if let Some(local) = sp.transform(Transform::from_translate(-x0 as f32, -y0 as f32)) {
                                        sub.fill_path(&local, &solid_paint(sh.color, sh_alpha), FillRule::Winding, Transform::identity(), None);
                                        blur_pixmap(&mut sub, sh_blur);
                                        self.pm.draw_pixmap(x0, y0, sub.as_ref(), &PixmapPaint::default(), Transform::identity(), mask);
                                    }
                                }
                            }
                        } else {
                            self.pm.fill_path(&sp, &solid_paint(sh.color, sh_alpha), FillRule::Winding, Transform::identity(), mask);
                        }
                    }
                }
            }
        }
        // Outer stroke sits behind the fill
        if let Some(st) = self.style.stroke {
            if st.origin == crate::style::StrokeOrigin::Outer {
                let s = Stroke { width: st.width * 2.0 * scale, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                self.pm.stroke_path(path, &solid_paint(st.color, xf.alpha * xf.fill_alpha), &s, Transform::identity(), mask);
            }
        }
        if xf.fill_alpha > 0.002 {
            self.pm.fill_path(path, fill_paint, FillRule::Winding, Transform::identity(), mask);
            // Extra optical weight thickening for ExtraBold (800) / Black (900)
            if self.style.font_weight >= 800 {
                let extra_w = ((self.style.font_weight - 700) as f32 / 200.0) * 2.2 * scale;
                let s = Stroke { width: extra_w, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                self.pm.stroke_path(path, fill_paint, &s, Transform::identity(), mask);
            }
        }
        // Center or Inner stroke drawn on top of the fill
        if let Some(st) = self.style.stroke {
            match st.origin {
                crate::style::StrokeOrigin::Outer => {}
                crate::style::StrokeOrigin::Center => {
                    let s = Stroke { width: st.width * scale, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                    self.pm.stroke_path(path, &solid_paint(st.color, xf.alpha * xf.fill_alpha), &s, Transform::identity(), mask);
                }
                crate::style::StrokeOrigin::Inner => {
                    if let Some(mut inner_mask) = Mask::new(self.w, self.h) {
                        inner_mask.fill_path(path, FillRule::Winding, true, Transform::identity());
                        if let Some(outer_clip) = mask {
                            let dst = inner_mask.data_mut();
                            let src = outer_clip.data();
                            for (d, s) in dst.iter_mut().zip(src.iter()) {
                                *d = ((*d as u16 * *s as u16) / 255) as u8;
                            }
                        }
                        let s = Stroke { width: st.width * 2.0 * scale, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
                        self.pm.stroke_path(path, &solid_paint(st.color, xf.alpha * xf.fill_alpha), &s, Transform::identity(), Some(&inner_mask));
                    }
                }
            }
        }
        if let Some((c, w, a)) = xf.outline {
            let s = Stroke { width: w * scale, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
            self.pm.stroke_path(path, &solid_paint(c, xf.alpha * a), &s, Transform::identity(), mask);
        }
    }

    fn draw_blurred(&mut self, path: &Path, xf: &GlyphXf) {
        let b = path.bounds();
        let pad = xf.blur * 2.5 + 4.0;
        let x0 = (b.left() - pad).floor().max(0.0) as i32;
        let y0 = (b.top() - pad).floor().max(0.0) as i32;
        let x1 = ((b.right() + pad).ceil() as i32).min(self.w as i32);
        let y1 = ((b.bottom() + pad).ceil() as i32).min(self.h as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (sw, sh) = ((x1 - x0) as u32, (y1 - y0) as u32);
        let Some(mut sub) = Pixmap::new(sw, sh) else { return };
        let Some(local) = path.clone().transform(Transform::from_translate(-x0 as f32, -y0 as f32)) else { return };
        let fill = xf.fill.clone().or_else(|| self.fill_override.clone()).unwrap_or_else(|| self.style.fill.clone());
        let paint = solid_paint(fill.first_color(), xf.alpha * xf.fill_alpha);
        let scale = self.scale * self.block.scale;
        if xf.shadow {
            if let Some(sh) = self.style.shadow {
                if let Some(sp) = local.clone().transform(Transform::from_translate(sh.dx * scale, sh.dy * scale)) {
                    sub.fill_path(&sp, &solid_paint(sh.color, xf.alpha * xf.fill_alpha), FillRule::Winding, Transform::identity(), None);
                }
            }
        }
        sub.fill_path(&local, &paint, FillRule::Winding, Transform::identity(), None);
        blur_pixmap(&mut sub, xf.blur);
        self.pm.draw_pixmap(x0, y0, sub.as_ref(), &PixmapPaint::default(), Transform::identity(), self.clip.as_ref());
    }

    /// Stroke the first `progress` (0..1) of every contour of a glyph outline ("write-on").
    pub fn stroke_glyph_progress(&mut self, g: &GlyphPos, xf: &GlyphXf, progress: f32, width: f32, color: Color, alpha: f32) {
        if progress <= 0.0 || g.is_space {
            return;
        }
        let Some(path) = self.glyph_path(g, xf) else { return };
        let total = max_contour_length(&path);
        let len = total * progress.clamp(0.0, 1.0);
        let scale = self.scale * self.block.scale;
        let mut stroke = Stroke { width: width * scale, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        if progress < 0.999 {
            stroke.dash = StrokeDash::new(vec![len.max(0.01), total * 2.0 + 10.0], 0.0);
        }
        self.pm.stroke_path(&path, &solid_paint(color, alpha), &stroke, Transform::identity(), self.clip.as_ref());
    }

    /// Fill an anchor-relative rect.
    pub fn fill_rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: Color, alpha: f32) {
        let (xa, xb) = (x0.min(x1), x0.max(x1));
        let (ya, yb) = (y0.min(y1), y0.max(y1));
        if xb - xa < 0.01 || yb - ya < 0.01 || alpha <= 0.002 {
            return;
        }
        if let Some(r) = Rect::from_ltrb(xa, ya, xb, yb) {
            let mut p = solid_paint(color, alpha);
            p.anti_alias = false;
            self.pm.fill_path(&PathBuilder::from_rect(r), &p, FillRule::Winding, self.base(), self.clip.as_ref());
        }
    }

    /// Stroke a polyline given in anchor-relative px.
    pub fn stroke_points(&mut self, pts: &[(f32, f32)], color: Color, width: f32, alpha: f32) {
        if pts.len() < 2 {
            return;
        }
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            pb.line_to(p.0, p.1);
        }
        let Some(path) = pb.finish() else { return };
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        self.pm.stroke_path(&path, &solid_paint(color, alpha), &stroke, self.base(), self.clip.as_ref());
    }

    /// Render `f` onto a transparent layer, then composite it (optionally blurred / offset / blended).
    pub fn layer<F: FnOnce(&mut Scene<'a>)>(&mut self, opts: LayerOpts, f: F) {
        let Some(mut fresh) = Pixmap::new(self.w, self.h) else { return };
        std::mem::swap(&mut self.pm, &mut fresh);
        f(self);
        let mut layer = std::mem::replace(&mut self.pm, fresh);
        if opts.blur > 0.6 {
            blur_pixmap(&mut layer, opts.blur);
        }
        let paint = PixmapPaint { opacity: opts.alpha.clamp(0.0, 1.0), blend_mode: opts.blend, quality: FilterQuality::Nearest };
        self.pm.draw_pixmap(opts.dx.round() as i32, opts.dy.round() as i32, layer.as_ref(), &paint, Transform::identity(), None);
    }

    /// Draw every glyph through `f` (return `None` to skip).
    pub fn draw_each<F: FnMut(&GlyphPos) -> Option<GlyphXf>>(&mut self, mut f: F) {
        let layout = Arc::clone(&self.layout);
        for g in &layout.glyphs {
            if let Some(xf) = f(g) {
                self.draw_glyph(g, &xf);
            }
        }
    }

    pub fn draw_all(&mut self, xf: &GlyphXf) {
        self.draw_each(|_| Some(xf.clone()));
    }
}

fn max_contour_length(path: &Path) -> f32 {
    let mut best = 0.0f32;
    let mut cur = 0.0f32;
    let mut last = Point::zero();
    let mut start = Point::zero();
    let d = |a: Point, b: Point| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => {
                best = best.max(cur);
                cur = 0.0;
                last = p;
                start = p;
            }
            PathSegment::LineTo(p) => {
                cur += d(last, p);
                last = p;
            }
            PathSegment::QuadTo(c, p) => {
                let mut prev = last;
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    let u = 1.0 - t;
                    let q = Point::from_xy(u * u * last.x + 2.0 * u * t * c.x + t * t * p.x, u * u * last.y + 2.0 * u * t * c.y + t * t * p.y);
                    cur += d(prev, q);
                    prev = q;
                }
                last = p;
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let mut prev = last;
                for i in 1..=10 {
                    let t = i as f32 / 10.0;
                    let u = 1.0 - t;
                    let q = Point::from_xy(
                        u * u * u * last.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * p.x,
                        u * u * u * last.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * p.y,
                    );
                    cur += d(prev, q);
                    prev = q;
                }
                last = p;
            }
            PathSegment::Close => {
                cur += d(last, start);
                last = start;
            }
        }
    }
    best.max(cur).max(1.0)
}

/// Approximate gaussian blur (three box passes) on a premultiplied pixmap. `radius` ≈ sigma·1.7 in px.
/// Restricts work to the tight non-zero bounding box padded by `3 * r` for large speedups on sparse frames.
pub fn blur_pixmap(pm: &mut Pixmap, radius: f32) {
    let r = ((radius * 0.58).round() as usize).max(1);
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    if w == 0 || h == 0 {
        return;
    }
    let data = pm.data_mut();

    // Find tight non-zero pixel bounds (captions typically cover <15% of a 1080p frame).
    let mut min_x = w;
    let mut max_x = 0usize;
    let mut min_y = h;
    let mut max_y = 0usize;
    for y in 0..h {
        let row = &data[y * w * 4..(y + 1) * w * 4];
        let mut row_first = w;
        let mut row_last = 0usize;
        // Fast scan in 32-byte (8-pixel) blocks to skip empty rows quickly.
        let mut bx = 0usize;
        while bx + 8 <= w {
            let off = bx * 4;
            let a = u64::from_ne_bytes(row[off..off + 8].try_into().unwrap())
                | u64::from_ne_bytes(row[off + 8..off + 16].try_into().unwrap())
                | u64::from_ne_bytes(row[off + 16..off + 24].try_into().unwrap())
                | u64::from_ne_bytes(row[off + 24..off + 32].try_into().unwrap());
            if a != 0 {
                for x in bx..bx + 8 {
                    let p = x * 4;
                    if u32::from_ne_bytes(row[p..p + 4].try_into().unwrap()) != 0 {
                        row_first = x;
                        break;
                    }
                }
                break;
            }
            bx += 8;
        }
        if row_first == w {
            for x in bx..w {
                let p = x * 4;
                if u32::from_ne_bytes(row[p..p + 4].try_into().unwrap()) != 0 {
                    row_first = x;
                    break;
                }
            }
        }
        if row_first < w {
            for x in (row_first..w).rev() {
                let p = x * 4;
                if u32::from_ne_bytes(row[p..p + 4].try_into().unwrap()) != 0 {
                    row_last = x;
                    break;
                }
            }
            if y < min_y {
                min_y = y;
            }
            max_y = y;
            if row_first < min_x {
                min_x = row_first;
            }
            if row_last > max_x {
                max_x = row_last;
            }
        }
    }
    if min_y >= h {
        return;
    }

    let pad = r * 3;
    let x0 = min_x.saturating_sub(pad);
    let y0 = min_y.saturating_sub(pad);
    let x1 = (max_x + 1 + pad).min(w);
    let y1 = (max_y + 1 + pad).min(h);
    let bw = x1 - x0;
    let bh = y1 - y0;

    let mut acc = vec![0u32; bw * 4];
    if bw == w && bh == h {
        let mut tmp = vec![0u8; data.len()];
        for _ in 0..3 {
            box_pass_h(data, &mut tmp, w, h, r);
            box_pass_v(&tmp, data, w, h, r, &mut acc);
        }
        return;
    }

    let mut sub = vec![0u8; bw * bh * 4];
    let mut tmp = vec![0u8; bw * bh * 4];
    for y in 0..bh {
        let src_off = ((y0 + y) * w + x0) * 4;
        let dst_off = y * bw * 4;
        sub[dst_off..dst_off + bw * 4].copy_from_slice(&data[src_off..src_off + bw * 4]);
    }
    for _ in 0..3 {
        box_pass_h(&sub, &mut tmp, bw, bh, r);
        box_pass_v(&tmp, &mut sub, bw, bh, r, &mut acc);
    }
    for y in 0..bh {
        let dst_off = ((y0 + y) * w + x0) * 4;
        let src_off = y * bw * 4;
        data[dst_off..dst_off + bw * 4].copy_from_slice(&sub[src_off..src_off + bw * 4]);
    }
}

#[inline]
fn box_pass_h(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let d = (2 * r + 1) as u64;
    let inv = ((1u64 << 24) + d - 1) / d;
    let row_bytes = w * 4;
    let init_end = r.min(w - 1);
    for y in 0..h {
        let srow = &src[y * row_bytes..(y + 1) * row_bytes];
        let drow = &mut dst[y * row_bytes..(y + 1) * row_bytes];
        let (mut s0, mut s1, mut s2, mut s3) = (0u32, 0u32, 0u32, 0u32);
        for i in 0..=init_end {
            let p = i * 4;
            s0 += srow[p] as u32;
            s1 += srow[p + 1] as u32;
            s2 += srow[p + 2] as u32;
            s3 += srow[p + 3] as u32;
        }
        for x in 0..w {
            let dp = x * 4;
            drow[dp] = ((s0 as u64 * inv) >> 24) as u8;
            drow[dp + 1] = ((s1 as u64 * inv) >> 24) as u8;
            drow[dp + 2] = ((s2 as u64 * inv) >> 24) as u8;
            drow[dp + 3] = ((s3 as u64 * inv) >> 24) as u8;
            let add_i = x + r + 1;
            if add_i < w {
                let ap = add_i * 4;
                s0 += srow[ap] as u32;
                s1 += srow[ap + 1] as u32;
                s2 += srow[ap + 2] as u32;
                s3 += srow[ap + 3] as u32;
            }
            if x >= r {
                let sp = (x - r) * 4;
                s0 -= srow[sp] as u32;
                s1 -= srow[sp + 1] as u32;
                s2 -= srow[sp + 2] as u32;
                s3 -= srow[sp + 3] as u32;
            }
        }
    }
}

/// Row-major vertical box blur pass for sequential cache-friendly memory access and SIMD auto-vectorization.
#[inline]
fn box_pass_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, acc: &mut [u32]) {
    let d = (2 * r + 1) as u64;
    let inv = ((1u64 << 24) + d - 1) / d;
    let stride = w * 4;
    let init_end = r.min(h - 1);
    acc[..stride].fill(0);
    for i in 0..=init_end {
        let srow = &src[i * stride..(i + 1) * stride];
        for (a, &s) in acc[..stride].iter_mut().zip(srow.iter()) {
            *a += s as u32;
        }
    }
    for y in 0..h {
        let drow = &mut dst[y * stride..(y + 1) * stride];
        for (out, &a) in drow.iter_mut().zip(acc[..stride].iter()) {
            *out = ((a as u64 * inv) >> 24) as u8;
        }
        let add_i = y + r + 1;
        if add_i < h {
            let arow = &src[add_i * stride..(add_i + 1) * stride];
            for (a, &s) in acc[..stride].iter_mut().zip(arow.iter()) {
                *a += s as u32;
            }
        }
        if y >= r {
            let srow = &src[(y - r) * stride..(y - r + 1) * stride];
            for (a, &s) in acc[..stride].iter_mut().zip(srow.iter()) {
                *a -= s as u32;
            }
        }
    }
}
