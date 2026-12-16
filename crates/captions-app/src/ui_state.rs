//! Non-rendering UI state helpers: card animation frames, async jobs.

use std::io::Cursor;
use std::time::{Duration, Instant};
use captions_core::{project::Project, style::Style, templates::{self, TemplateDef}};

/// Generic snapshot-based Undo/Redo history with automatic gesture coalescing for drags/sliders.
pub struct History<T> {
    undo_stack: Vec<T>,
    redo_stack: Vec<T>,
    last_snapshot: T,
    last_edit: Option<Instant>,
    coalescing: bool,
    max_entries: usize,
}

pub type ProjectHistory = History<Project>;

impl<T: Clone + PartialEq> History<T> {
    pub fn new(initial: T) -> Self {
        Self::with_max_entries(initial, captions_core::project::DEFAULT_UNDO_LIMIT)
    }

    pub fn with_max_entries(initial: T, max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_snapshot: initial,
            last_edit: None,
            coalescing: false,
            max_entries: max_entries.max(1),
        }
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn set_max_entries(&mut self, max_entries: usize) {
        self.max_entries = max_entries.max(1);
        if self.undo_stack.len() > self.max_entries {
            let excess = self.undo_stack.len() - self.max_entries;
            self.undo_stack.drain(0..excess);
        }
    }

    /// Reset history (e.g. after loading a new project file from disk).
    pub fn reset(&mut self, current: T) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_snapshot = current;
        self.last_edit = None;
        self.coalescing = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    /// Call once per frame after UI mutations. Coalesces continuous drags/bursts into one undo step.
    pub fn track(&mut self, current: &T, pointer_down: bool) {
        let now = Instant::now();
        if current != &self.last_snapshot {
            let within_burst = self
                .last_edit
                .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(450));
            if !(self.coalescing && (pointer_down || within_burst)) {
                self.undo_stack.push(self.last_snapshot.clone());
                if self.undo_stack.len() > self.max_entries {
                    self.undo_stack.remove(0);
                }
                self.redo_stack.clear();
                self.coalescing = true;
            }
            self.last_snapshot = current.clone();
            self.last_edit = Some(now);
        } else if !pointer_down
            && self
                .last_edit
                .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_millis(450))
        {
            self.coalescing = false;
        }
    }

    pub fn undo(&mut self, current: &mut T) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(current.clone());
        *current = prev.clone();
        self.last_snapshot = prev;
        self.coalescing = false;
        self.last_edit = None;
        true
    }

    pub fn redo(&mut self, current: &mut T) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(current.clone());
        *current = next.clone();
        self.last_snapshot = next;
        self.coalescing = false;
        self.last_edit = None;
        true
    }
}

pub fn srt_draft_dirty(editing: bool, draft: &str, project: &Project) -> bool {
    editing && draft != project.export_srt()
}

/// Advance within the slider's range, including when a frame crosses the loop boundary.
pub fn advance_preview(time: f32, elapsed: f32, duration: f32) -> f32 {
    (time + elapsed).rem_euclid(duration.max(0.1))
}

/// Resolve the style currently being edited; `None` means the project default.
pub fn editing_style(project: &Project, cue_id: Option<u64>) -> (&'static TemplateDef, Style) {
    if let Some(cue) = cue_id.and_then(|id| project.cues.iter().find(|cue| cue.id == id)) {
        project.resolve(cue)
    } else {
        (templates::find(&project.template).unwrap_or(&templates::all()[0]), project.style.clone())
    }
}

pub fn set_editing_style(project: &mut Project, cue_id: Option<u64>, template: &str, style: Style) {
    if let Some(cue) = cue_id.and_then(|id| project.cues.iter_mut().find(|cue| cue.id == id)) {
        cue.template = Some(template.to_string());
        cue.style = Some(style);
    } else {
        project.template = template.to_string();
        project.style = style;
    }
}

#[derive(Default)]
pub struct ConnectionEpoch(u64);

impl ConnectionEpoch {
    pub fn invalidate(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }

    pub fn is_current(&self, epoch: u64) -> bool {
        self.0 == epoch
    }

    pub fn current(&self) -> u64 {
        self.0
    }
}

pub fn parse_port(text: &str) -> Result<u16, &'static str> {
    text.trim().parse::<u16>().ok().filter(|port| *port != 0).ok_or("enter a valid port between 1 and 65535")
}

pub struct GifFrames {
    pub size: [usize; 2],
    pub frames: Vec<(Vec<u8>, u32)>, // rgba, delay ms
    pub total_ms: u32,
}

pub fn decode_gif(bytes: &[u8]) -> Option<GifFrames> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut dec = opts.read_info(Cursor::new(bytes)).ok()?;
    let size = [dec.width() as usize, dec.height() as usize];
    let mut frames = Vec::new();
    let mut total = 0;
    while let Ok(Some(f)) = dec.read_next_frame() {
        let delay = (f.delay.max(2) as u32) * 10;
        total += delay;
        frames.push((f.buffer.to_vec(), delay));
    }
    if frames.is_empty() {
        return None;
    }
    Some(GifFrames { size, frames, total_ms: total })
}

