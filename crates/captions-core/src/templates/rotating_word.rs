use super::TemplateDef;
use crate::ease::*;
use crate::layout::Layout;
use crate::scene::{GlyphXf, Scene};
use crate::style::ParamSpec;

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "rotating_word",
    name: "Rotating Word",
    description: "Words inside [a|b|c] cycle vertically.",
    sample_text: "We make it [fast|clean|bold]",
    params: || {
        vec![ParamSpec::float(
            "interval",
            "Interval (s, 0 = auto)",
            0.0,
            5.0,
            0.0,
        )]
    },
    defaults: None,
    render: render,
};

fn parse_rotating(text: &str) -> (String, Vec<String>, String) {
    if let (Some(a), Some(b)) = (text.find('['), text.find(']')) {
        if a < b {
            let opts: Vec<String> = text[a + 1..b]
                .split('|')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect();
            if !opts.is_empty() {
                return (text[..a].to_string(), opts, text[b + 1..].to_string());
            }
        }
    }
    (
        String::new(),
        text.split_whitespace().map(|w| w.to_string()).collect(),
        String::new(),
    )
}

fn rotating_layouts(s: &Scene, prefix: &str, options: &[String], suffix: &str) -> Vec<std::sync::Arc<Layout>> {
    let sentences: Vec<_> = options
        .iter()
        .map(|option| format!("{prefix}{option}{suffix}"))
        .collect();
    let layouts: Vec<_> = sentences.iter().map(|text| s.layout_for(text)).collect();
    let min_size = layouts
        .iter()
        .map(|layout| layout.size)
        .fold(f32::INFINITY, f32::min);
    let base_size = (s.style.size * s.scale).max(1.0);
    let factor = (min_size / base_size).min(1.0);
    if factor >= 0.99999 {
        return layouts;
    }
    let mut style = s.style.clone();
    style.size *= factor;
    style.letter_spacing *= factor;
    sentences
        .iter()
        .map(|text| Layout::build_arc(text, &style, s.w, s.h))
        .collect()
}

fn render(s: &mut Scene) {
    let (prefix, options, suffix) = parse_rotating(s.text);
    if options.is_empty() {
        return;
    }
    let layouts = rotating_layouts(s, &prefix, &options, &suffix);
    let plen = prefix.chars().count();
    let e_in = out_cubic(clamp01(s.p * 1.5));
    let n = options.len();
    let interval = {
        let v = s.style.f("interval", 0.0);
        if v > 0.05 {
            v
        } else {
            (s.dur / n as f32).max(0.5)
        }
    };
    let idx = ((s.time / interval) as usize).min(n - 1);
    let local = if idx == n - 1 && s.time >= interval * (n as f32 - 1.0) {
        s.time - interval * idx as f32
    } else {
        s.time % interval
    };
    let td = (interval * 0.4).min(0.45);
    let size = layouts[idx].size;
    let end = plen + options[idx].chars().count();
    for g in &layouts[idx].glyphs {
        if g.src < plen || g.src >= end {
            s.draw_glyph(g, &GlyphXf::at(0.0, (1.0 - e_in) * 0.2 * size, e_in));
        }
    }
    let draw_opt = |s: &mut Scene, i: usize, dy: f32, alpha: f32, blur: f32| {
        let layout = &layouts[i];
        let end = plen + options[i].chars().count();
        for (line_index, line) in layout.lines.iter().enumerate() {
            s.set_clip(Some((
                -(s.w as f32),
                line.top - size * 0.1,
                s.w as f32,
                line.bottom + size * 0.1,
            )));
            for g in layout
                .glyphs
                .iter()
                .filter(|g| g.line == line_index && g.src >= plen && g.src < end)
            {
                let mut xf = GlyphXf::at(0.0, dy, alpha);
                xf.blur = blur;
                s.draw_glyph(g, &xf);
            }
        }
        s.set_clip(None);
    };
    if idx == 0 {
        draw_opt(s, 0, (1.0 - e_in) * size * 0.9, e_in, 0.0);
    } else {
        let tp = out_expo(clamp01(local / td));
        draw_opt(s, idx - 1, -tp * size * 0.9, 1.0 - tp, tp * 6.0 * s.scale);
        draw_opt(
            s,
            idx,
            (1.0 - tp) * size * 0.9,
            tp,
            (1.0 - tp) * 6.0 * s.scale,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render::render_frame, style::Style, templates};

    #[test]
    fn rotating_options_share_size_and_keep_wrapped_words_visible() {
        let mut style = Style::default();
        style.size = 160.0;
        style.max_width_frac = 0.35;
        style.max_words_per_line = 2;
        style.shadow = None;
        style.out_frac = 0.0;
        let text = "[first word third fourth|WWW iii]";
        let scene = Scene::new(text, &style, 640, 360, 0.95, 2.0);
        let (prefix, options, suffix) = parse_rotating(text);
        let layouts = rotating_layouts(&scene, &prefix, &options, &suffix);
        assert!(layouts[0].line_count() >= 2);
        assert!((layouts[0].size - layouts[1].size).abs() < 0.01);
        let def = templates::find("rotating_word").unwrap();
        let frame = render_frame(def, text, &style, 640, 360, 0.95, 2.0);
        for line in &layouts[0].lines {
            let y0 = (180.0 + line.top).floor().max(0.0) as usize;
            let y1 = (180.0 + line.bottom).ceil().min(360.0) as usize;
            assert!(frame.data()[y0 * 640 * 4..y1 * 640 * 4]
                .chunks_exact(4)
                .any(|pixel| pixel[3] > 0));
        }
    }
}
