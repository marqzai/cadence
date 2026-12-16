//! Universal FCPXML 1.10 timeline generator for DaVinci Resolve (Free & Studio), Final Cut Pro, and Premiere Pro.

use crate::project::fnv1a;
use crate::render::RenderSettings;
use crate::CoreError;
use std::path::{Path, PathBuf};

/// A single rendered clip entry to place into an FCPXML timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct FcpxmlClip {
    pub cue_id: u64,
    pub name: String,
    pub path: PathBuf,
    /// Timeline start time in seconds (>= 0).
    pub start: f64,
    /// Clip duration in seconds (> 0).
    pub duration: f64,
}

/// Rational frame duration `(num, den)` in seconds per frame (e.g. `1001/30000` for 29.97 fps, `1/30` for 30 fps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameDuration {
    pub num: u64,
    pub den: u64,
}

impl FrameDuration {
    /// Convert floating-point FPS into an exact FCPXML rational frame duration.
    pub fn from_fps(fps: f32) -> Self {
        let f = fps as f64;
        let known: &[(f64, u64, u64)] = &[
            (23.976, 1001, 24000),
            (24.0, 1, 24),
            (25.0, 1, 25),
            (29.97, 1001, 30000),
            (30.0, 1, 30),
            (48.0, 1, 48),
            (50.0, 1, 50),
            (59.94, 1001, 60000),
            (60.0, 1, 60),
            (119.88, 1001, 120000),
            (120.0, 1, 120),
        ];
        for &(target, num, den) in known {
            if (f - target).abs() < 0.015 {
                return Self { num, den };
            }
        }
        let rounded = f.round().max(1.0) as u64;
        if (f - rounded as f64).abs() < 1e-3 {
            Self { num: 1, den: rounded }
        } else {
            // Fallback to millisecond-scaled rational
            let den = (f * 1000.0).round().max(1000.0) as u64;
            let g = gcd(1000, den);
            Self { num: 1000 / g, den: den / g }
        }
    }

    pub fn fps(&self) -> f64 {
        self.den as f64 / self.num as f64
    }

    pub fn format_rational(&self) -> String {
        format!("{}/{}s", self.num, self.den)
    }

    /// Quantize a time in seconds to an exact frame count.
    pub fn seconds_to_frames(&self, sec: f64) -> u64 {
        (sec.max(0.0) * self.fps()).round() as u64
    }

    /// Format a frame count as an FCPXML rational time string (e.g. `0s`, `3003/30000s`, `15/30s`).
    pub fn frames_to_rational(&self, frames: u64) -> String {
        if frames == 0 {
            return "0s".to_string();
        }
        let num = frames.saturating_mul(self.num);
        let den = self.den;
        let g = gcd(num, den);
        let rn = num / g;
        let rd = den / g;
        if rd == 1 {
            format!("{rn}s")
        } else {
            format!("{rn}/{rd}s")
        }
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// Convert a filesystem path to a standards-compliant `file://` URL with percent-encoding.
pub fn path_to_file_url(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = abs.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len() + 16);
    if raw.starts_with('/') {
        encoded.push_str("file://");
    } else {
        // Windows drive path e.g. C:/... -> file:///C:/...
        encoded.push_str("file:///");
    }
    for &b in raw.as_bytes() {
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if safe {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{:02X}", b));
        }
    }
    encoded
}

fn format_name(w: u32, h: u32, fd: FrameDuration) -> String {
    let fps_str = if fd.num == 1001 {
        format!("{:.2}", fd.fps()).replace(".00", "")
    } else {
        format!("{}", fd.den / fd.num)
    };
    format!("FFVideoFormat{}x{}p{}", w, h, fps_str)
}

/// Generate a complete FCPXML 1.10 document string for the given clips and render settings.
pub fn generate_fcpxml(project_name: &str, settings: RenderSettings, clips: &[FcpxmlClip]) -> String {
    let fd = FrameDuration::from_fps(settings.fps);
    let mut sorted: Vec<&FcpxmlClip> = clips.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.cue_id.cmp(&b.cue_id)));

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<!DOCTYPE fcpxml>\n");
    xml.push_str("<fcpxml version=\"1.10\">\n");
    xml.push_str("  <resources>\n");
    xml.push_str(&format!(
        "    <format id=\"r1\" name=\"{}\" frameDuration=\"{}\" width=\"{}\" height=\"{}\" colorSpace=\"1-1-1 (Rec. 709)\"/>\n",
        xml_escape(&format_name(settings.width, settings.height, fd)),
        fd.format_rational(),
        settings.width,
        settings.height,
    ));

    // Emit one <asset> resource per clip.
    for (idx, clip) in sorted.iter().enumerate() {
        let asset_id = format!("r{}", idx + 2);
        let dur_frames = fd.seconds_to_frames(clip.duration).max(1);
        let dur_str = fd.frames_to_rational(dur_frames);
        let url = path_to_file_url(&clip.path);
        let uid = format!("{:016X}{:016X}", fnv1a(url.as_bytes()), fnv1a(clip.name.as_bytes()));
        xml.push_str(&format!(
            "    <asset id=\"{asset_id}\" name=\"{}\" uid=\"{uid}\" start=\"0s\" duration=\"{dur_str}\" hasVideo=\"1\" format=\"r1\">\n",
            xml_escape(&clip.name),
        ));
        xml.push_str(&format!(
            "      <media-rep kind=\"original-media\" src=\"{}\"/>\n",
            xml_escape(&url),
        ));
        xml.push_str("    </asset>\n");
    }
    xml.push_str("  </resources>\n");

    // Compute spine entries (gaps + asset-clips) in exact frame units.
    let mut spine = String::new();
    let mut cursor_frames: u64 = 0;

    for (idx, clip) in sorted.iter().enumerate() {
        let asset_id = format!("r{}", idx + 2);
        let mut start_frames = fd.seconds_to_frames(clip.start);
        let dur_frames = fd.seconds_to_frames(clip.duration).max(1);

        if start_frames < cursor_frames {
            // Avoid invalid overlapping spine clips by snapping to cursor if previous clip overlapped.
            start_frames = cursor_frames;
        }
        if start_frames > cursor_frames {
            let gap_frames = start_frames - cursor_frames;
            spine.push_str(&format!(
                "            <gap name=\"Gap\" offset=\"{}\" start=\"0s\" duration=\"{}\"/>\n",
                fd.frames_to_rational(cursor_frames),
                fd.frames_to_rational(gap_frames),
            ));
            cursor_frames = start_frames;
        }

        spine.push_str(&format!(
            "            <asset-clip ref=\"{asset_id}\" offset=\"{}\" name=\"{}\" start=\"0s\" duration=\"{}\" format=\"r1\"/>\n",
            fd.frames_to_rational(cursor_frames),
            xml_escape(&clip.name),
            fd.frames_to_rational(dur_frames),
        ));
        cursor_frames += dur_frames;
    }

    let total_dur = fd.frames_to_rational(cursor_frames.max(1));
    let safe_project = xml_escape(project_name);

    xml.push_str("  <library>\n");
    xml.push_str("    <event name=\"Cadence\">\n");
    xml.push_str(&format!("      <project name=\"{safe_project}\">\n"));
    xml.push_str(&format!(
        "        <sequence format=\"r1\" tcStart=\"0s\" tcFormat=\"NDF\" duration=\"{total_dur}\">\n"
    ));
    xml.push_str("          <spine>\n");
    xml.push_str(&spine);
    xml.push_str("          </spine>\n");
    xml.push_str("        </sequence>\n");
    xml.push_str("      </project>\n");
    xml.push_str("    </event>\n");
    xml.push_str("  </library>\n");
    xml.push_str("</fcpxml>\n");

    xml
}

