//! Frame rendering entry points (single source of truth for previews, cards and export).

use crate::project::CueWord;
use crate::scene::Scene;
use crate::style::{AnimGranularity, Fill, Style};
use crate::templates::TemplateDef;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

fn text_variants(def: &TemplateDef, text: &str) -> Vec<String> {
    if def.id == "strike_replace" {
        match text.split_once('|') {
            Some((a, b)) => vec![a.trim().into(), b.trim().into()],
            None => vec![text.into()],
        }
    } else if def.id == "rotating_word" {
        match (text.find('['), text.find(']')) {
            (Some(a), Some(b)) if a < b => {
                let options: Vec<_> = text[a + 1..b].split('|').map(str::trim).filter(|s| !s.is_empty()).collect();
                if options.is_empty() {
                    text.split_whitespace().map(str::to_string).collect()
                } else {
                    options.into_iter().map(|option| format!("{}{}{}", &text[..a], option, &text[b + 1..])).collect()
                }
            }
            _ => text.split_whitespace().map(str::to_string).collect(),
        }
    } else {
        vec![text.into()]
    }
}

/// Check each visible text variant against the configured line and word limits.
pub fn text_fits(def: &TemplateDef, text: &str, style: &Style, w: u32, h: u32) -> bool {
    text_variants(def, text).iter().all(|s| !crate::layout::Layout::build(s, style, w, h).overflow)
}

