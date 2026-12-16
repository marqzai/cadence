//! Text layout: wrapping by width / max lines / words per line, positioned glyphs.
//! All coordinates are in canvas px relative to the block centre.

use crate::font::{library, Font, GlyphShape};
use crate::style::{Align, Style, TextCase};
use std::sync::{Arc, Mutex, OnceLock};
use unicode_normalization::UnicodeNormalization;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, PartialEq, Eq)]
struct LayoutKey {
    text: String,
    font_family: String,
    is_bold: bool,
    text_case: TextCase,
    size_bits: u32,
    align: Align,
    max_width_bits: u32,
    max_lines: u8,
    max_words_per_line: u8,
    letter_spacing_bits: u32,
    line_height_bits: u32,
    canvas_w: u32,
    canvas_h: u32,
}

fn layout_cache() -> &'static Mutex<Vec<(LayoutKey, Arc<Layout>)>> {
    static CACHE: OnceLock<Mutex<Vec<(LayoutKey, Arc<Layout>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Vec::with_capacity(128)))
}

impl LayoutKey {
    #[inline]
    fn matches(&self, text: &str, style: &Style, is_bold: bool, canvas_w: u32, canvas_h: u32) -> bool {
        self.canvas_w == canvas_w
            && self.canvas_h == canvas_h
            && self.is_bold == is_bold
            && self.text_case == style.text_case
            && self.align == style.align
            && self.max_lines == style.max_lines
            && self.max_words_per_line == style.max_words_per_line
            && self.size_bits == style.size.to_bits()
            && self.max_width_bits == style.max_width_frac.to_bits()
            && self.letter_spacing_bits == style.letter_spacing.to_bits()
            && self.line_height_bits == style.line_height.to_bits()
            && self.text == text
            && self.font_family == style.font_family
    }
}

#[derive(Clone)]
pub struct GlyphPos {
    pub ch: char,
    pub shape: Arc<GlyphShape>,
    /// True if the shaping font cannot draw this glyph.
    pub missing: bool,
    /// Left edge and baseline.
    pub x: f32,
    pub y: f32,
    pub adv: f32,
    pub size: f32,
    pub line: usize,
    pub word: usize,
    /// Index of the char in the source text.
    pub src: usize,
    /// Index among non-space glyphs.
    pub vis: usize,
    pub is_space: bool,
    /// Visual centre.
    pub cx: f32,
    pub cy: f32,
}

#[derive(Clone, Debug)]
pub struct LineInfo {
    pub first: usize,
    pub last: usize,
    pub baseline: f32,
    pub x0: f32,
    pub x1: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug)]
pub struct WordInfo {
    pub first: usize,
    pub last: usize,
    pub line: usize,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bounds {
    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    pub fn cx(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }
    pub fn cy(&self) -> f32 {
        (self.y0 + self.y1) * 0.5
    }
}

#[derive(Clone)]
pub struct Layout {
    pub glyphs: Vec<GlyphPos>,
    pub lines: Vec<LineInfo>,
    pub words: Vec<WordInfo>,
    pub bounds: Bounds,
    pub size: f32,
    pub scale: f32,
    pub vis_count: usize,
    pub font: Arc<Font>,
    /// The line and word limits cannot be met without changing the text or its explicit breaks.
    pub overflow: bool,
    line_text: Vec<String>,
}

struct Word {
    chars: Vec<(char, usize)>,
    glyphs: Vec<WordGlyph>,
    width: f32,
    /// Starts a new paragraph (explicit newline before it).
    para_start: bool,
    /// Source index of whitespace preceding this word (if any).
    space_src: Option<usize>,
}

struct WordGlyph {
    ch: char,
    src: usize,
    shape: Arc<GlyphShape>,
    advance: f32,
    x_offset: f32,
    y_offset: f32,
    missing: bool,
}

fn shape_run(run: &[(char, usize)], preferred: &Arc<Font>) -> Option<Vec<WordGlyph>> {
    let text: String = run.iter().map(|(ch, _)| *ch).collect();
    let glyphs = library().font_for_text(preferred, &text)?.shape(run)?;
    Some(glyphs.into_iter().map(|glyph| {
        let ch = run.iter().find(|(_, src)| *src == glyph.cluster).map(|(ch, _)| *ch).unwrap_or(run[0].0);
        let missing = glyph.glyph_id == 0 || (glyph.shape.path.is_none() && glyph.advance > 0.0 && !ch.is_whitespace());
        WordGlyph { ch, src: glyph.cluster, shape: glyph.shape, advance: glyph.advance, x_offset: glyph.x_offset, y_offset: glyph.y_offset, missing }
    }).collect())
}

fn shape_word(chars: &[(char, usize)], preferred: &Arc<Font>) -> Vec<WordGlyph> {
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut current = None;
    for (index, &(ch, _)) in chars.iter().enumerate() {
        let script = ch.script();
        if !matches!(script, Script::Common | Script::Inherited | Script::Unknown) {
            if current.is_some_and(|previous| previous != script) {
                ranges.push(start..index);
                start = index;
            }
            current = Some(script);
        }
    }
    if start < chars.len() { ranges.push(start..chars.len()); }
    let mut result = Vec::new();
    for range in ranges {
        let run = &chars[range];
        if let Some(glyphs) = shape_run(run, preferred) {
            result.extend(glyphs);
        } else {
            // If no single face covers the whole run, preserve shaping within each original
            // grapheme before falling back to individual characters.
            let mut start = 0;
            while start < run.len() {
                let mut end = start + 1;
                while end < run.len() && run[end].1 == run[start].1 { end += 1; }
                if let Some(glyphs) = shape_run(&run[start..end], preferred) {
                    result.extend(glyphs);
                } else {
                    for &(ch, src) in &run[start..end] {
                        let shape = library().glyph(preferred, ch);
                        let missing = shape.path.is_none() && !ch.is_whitespace() && !ch.is_control()
                            && unicode_general_category::get_general_category(ch) != unicode_general_category::GeneralCategory::Format;
                        result.push(WordGlyph { ch, src, advance: shape.advance, shape, x_offset: 0.0, y_offset: 0.0, missing });
                    }
                }
                start = end;
            }
        }
    }
    result
}

impl Layout {
    pub fn build(text: &str, style: &Style, canvas_w: u32, canvas_h: u32) -> Layout {
        (*Self::build_arc(text, style, canvas_w, canvas_h)).clone()
    }