impl GifFrames {
    pub fn frame_at(&self, ms: u128) -> usize {
        let mut t = (ms % self.total_ms.max(1) as u128) as u32;
        for (i, (_, d)) in self.frames.iter().enumerate() {
            if t < *d {
                return i;
            }
            t -= d;
        }
        self.frames.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_keeps_looping_with_a_clamped_slider() {
        let mut time = 0.0;
        let mut wraps = 0;
        for _ in 0..250 {
            let next = advance_preview(time, 0.05, 3.0).clamp(0.0, 3.0);
            if next < time { wraps += 1; }
            time = next;
        }
        assert!(wraps >= 4);
        assert!(time < 3.0);
        assert!((advance_preview(2.9, 0.3, 3.0) - 0.2).abs() < 0.0001);
    }

    #[test]
    fn srt_draft_tracks_pending_changes() {
        let mut project = Project::default();
        project.add_cue(0.0, 1.0, "Hello");
        let original = project.export_srt();
        let edited = original.replace("Hello", "Goodbye");
        assert!(!srt_draft_dirty(true, &original, &project));
        assert!(srt_draft_dirty(true, &edited, &project));
        assert!(!srt_draft_dirty(false, &edited, &project));
        assert!(project.replace_srt("invalid").is_err());
        assert!(srt_draft_dirty(true, &edited, &project));
        project.replace_srt(&edited).unwrap();
        assert!(!srt_draft_dirty(true, &project.export_srt(), &project));
    }

    #[test]
    fn stale_connection_results_are_rejected() {
        let mut epoch = ConnectionEpoch::default();
        let first = epoch.invalidate();
        let second = epoch.invalidate();
        assert!(!epoch.is_current(first));
        assert!(epoch.is_current(second));
    }

    #[test]
    fn invalid_port_does_not_fall_back_to_another_editor() {
        assert_eq!(parse_port(" 9886 "), Ok(9886));
        for value in ["", "0", "abc", "65536"] {
            assert!(parse_port(value).is_err());
        }
    }

    #[test]
    fn editing_selected_cue_keeps_other_cues_and_project_default() {
        let mut project = Project::default();
        let a = project.add_cue(0.0, 1.0, "um");
        let b = project.add_cue(1.0, 2.0, "dois");
        let original = project.style.clone();
        let mut selected = editing_style(&project, Some(a)).1;
        selected.size = 250.0;
        set_editing_style(&mut project, Some(a), "wave", selected.clone());
        assert_eq!(editing_style(&project, Some(a)).0.id, "wave");
        assert_eq!(editing_style(&project, Some(a)).1, selected);
        assert_eq!(editing_style(&project, Some(b)).1, original);
        assert_eq!(editing_style(&project, None).1, original);
    }

    #[test]
    fn embedded_previews_decode_and_loop() {
        assert_eq!(crate::previews_gen::PREVIEWS.len(), captions_core::templates::all().len());
        for (id, bytes) in crate::previews_gen::PREVIEWS {
            let g = decode_gif(bytes).unwrap_or_else(|| panic!("{id} does not decode"));
            assert_eq!(g.size, [256, 144]);
            assert!(g.frames.len() > 10);
            assert_eq!(g.frame_at(0), 0);
            assert!(g.frame_at(g.total_ms as u128 + 1) < g.frames.len());
        }
    }

    #[test]
    fn project_history_undo_redo_and_coalescing() {
        let mut p = Project::default();
        let mut hist = ProjectHistory::new(p.clone());
        assert!(!hist.can_undo());
        assert!(!hist.can_redo());

        p.style.size = 120.0;
        hist.track(&p, true);
        p.style.size = 140.0;
        hist.track(&p, true);
        assert_eq!(hist.undo_len(), 1);

        assert!(hist.undo(&mut p));
        assert_eq!(p.style.size, 110.0);
        assert!(hist.can_redo());

        assert!(hist.redo(&mut p));
        assert_eq!(p.style.size, 140.0);
        assert!(!hist.can_redo());

        assert!(hist.undo(&mut p));
        p.style.size = 88.0;
        hist.track(&p, false);
        assert!(!hist.can_redo());
        assert_eq!(hist.undo_len(), 1);
    }

    #[test]
    fn history_respects_configurable_max_entries() {
        let mut val = 0usize;
        let mut hist = History::with_max_entries(val, 5);
        assert_eq!(hist.max_entries(), 5);
        for next in 1..=7 {
            hist.coalescing = false;
            val = next;
            hist.track(&val, false);
        }
        assert_eq!(hist.undo_len(), 5);

        hist.set_max_entries(2);
        assert_eq!(hist.max_entries(), 2);
        assert_eq!(hist.undo_len(), 2);

        assert!(hist.undo(&mut val));
        assert_eq!(val, 6);
        assert!(hist.undo(&mut val));
        assert_eq!(val, 5);
        assert!(!hist.undo(&mut val));
    }
}