/// Validate all text variants before exporting so missing glyphs are not silently omitted.
pub fn validate_text(def: &TemplateDef, text: &str, style: &Style, w: u32, h: u32) -> Result<(), String> {
    use unicode_general_category::{get_general_category, GeneralCategory};
    let mut missing = std::collections::BTreeSet::new();
    let mut overflow = false;
    for variant in text_variants(def, text) {
        let layout = crate::layout::Layout::build(&variant, style, w, h);
        overflow |= layout.overflow;
        for glyph in layout.glyphs {
            let ch = glyph.ch;
            let selector = ('\u{fe00}'..='\u{fe0f}').contains(&ch) || ('\u{e0100}'..='\u{e01ef}').contains(&ch);
            if glyph.missing && !ch.is_whitespace() && !ch.is_control() && !selector && get_general_category(ch) != GeneralCategory::Format {
                missing.insert(ch);
            }
        }
    }
    if !missing.is_empty() {
        let codes = missing.iter().map(|ch| format!("U+{:04X}", *ch as u32)).collect::<Vec<_>>().join(", ");
        return Err(format!("no outline font available for {codes}; install a compatible font or edit the text"));
    }
    if overflow {
        return Err("text exceeds the line or words-per-line limit; split the cue or adjust the limits".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub fps: f32,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self { width: 1920, height: 1080, fps: 30.0 }
    }
}

pub fn frame_count(dur: f32, fps: f32) -> usize {
    ((dur * fps).round() as usize).max(1)
}

/// Render one frame at time `t` (seconds into a cue of length `dur`). Premultiplied RGBA.
pub fn render_frame(def: &TemplateDef, text: &str, style: &Style, w: u32, h: u32, t: f32, dur: f32) -> Pixmap {
    render_frame_with_words(def, text, style, &[], w, h, t, dur)
}

fn word_needs_separate_pass(cw: &CueWord, cue_def: &TemplateDef, cue_style: &Style) -> bool {
    if cw.style.template.as_deref().is_some_and(|id| id != cue_def.id) {
        return true;
    }
    if let Some(ref fs) = cw.full_style {
        if fs.font_family != cue_style.font_family
            || (fs.size - cue_style.size).abs() > 0.5
            || fs.text_case != cue_style.text_case
            || fs.bold != cue_style.bold
            || fs.stroke != cue_style.stroke
            || fs.shadow != cue_style.shadow
        {
            return true;
        }
    }
    false
}

/// Render one frame synced to exact word-level spoken timings (relative to cue start).
pub fn render_frame_with_words(
    def: &TemplateDef,
    text: &str,
    style: &Style,
    words: &[CueWord],
    w: u32,
    h: u32,
    t: f32,
    dur: f32,
) -> Pixmap {
    let by_word = style.anim_granularity == AnimGranularity::ByWord;
    let synthesized_words: Vec<CueWord> = if by_word && words.is_empty() {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        let n = tokens.len().max(1) as f32;
        let span = (dur * 0.85).max(0.2);
        let step = span / n;
        tokens
            .into_iter()
            .enumerate()
            .map(|(i, tok)| CueWord {
                word: tok.to_string(),
                start: i as f32 * step,
                end: ((i as f32 + 1.0) * step).min(dur),
                emphasis: false,
                style: Default::default(),
                full_style: None,
            })
            .collect()
    } else {
        Vec::new()
    };
    let eff_words: &[CueWord] = if !words.is_empty() { words } else { &synthesized_words };

    let separate_flags: Vec<bool> = if by_word && !eff_words.is_empty() {
        vec![true; eff_words.len()]
    } else {
        eff_words
            .iter()
            .map(|cw| word_needs_separate_pass(cw, def, style))
            .collect()
    };
    let has_separate = separate_flags.iter().any(|&f| f);
    let all_separate = !separate_flags.is_empty() && separate_flags.iter().all(|&f| f);

    let mut scene = Scene::new_with_words(text, style, eff_words, w, h, t, dur);
    if has_separate {
        scene.skip_words = separate_flags.clone();
    }
    if !(by_word && all_separate) {
        (def.render)(&mut scene);
    }

    if has_separate {
        let base_anchor = scene.anchor;
        let base_scale = scene.scale;
        let layout = std::sync::Arc::clone(&scene.layout);
        let glyphs = &layout.glyphs;

        for (wi, cw) in eff_words.iter().enumerate() {
            if !separate_flags.get(wi).copied().unwrap_or(false) {
                continue;
            }
            let explicit_tpl = cw.style.template.as_deref().filter(|&id| id != def.id);
            let word_def = if let Some(tpl_id) = explicit_tpl {
                crate::templates::find(tpl_id).unwrap_or(def)
            } else if !by_word
                && matches!(
                    def.id,
                    "torn_paper"
                        | "dark_pill_caption"
                        | "corner_crosshair"
                        | "numbered_badge"
                        | "saas_rack_focus"
                        | "duo_invert"
                )
            {
                // Avoid duplicating the cue's outer container/plate when only font/size/stroke changed on this word.
                crate::templates::find("word_stagger").unwrap_or(def)
            } else {
                def
            };

            // Determine this word's exact center in canvas coordinates from the cue layout.
            let mut x0 = f32::INFINITY;
            let mut y0 = f32::INFINITY;
            let mut x1 = f32::NEG_INFINITY;
            let mut y1 = f32::NEG_INFINITY;
            for g in glyphs {
                if !g.is_space && g.word == wi {
                    x0 = x0.min(g.x);
                    y0 = y0.min(g.cy - g.size * 0.45);
                    x1 = x1.max(g.x + g.shape.advance * g.size);
                    y1 = y1.max(g.cy + g.size * 0.45);
                }
            }
            let (wx, wy) = if x1 > x0 && y1 > y0 {
                (base_anchor.0 + (x0 + x1) * 0.5, base_anchor.1 + (y0 + y1) * 0.5)
            } else {
                base_anchor
            };

            let ov = &cw.style;
            let mut word_style = if let Some(ref fs) = cw.full_style {
                fs.clone()
            } else if by_word && explicit_tpl.is_none() {
                style.clone()
            } else {
                let mut st = word_def.default_style();
                st.size = style.size;
                st
            };
            word_style.anim_granularity = AnimGranularity::ByCue;
            if let Some(sc) = ov.scale {
                word_style.size *= sc;
            }
            if let Some(ref fam) = ov.font_family {
                word_style.font_family = fam.clone();
            }
            if let Some(b) = ov.bold {
                word_style.bold = b;
            }
            if let Some(c) = ov.color {
                word_style.fill = Fill::Solid(c);
            }
            // Apply delta between word's `pos` and cue's `pos` so infinite X/Y positioning works per-word too!
            let pos_dx = (word_style.pos[0] - style.pos[0]) * w as f32;
            let pos_dy = (word_style.pos[1] - style.pos[1]) * h as f32;

            let (wt, wdur) = if cw.end > cw.start {
                if t < cw.start - 0.001 {
                    continue;
                }
                let base_wdur = if word_style.duration_override > 0.05 {
                    word_style.duration_override
                } else {
                    (cw.end - cw.start).max(0.35)
                };
                ((t - cw.start).max(0.0), base_wdur)
            } else {
                let base_wdur = if word_style.duration_override > 0.05 {
                    word_style.duration_override
                } else {
                    dur
                };
                (t, base_wdur)
            };

            let mut wscene = Scene::new(&cw.word, &word_style, w, h, wt, wdur);
            wscene.anchor = (wx + pos_dx + ov.dx * base_scale, wy + pos_dy + ov.dy * base_scale);
            wscene.block.rot = ov.rot_deg.unwrap_or(0.0).to_radians();
            (word_def.render)(&mut wscene);

            // Per-word out fade only when explicitly customized on this word's full_style (not inherited in ByWord mode)
            if !by_word && word_style.out_frac > 0.0 && cw.full_style.is_some() {
                let wbudget = word_style.timing_budget(wdur);
                if wbudget.out_dur > 0.0 {
                    let out_start = wdur - wbudget.out_dur;
                    if wt > out_start {
                        let p_out = ((wt - out_start) / wbudget.out_dur).clamp(0.0, 1.0);
                        let a = (1.0 - crate::ease::in_out_cubic(p_out)).clamp(0.0, 1.0);
                        scale_premul_alpha(wscene.pm.data_mut(), a);
                    }
                }
            }

            scene.pm.draw_pixmap(0, 0, wscene.pm.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }

    let mut pm = scene.pm;
    let budget = style.timing_budget(dur);
    if budget.out_dur > 0.0 {
        let start = dur - budget.out_dur;
        if t > start {
            let p_out = ((t - start) / budget.out_dur).clamp(0.0, 1.0);
            let a = (1.0 - crate::ease::in_out_cubic(p_out)).clamp(0.0, 1.0);
            scale_premul_alpha(pm.data_mut(), a);
        }
    }
    pm
}

/// Scale premultiplied RGBA pixels by `alpha` (0..=1) in place using integer math, skipping empty pixels.
#[inline]
fn scale_premul_alpha(data: &mut [u8], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        data.fill(0);
        return;
    }
    if a >= 1.0 {
        return;
    }
    let scale = (a * 256.0).round() as u32;
    for px in data.chunks_exact_mut(4) {
        if u32::from_ne_bytes([px[0], px[1], px[2], px[3]]) == 0 {
            continue;
        }
        px[0] = ((px[0] as u32 * scale + 128) >> 8).min(255) as u8;
        px[1] = ((px[1] as u32 * scale + 128) >> 8).min(255) as u8;
        px[2] = ((px[2] as u32 * scale + 128) >> 8).min(255) as u8;
        px[3] = ((px[3] as u32 * scale + 128) >> 8).min(255) as u8;
    }
}

const UNPREMUL_LUT: [u32; 256] = {
    let mut lut = [0u32; 256];
    let mut a = 1usize;
    while a < 256 {
        lut[a] = ((255u32 << 16) + (a as u32) / 2) / (a as u32);
        a += 1;
    }
    lut
};

/// Convert premultiplied RGBA to straight alpha, in place (branch-light, zero-division LUT).
pub fn demultiply(data: &mut [u8]) {
    for px in data.chunks_exact_mut(4) {
        let a = px[3];
        if a != 0 && a != 255 {
            let inv = UNPREMUL_LUT[a as usize];
            px[0] = ((px[0] as u32 * inv + 0x8000) >> 16).min(255) as u8;
            px[1] = ((px[1] as u32 * inv + 0x8000) >> 16).min(255) as u8;
            px[2] = ((px[2] as u32 * inv + 0x8000) >> 16).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::templates;

    fn nonempty(pm: &Pixmap) -> bool {
        pm.data().chunks_exact(4).any(|p| p[3] > 8)
    }

    fn samples() -> Vec<&'static str> {
        vec!["Hello world", "", "A", "A much longer caption that needs to wrap across several lines on screen", "café 😀 ñ", "Over 12,500 users"]
    }

    #[test]
    fn every_template_is_deterministic_and_visible() {
        assert_eq!(templates::all().len(), 41);
        for def in templates::all() {
            let st = def.default_style();
            let text = def.sample_text;
            let dur = 2.4;
            let a = render_frame(def, text, &st, 320, 180, 0.9, dur);
            let b = render_frame(def, text, &st, 320, 180, 0.9, dur);
            assert_eq!(a.data(), b.data(), "{} not deterministic", def.id);
            let end = render_frame(def, text, &st, 320, 180, dur * 0.7, dur);
            assert!(nonempty(&end), "{} blank at end of intro", def.id);
            let start = render_frame(def, text, &st, 320, 180, 0.0, dur);
            assert_ne!(start.data(), end.data(), "{} does not animate", def.id);
        }
    }

    #[test]
    fn templates_survive_edge_case_texts() {
        for def in templates::all() {
            let st = def.default_style();
            for text in samples() {
                for &t in &[0.0, 0.3, 1.0, 2.3, 2.4] {
                    let _ = render_frame(def, text, &st, 192, 108, t, 2.4);
                }
            }
        }
    }

    #[test]
    fn out_fade_reaches_transparent() {
        let def = templates::find("blur_in").unwrap();
        let st = def.default_style();
        let last = render_frame(def, "Hi", &st, 192, 108, 2.4, 2.4);
        assert!(!nonempty(&last));
    }

    #[test]
    fn demultiply_restores_color() {
        let mut d = [64u8, 32, 16, 128];
        demultiply(&mut d);
        assert_eq!(d[3], 128);
        assert!(d[0] >= 127 && d[0] <= 129);
    }

    #[test]
    fn word_timings_drive_exact_speech_cadence() {
        let def = templates::find("word_stagger").unwrap();
        let mut style = def.default_style();
        style.out_frac = 0.0;
        let words = vec![
            CueWord { word: "First".into(), start: 0.0, end: 0.4, emphasis: false, style: Default::default(), full_style: None },
            CueWord { word: "Later".into(), start: 2.0, end: 2.6, emphasis: true, style: Default::default(), full_style: None },
        ];
        let early = render_frame_with_words(def, "First Later", &style, &words, 320, 180, 0.5, 3.0);
        let late = render_frame_with_words(def, "First Later", &style, &words, 320, 180, 2.5, 3.0);
        assert!(nonempty(&early));
        assert!(nonempty(&late));
        assert_ne!(early.data(), late.data());
        let early_alpha: u64 = early.data().chunks_exact(4).map(|p| p[3] as u64).sum();
        let late_alpha: u64 = late.data().chunks_exact(4).map(|p| p[3] as u64).sum();
        assert!(late_alpha > early_alpha, "second word should appear only when spoken");
    }

    #[test]
    fn per_word_template_renders_independently() {
        let def = templates::find("word_stagger").unwrap();
        let mut style = def.default_style();
        style.out_frac = 0.0;
        let base_words = vec![
            CueWord { word: "Hello".into(), start: 0.0, end: 0.8, emphasis: false, style: Default::default(), full_style: None },
            CueWord { word: "World".into(), start: 0.4, end: 1.8, emphasis: false, style: Default::default(), full_style: None },
        ];
        let mut custom_words = base_words.clone();
        custom_words[1].style.template = Some("torn_paper".into());

        let base_frame = render_frame_with_words(def, "Hello World", &style, &base_words, 320, 180, 1.0, 2.0);
        let custom_a = render_frame_with_words(def, "Hello World", &style, &custom_words, 320, 180, 1.0, 2.0);
        let custom_b = render_frame_with_words(def, "Hello World", &style, &custom_words, 320, 180, 1.0, 2.0);
        assert!(nonempty(&custom_a));
        assert_eq!(custom_a.data(), custom_b.data(), "per-word template must be deterministic");
        assert_ne!(base_frame.data(), custom_a.data(), "per-word template must change rendered output");
    }

    #[test]
    fn per_word_curve_applies_in_place_without_duplicating_effect() {
        let def = templates::find("dark_pill_caption").unwrap();
        let mut style = def.default_style();
        style.out_frac = 0.0;
        let mut w_style = style.clone();
        w_style.curve = crate::style::MotionCurve::PRESETS[9].1; // Overshoot
        let words = vec![
            CueWord { word: "Hello".into(), start: 0.0, end: 0.6, emphasis: false, style: Default::default(), full_style: None },
            CueWord { word: "World".into(), start: 0.4, end: 1.4, emphasis: false, style: Default::default(), full_style: Some(w_style) },
        ];
        // Changing only the curve on word 1 must NOT trigger a separate pass (no duplicate pill!)
        assert!(!word_needs_separate_pass(&words[1], def, &style));
        let frame = render_frame_with_words(def, "Hello World", &style, &words, 320, 180, 0.9, 2.0);
        assert!(nonempty(&frame));
    }

    #[test]
    fn anim_granularity_by_word_reveals_each_word_at_its_own_timecode() {
        let def = templates::find("blur_in").unwrap();
        let mut by_cue = def.default_style();
        by_cue.out_frac = 0.0;
        by_cue.anim_granularity = AnimGranularity::ByCue;

        let mut by_word = by_cue.clone();
        by_word.anim_granularity = AnimGranularity::ByWord;

        let words = vec![
            CueWord { word: "First".into(), start: 0.0, end: 0.8, emphasis: false, style: Default::default(), full_style: None },
            CueWord { word: "Second".into(), start: 1.2, end: 2.0, emphasis: false, style: Default::default(), full_style: None },
        ];

        // At t = 0.5s, only "First" has started in ByWord mode, while both appear in ByCue mode
        let f_cue = render_frame_with_words(def, "First Second", &by_cue, &words, 320, 180, 0.5, 2.5);
        let f_word_early = render_frame_with_words(def, "First Second", &by_word, &words, 320, 180, 0.5, 2.5);
        let f_word_late = render_frame_with_words(def, "First Second", &by_word, &words, 320, 180, 1.8, 2.5);

        assert!(nonempty(&f_word_early));
        assert!(nonempty(&f_word_late));
        assert_ne!(f_cue.data(), f_word_early.data(), "ByWord at t=0.5s should not yet show the 2nd word");
        assert_ne!(f_word_early.data(), f_word_late.data(), "ByWord at t=1.8s should now include the 2nd word");
    }

    #[test]
    fn timing_budget_preserves_fixed_reading_hold_between_enter_and_exit() {
        let mut st = Style::default();
        // Standard 3.6s cue: plenty of room for entrance + hold + exit
        let b36 = st.timing_budget(3.6);
        assert!(b36.hold_dur >= st.hold_sec - 1e-4);
        assert!((b36.in_dur + b36.hold_dur + b36.out_dur - 3.6).abs() < 1e-4);

        // Tight 2.2s cue with aggressive in/out fractions: hold_sec is still protected
        st.in_frac = 1.0;
        st.out_frac = 0.5;
        let b22 = st.timing_budget(2.2);
        assert!((b22.hold_dur - st.hold_sec).abs() < 1e-3, "hold_dur={} expected {}", b22.hold_dur, st.hold_sec);
        assert!((b22.in_dur + b22.hold_dur + b22.out_dur - 2.2).abs() < 1e-4);

        // Very short 1.0s cue: majority of duration remains readable hold time
        let b10 = st.timing_budget(1.0);
        assert!(b10.hold_dur >= 0.55, "short cue hold_dur={}", b10.hold_dur);
        assert!((b10.in_dur + b10.hold_dur + b10.out_dur - 1.0).abs() < 1e-4);

        // Visual verification: frames across the hold window are identical and fully opaque
        let def = templates::find("blur_in").unwrap();
        let st_def = def.default_style();
        let dur = 3.6;
        let b = st_def.timing_budget(dur);
        let hold_start = render_frame(def, "Clear reading", &st_def, 320, 180, b.in_dur + 0.05, dur);
        let hold_end = render_frame(def, "Clear reading", &st_def, 320, 180, dur - b.out_dur - 0.05, dur);
        assert!(nonempty(&hold_start));
        assert_eq!(hold_start.data(), hold_end.data(), "caption must stay steady across the entire hold window");
    }
}