    pub fn build_arc(text: &str, style: &Style, canvas_w: u32, canvas_h: u32) -> Arc<Layout> {
        let is_bold = style.bold || style.font_weight >= 600;
        if let Ok(mut cache) = layout_cache().lock() {
            if let Some(pos) = cache
                .iter()
                .rposition(|(k, _)| k.matches(text, style, is_bold, canvas_w, canvas_h))
            {
                let hit = Arc::clone(&cache[pos].1);
                let last = cache.len() - 1;
                if pos != last {
                    let entry = cache.remove(pos);
                    cache.push(entry);
                }
                return hit;
            }
        }
        let built = Arc::new(Self::build_uncached(text, style, canvas_w, canvas_h));
        let key = LayoutKey {
            text: text.to_string(),
            font_family: style.font_family.clone(),
            is_bold,
            text_case: style.text_case,
            size_bits: style.size.to_bits(),
            align: style.align,
            max_width_bits: style.max_width_frac.to_bits(),
            max_lines: style.max_lines,
            max_words_per_line: style.max_words_per_line,
            letter_spacing_bits: style.letter_spacing.to_bits(),
            line_height_bits: style.line_height.to_bits(),
            canvas_w,
            canvas_h,
        };
        if let Ok(mut cache) = layout_cache().lock() {
            if cache.len() >= 128 {
                cache.remove(0);
            }
            cache.push((key, Arc::clone(&built)));
        }
        built
    }

