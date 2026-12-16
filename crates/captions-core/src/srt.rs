//! SRT parsing / writing.

use crate::CoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct SrtCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

fn parse_time(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.as_slice() {
        [h, m, s] => (h.parse::<f64>().ok()?, m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        [m, s] => (0.0, m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        _ => return None,
    };
    if !h.is_finite() || !m.is_finite() || !sec.is_finite() || h < 0.0 || !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&sec) {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

pub fn parse(input: &str) -> Result<Vec<SrtCue>, CoreError> {
    let input = input.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();
    for block in input.split("\n\n") {
        let lines: Vec<&str> = block.lines().map(|l| l.trim_end()).filter(|l| !l.is_empty() || false).collect();
        if lines.is_empty() {
            continue;
        }
        let Some(ti) = lines.iter().position(|l| l.contains("-->")) else {
            return Err(CoreError::Srt(format!("missing timestamp line: {}", lines[0])));
        };
        let (a, b) = lines[ti].split_once("-->").unwrap();
        // ignore positioning info after the end time
        let b = b.trim().split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (parse_time(a), parse_time(b)) else {
            return Err(CoreError::Srt(format!("invalid timestamp line: {}", lines[ti])));
        };
        let text = lines[ti + 1..].join("\n");
        if text.trim().is_empty() {
            continue;
        }
        if end <= start {
            return Err(CoreError::Srt(format!("invalid time range: {}", lines[ti])));
        }
        cues.push(SrtCue { start, end, text });
    }
    Ok(cues)
}

pub fn format_time(t: f64) -> String {
    let ms_total = (t.max(0.0) * 1000.0).round() as u64;
    let (h, rem) = (ms_total / 3_600_000, ms_total % 3_600_000);
    let (m, rem) = (rem / 60_000, rem % 60_000);
    format!("{:02}:{:02}:{:02},{:03}", h, m, rem / 1000, rem % 1000)
}

pub fn write(cues: &[SrtCue]) -> String {
    let mut out = String::new();
    for (i, c) in cues.iter().enumerate() {
        out.push_str(&format!("{}\n{} --> {}\n{}\n\n", i + 1, format_time(c.start), format_time(c.end), c.text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_srt() {
        let s = "1\n00:00:01,000 --> 00:00:02,500\nHello\nworld\n\n2\n00:00:03,000 --> 00:00:04,000\nBye\n";
        let c = parse(s).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].text, "Hello\nworld");
        assert!((c[0].end - 2.5).abs() < 1e-9);
    }

    #[test]
    fn handles_bom_crlf_dots_and_missing_index() {
        let s = "\u{feff}00:00:01.000 --> 00:00:02.000\r\nText\r\n\r\n2\r\n01:00:00,500 --> 01:00:01,000 X1:0\r\nHour\r\n";
        let c = parse(s).unwrap();
        assert_eq!(c.len(), 2);
        assert!((c[1].start - 3600.5).abs() < 1e-9);
    }

    #[test]
    fn roundtrip() {
        let cues = vec![SrtCue { start: 1.25, end: 3.5, text: "a\nb".into() }, SrtCue { start: 4.0, end: 5.0, text: "c".into() }];
        assert_eq!(parse(&write(&cues)).unwrap(), cues);
    }

    #[test]
    fn rejects_bad_timestamp() {
        assert!(parse("1\nxx --> yy\nHi\n").is_err());
        assert!(parse("1\nno timestamp\n").is_err());
        for range in ["NaN:00:00 --> 00:00:01", "00:60:00 --> 01:01:00", "00:00:02 --> 00:00:01"] {
            assert!(parse(&format!("1\n{range}\nHi\n")).is_err());
        }
    }
}
