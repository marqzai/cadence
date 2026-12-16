use super::{none, TemplateDef};
use crate::ease::*;
use crate::scene::{GlyphXf, Scene};

pub(super) const DEF: TemplateDef = TemplateDef {
    id: "number_count_up",
    name: "Number Count-up",
    description: "The first number in the text counts up from 0 to its value.",
    sample_text: "Over 12,500 users",
    params: none,
    defaults: None,
    render: render,
};

struct Num {
    start: usize,
    end: usize,
    value: f64,
    decimals: usize,
    thousands: Option<char>,
    dec_sep: char,
}

fn find_number(chars: &[char]) -> Option<Num> {
    let start = chars.iter().position(|c| c.is_ascii_digit())?;
    let mut end = start;
    let mut i = start;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            end = i + 1;
            i += 1;
        } else if (c == '.' || c == ',') && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
            i += 1;
        } else {
            break;
        }
    }
    let raw: String = chars[start..end].iter().collect();
    let seps: Vec<(usize, char)> = raw
        .char_indices()
        .filter(|(_, c)| *c == '.' || *c == ',')
        .collect();
    let mut thousands = None;
    let mut dec_sep = '.';
    let mut decimals = 0;
    let mut clean = String::new();
    if let Some(&(pos, sc)) = seps.last() {
        let after = raw.len() - pos - 1;
        let is_thousands = seps.len() > 1 && seps.iter().all(|(_, c)| *c == sc)
            || (after == 3 && seps.len() == 1 && sc == ',');
        if is_thousands {
            thousands = Some(sc);
            dec_sep = if sc == ',' { '.' } else { ',' };
            clean = raw.chars().filter(|c| c.is_ascii_digit()).collect();
        } else {
            dec_sep = sc;
            decimals = after;
            if seps.iter().any(|(_, separator)| *separator != sc) {
                thousands = Some(if sc == ',' { '.' } else { ',' });
            }
            for (i, c) in raw.char_indices() {
                if c.is_ascii_digit() {
                    clean.push(c);
                } else if i == pos {
                    clean.push('.');
                }
            }
        }
    } else {
        clean = raw.clone();
    }
    let value: f64 = clean.parse().ok()?;
    Some(Num {
        start,
        end,
        value,
        decimals,
        thousands,
        dec_sep,
    })
}

fn format_number(n: &Num, v: f64) -> String {
    let s = format!("{:.*}", n.decimals, v.max(0.0));
    let (int, frac) = match s.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (s, None),
    };
    let mut int_out = String::new();
    if let Some(t) = n.thousands {
        let len = int.len();
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (len - i) % 3 == 0 {
                int_out.push(t);
            }
            int_out.push(c);
        }
    } else {
        int_out = int;
    }
    match frac {
        Some(f) => format!("{}{}{}", int_out, n.dec_sep, f),
        None => int_out,
    }
}

fn render(s: &mut Scene) {
    let chars: Vec<char> = s.text.chars().collect();
    let Some(num) = find_number(&chars) else {
        let e = out_cubic(s.p);
        s.draw_all(&GlyphXf::at(0.0, (1.0 - e) * 0.2 * s.size(), e));
        return;
    };
    let e = out_expo(s.p) as f64;
    let cur = format_number(&num, num.value * e);
    let pre: String = chars[..num.start].iter().collect();
    let post: String = chars[num.end..].iter().collect();
    let shown = format!("{}{}{}", pre, cur, post);
    let layout = s.layout_for(&shown);
    // keep the left edge fixed so the digits grow rightwards without jitter
    let shift = s.layout.bounds.x0 - layout.bounds.x0;
    let alpha = clamp01(s.p * 8.0);
    for g in &layout.glyphs {
        let mut g2 = g.clone();
        g2.x += shift;
        g2.cx += shift;
        s.draw_glyph(&g2, &GlyphXf::at(0.0, 0.0, alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_up_preserves_localized_thousands_and_decimal_separators() {
        for (input, expected) in [
            ("R$ 1.234,56", "1.234,56"),
            ("$ 1,234.56", "1,234.56"),
            ("12,500 users", "12,500"),
        ] {
            let chars: Vec<_> = input.chars().collect();
            let number = find_number(&chars).unwrap();
            assert_eq!(format_number(&number, number.value), expected);
        }
    }
}