    fn build_uncached(text: &str, style: &Style, canvas_w: u32, canvas_h: u32) -> Layout {
        let scale = canvas_h as f32 / 1080.0;
        let base_size = (style.size * scale).max(1.0);
        let transformed_text;
        let text = if style.text_case != crate::style::TextCase::Original {
            transformed_text = style.text_case.apply(text);
            transformed_text.as_str()
        } else {
            text
        };
        let is_bold = style.bold || style.font_weight >= 600;
        let font = library().font(&style.font_family, is_bold);
        let base_ls = style.letter_spacing * scale;
        let base_adv = |c: char| (library().glyph(&font, c).advance * base_size + base_ls).max(0.0);
        let base_space_w = base_adv(' ');

        // tokenise
        let mut words: Vec<Word> = Vec::new();
        let mut cur: Vec<(char, usize)> = Vec::new();
        let mut para_start = false;
        let mut pending_space: Option<usize> = None;
        let flush = |cur: &mut Vec<(char, usize)>, words: &mut Vec<Word>, para_start: &mut bool, space: &mut Option<usize>| {
            if !cur.is_empty() {
                let glyphs = shape_word(cur, &font);
                let width = glyphs.iter().enumerate().map(|(i, glyph)| {
                    let end_cluster = glyphs.get(i + 1).is_none_or(|next| next.src != glyph.src);
                    (glyph.advance * base_size + if end_cluster { base_ls } else { 0.0 }).max(0.0)
                }).sum();
                words.push(Word { chars: std::mem::take(cur), glyphs, width, para_start: *para_start, space_src: space.take() });
                *para_start = false;
            }
        };
        // Normalize each grapheme independently while retaining its original character index.
        // Templates use source indices to identify animated portions of the original text.
        let mut source_index = 0;
        for (c, i) in text.graphemes(true).flat_map(|grapheme| {
            let index = source_index;
            source_index += grapheme.chars().count();
            grapheme.nfc().map(move |c| (c, index))
        }) {
            if c == '\n' {
                flush(&mut cur, &mut words, &mut para_start, &mut pending_space);
                para_start = !words.is_empty();
                pending_space = None;
            } else if c.is_whitespace() {
                flush(&mut cur, &mut words, &mut para_start, &mut pending_space);
                if pending_space.is_none() {
                    pending_space = Some(i);
                }
            } else {
                cur.push((c, i));
            }
        }
        flush(&mut cur, &mut words, &mut para_start, &mut pending_space);

        let max_w = (style.max_width_frac.clamp(0.1, 1.0) * canvas_w as f32).max(1.0);
        let max_lines = style.max_lines.clamp(1, 3) as usize;
        let (line_idx, factor, overflow) = wrap(&words, base_space_w, max_w, style.max_words_per_line as usize, max_lines);
        let size = base_size * factor;
        let ls = base_ls * factor;
        let space_w = base_space_w * factor;
        for word in &mut words { word.width *= factor; }

        // position
        let lh = size * style.line_height.max(0.5);
        let n_lines = line_idx.len().max(1);
        let block_h = lh * n_lines as f32;
        let line_widths: Vec<f32> = line_idx
            .iter()
            .map(|l| {
                l.iter().map(|&wi| words[wi].width).sum::<f32>() + space_w * (l.len().saturating_sub(1)) as f32
            })
            .collect();
        let block_w = line_widths.iter().cloned().fold(0.0, f32::max);

        let mut glyphs = Vec::new();
        let mut lines = Vec::new();
        let mut wordinfo = Vec::new();
        let mut vis = 0usize;
        let cap = font.cap_height * size;
        for (li, l) in line_idx.iter().enumerate() {
            let lw = line_widths[li];
            let x_start = match style.align {
                Align::Center => -lw / 2.0,
                Align::Left => -block_w / 2.0,
                Align::Right => block_w / 2.0 - lw,
            };
            let top = -block_h / 2.0 + li as f32 * lh;
            let baseline = top + lh / 2.0 + cap / 2.0;
            let first_glyph = glyphs.len();
            let mut x = x_start;
            for (k, &wi) in l.iter().enumerate() {
                let w = &words[wi];
                if k > 0 {
                    let src = w.space_src.unwrap_or(w.chars[0].1);
                    let shape = font.glyph(' ');
                    glyphs.push(GlyphPos {
                        ch: ' ',
                        shape,
                        missing: false,
                        x,
                        y: baseline,
                        adv: space_w,
                        size,
                        line: li,
                        word: wordinfo.len().saturating_sub(1),
                        src,
                        vis,
                        is_space: true,
                        cx: x + space_w / 2.0,
                        cy: baseline - cap / 2.0,
                    });
                    x += space_w;
                }
                let wfirst = glyphs.len();
                let wx0 = x;
                for (index, shaped) in w.glyphs.iter().enumerate() {
                    let end_cluster = w.glyphs.get(index + 1).is_none_or(|next| next.src != shaped.src);
                    let a = (shaped.advance * size + if end_cluster { ls } else { 0.0 }).max(0.0);
                    glyphs.push(GlyphPos {
                        ch: shaped.ch,
                        shape: shaped.shape.clone(),
                        missing: shaped.missing,
                        x: x + shaped.x_offset * size,
                        y: baseline + shaped.y_offset * size,
                        adv: a,
                        size,
                        line: li,
                        word: wordinfo.len(),
                        src: shaped.src,
                        vis,
                        is_space: false,
                        cx: x + (a - ls) / 2.0,
                        cy: baseline - cap / 2.0,
                    });
                    if end_cluster { vis += 1; }
                    x += a;
                }
                // Glyphs in the same shaped cluster must share an animation pivot.
                let mut first = wfirst;
                while first < glyphs.len() {
                    let mut last = first + 1;
                    while last < glyphs.len() && glyphs[last].vis == glyphs[first].vis { last += 1; }
                    if last - first > 1 {
                        let left = glyphs[first..last].iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
                        let right = glyphs[first..last].iter().map(|g| g.x + g.adv).fold(f32::NEG_INFINITY, f32::max);
                        for glyph in &mut glyphs[first..last] { glyph.cx = (left + right) / 2.0; }
                    }
                    first = last;
                }
                wordinfo.push(WordInfo { first: wfirst, last: glyphs.len(), line: li, x0: wx0, x1: x - ls });
            }
            lines.push(LineInfo {
                first: first_glyph,
                last: glyphs.len(),
                baseline,
                x0: x_start,
                x1: x_start + lw,
                top,
                bottom: top + lh,
            });
        }
        let bounds = if lines.is_empty() {
            Bounds { x0: 0.0, y0: -lh / 2.0, x1: 0.0, y1: lh / 2.0 }
        } else {
            Bounds {
                x0: lines.iter().map(|l| l.x0).fold(f32::MAX, f32::min),
                y0: -block_h / 2.0,
                x1: lines.iter().map(|l| l.x1).fold(f32::MIN, f32::max),
                y1: block_h / 2.0,
            }
        };
        let line_text = line_idx.iter().map(|line| line.iter().map(|&i| words[i].chars.iter().map(|(c, _)| *c).collect::<String>()).collect::<Vec<_>>().join(" ")).collect();
        Layout { glyphs, lines, words: wordinfo, bounds, size, scale, vis_count: vis, font, overflow, line_text }
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Plain text of each laid-out line (for tests and debugging).
    pub fn line_texts(&self) -> Vec<String> {
        self.line_text.clone()
    }
}

/// Greedy wrap returning, per line, the word indices.
fn wrap(words: &[Word], space_w: f32, max_w: f32, words_per_line: usize, max_lines: usize) -> (Vec<Vec<usize>>, f32, bool) {
    if words.is_empty() {
        return (vec![], 1.0, false);
    }
    let minimum = greedy(words, space_w, f32::MAX, words_per_line);
    let overflow = minimum.len() > max_lines;
    let target_lines = max_lines.max(minimum.len());
    let fits = |factor: f32| {
        let limit = max_w / factor;
        words.iter().all(|w| w.width <= limit) && greedy(words, space_w, limit, words_per_line).len() <= target_lines
    };
    let factor = if fits(1.0) {
        1.0
    } else {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..32 {
            let mid = (low + high) * 0.5;
            if fits(mid) { low = mid; } else { high = mid; }
        }
        low.max(f32::MIN_POSITIVE)
    };
    (greedy(words, space_w, max_w / factor, words_per_line), factor, overflow)
}

fn greedy(words: &[Word], space_w: f32, limit: f32, cap: usize) -> Vec<Vec<usize>> {
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut cur: Vec<usize> = Vec::new();
    let mut cur_w = 0.0;
    for (i, w) in words.iter().enumerate() {
        let need = if cur.is_empty() { w.width } else { cur_w + space_w + w.width };
        let full = !cur.is_empty() && (need > limit || (cap > 0 && cur.len() >= cap) || w.para_start);
        if full {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0.0;
        }
        cur_w = if cur.is_empty() { w.width } else { cur_w + space_w + w.width };
        cur.push(i);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(max_lines: u8, wpl: u8) -> Style {
        Style { max_lines, max_words_per_line: wpl, ..Style::default() }
    }

    #[test]
    fn single_line_for_short_text() {
        let l = Layout::build("Hello world", &style(3, 0), 1920, 1080);
        assert_eq!(l.line_count(), 1);
        assert_eq!(l.words.len(), 2);
    }

    #[test]
    fn wraps_long_text_within_max_lines() {
        let text = "this is a rather long caption that certainly needs several lines to fit nicely on screen";
        let l = Layout::build(text, &style(2, 0), 1920, 1080);
        assert!(l.line_count() <= 2, "{:?}", l.line_texts());
        assert!(l.bounds.w() <= 1920.0 * 0.8 + 0.01, "{}", l.bounds.w());
        assert!(!l.overflow);
        let l3 = Layout::build(text, &style(3, 0), 1920, 1080);
        assert!(l3.line_count() <= 3);
    }

    #[test]
    fn words_per_line_is_honoured() {
        let l = Layout::build("one two three four five six", &style(3, 2), 1920, 1080);
        assert_eq!(l.line_count(), 3);
        assert!(l.lines.iter().all(|x| l.glyphs[x.first..x.last].iter().filter(|g| g.is_space).count() <= 1));
    }

    #[test]
    fn fits_long_word_and_preserves_constraints() {
        let s = Style { size: 250.0, max_width_frac: 0.2, ..style(2, 2) };
        let l = Layout::build("extraordinarily word more text", &s, 1920, 1080);
        assert!(!l.overflow);
        assert!(l.bounds.w() <= 384.01, "{}", l.bounds.w());
        assert!(l.line_count() <= 2);
        assert!(l.lines.iter().all(|line| l.glyphs[line.first..line.last].iter().filter(|g| g.is_space).count() <= 1));
        assert_eq!(l.line_texts().join(" "), "extraordinarily word more text");
        assert!(l.size < s.size);
    }

    #[test]
    fn reports_incompatible_word_and_line_limits() {
        let l = Layout::build("one two three four five", &style(2, 2), 1920, 1080);
        assert!(l.overflow);
        assert_eq!(l.line_texts().join(" "), "one two three four five");
        let l = Layout::build("one\ntwo\nthree", &style(2, 0), 1920, 1080);
        assert!(l.overflow);
    }

    #[test]
    fn explicit_newline_and_unicode() {
        let l = Layout::build("café\nnaïve résumé", &style(3, 0), 1920, 1080);
        assert_eq!(l.line_count(), 2);
        assert_eq!(l.line_texts()[0], "café");
    }

    #[test]
    fn decomposed_accents_compose_without_losing_source_indices() {
        let l = Layout::build("fac\u{327}ade", &style(1, 0), 1920, 1080);
        assert_eq!(l.line_texts(), ["façade"]);
        assert_eq!(l.glyphs.iter().map(|g| g.src).collect::<Vec<_>>(), [0, 1, 2, 4, 5, 6]);
    }

    #[test]
    fn layout_uses_a_fallback_for_missing_cyrillic_glyph() {
        let mut s = style(1, 0);
        s.font_family = "Bebas Neue".into();
        let layout = Layout::build("AЖ", &s, 640, 360);
        let glyph = layout.glyphs.iter().find(|glyph| glyph.ch == 'Ж').unwrap();
        assert!(glyph.shape.path.is_some());
        assert!(glyph.adv > 0.0);
    }

    #[test]
    fn devanagari_cluster_is_shaped_and_animated_as_one_unit() {
        let mut s = style(1, 0);
        s.font_family = "Poppins".into();
        let layout = Layout::build("कि", &s, 640, 360);
        assert_eq!(layout.line_texts(), ["कि"]);
        assert_eq!(layout.vis_count, 1);
        assert!(layout.glyphs.len() >= 2);
        assert!(layout.glyphs.iter().all(|g| !g.missing && g.src == 0 && g.vis == 0));
        assert!(layout.glyphs.iter().all(|g| (g.cx - layout.glyphs[0].cx).abs() < 0.001));
        let mixed = Layout::build("AकिZ", &s, 640, 360);
        assert_eq!(mixed.line_texts(), ["AकिZ"]);
        assert_eq!(mixed.vis_count, 3);
        assert!(mixed.glyphs.iter().filter(|g| g.src == 1).all(|g| !g.missing && g.vis == 1));
        assert_eq!(mixed.glyphs.last().unwrap().src, 3);
    }

    #[test]
    fn unsupported_neighbor_does_not_break_a_supported_cluster() {
        let mut s = style(1, 0);
        s.font_family = "Poppins".into();
        let expected = Layout::build("कि", &s, 640, 360);
        let mixed = Layout::build("कि\u{10ffff}", &s, 640, 360);
        let valid: Vec<_> = mixed.glyphs.iter().filter(|glyph| glyph.src == 0).collect();
        assert_eq!(valid.len(), expected.glyphs.len());
        for (actual, original) in valid.iter().zip(&expected.glyphs) {
            assert!(!actual.missing && actual.vis == 0);
            assert_eq!(actual.shape.path.as_ref().unwrap().bounds(), original.shape.path.as_ref().unwrap().bounds());
            assert!((actual.adv - original.adv).abs() < 0.001);
            assert!(((actual.x - valid[0].x) - (original.x - expected.glyphs[0].x)).abs() < 0.001);
        }
        assert!(mixed.glyphs.iter().any(|glyph| glyph.ch == '\u{10ffff}' && glyph.missing));
    }

    #[test]
    fn empty_text_is_safe() {
        let l = Layout::build("", &style(3, 0), 1920, 1080);
        assert_eq!(l.glyphs.len(), 0);
    }

    #[test]
    fn src_indices_map_back_to_text() {
        let l = Layout::build("ab cd", &style(1, 0), 1920, 1080);
        let srcs: Vec<_> = l.glyphs.iter().map(|g| g.src).collect();
        assert_eq!(srcs, vec![0, 1, 2, 3, 4]);
    }
}