/// Write `cadence_timeline.fcpxml` to `out_path`.
pub fn write_fcpxml(
    out_path: &Path,
    project_name: &str,
    settings: RenderSettings,
    clips: &[FcpxmlClip],
) -> Result<(), CoreError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = generate_fcpxml(project_name, settings, clips);
    std::fs::write(out_path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_duration_rationalizes_standard_rates() {
        assert_eq!(FrameDuration::from_fps(23.976), FrameDuration { num: 1001, den: 24000 });
        assert_eq!(FrameDuration::from_fps(24.0), FrameDuration { num: 1, den: 24 });
        assert_eq!(FrameDuration::from_fps(25.0), FrameDuration { num: 1, den: 25 });
        assert_eq!(FrameDuration::from_fps(29.97), FrameDuration { num: 1001, den: 30000 });
        assert_eq!(FrameDuration::from_fps(30.0), FrameDuration { num: 1, den: 30 });
        assert_eq!(FrameDuration::from_fps(59.94), FrameDuration { num: 1001, den: 60000 });
        assert_eq!(FrameDuration::from_fps(60.0), FrameDuration { num: 1, den: 60 });
    }

    #[test]
    fn generates_valid_fcpxml_with_gaps_and_escaped_paths() {
        let settings = RenderSettings { width: 1920, height: 1080, fps: 30.0 };
        let clips = vec![
            FcpxmlClip {
                cue_id: 2,
                name: "Cue 2 & More".into(),
                path: PathBuf::from("/tmp/my renders/cue_0002.mov"),
                start: 3.0,
                duration: 1.5,
            },
            FcpxmlClip {
                cue_id: 1,
                name: "Cue 1".into(),
                path: PathBuf::from("/tmp/my renders/cue_0001.mov"),
                start: 1.0,
                duration: 1.0,
            },
        ];
        let xml = generate_fcpxml("Cadence Captions", settings, &clips);
        assert!(xml.contains("<fcpxml version=\"1.10\">"));
        assert!(xml.contains("frameDuration=\"1/30s\""));
        assert!(xml.contains("file:///tmp/my%20renders/cue_0001.mov"));
        assert!(xml.contains("Cue 2 &amp; More"));
        // Initial gap 0 -> 1s, clip 1 (1s -> 2s), gap 2s -> 3s, clip 2 (3s -> 4.5s)
        assert!(xml.contains("<gap name=\"Gap\" offset=\"0s\" start=\"0s\" duration=\"1s\"/>"));
        assert!(xml.contains("<asset-clip ref=\"r2\" offset=\"1s\" name=\"Cue 1\" start=\"0s\" duration=\"1s\" format=\"r1\"/>"));
        assert!(xml.contains("<gap name=\"Gap\" offset=\"2s\" start=\"0s\" duration=\"1s\"/>"));
        assert!(xml.contains("<asset-clip ref=\"r3\" offset=\"3s\" name=\"Cue 2 &amp; More\" start=\"0s\" duration=\"3/2s\" format=\"r1\"/>"));
        assert!(xml.contains("duration=\"9/2s\""));
    }
}
