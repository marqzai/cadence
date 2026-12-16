//! Shared rendering, export, and editor-push pipeline for the Cadence panel, CLI, and MCP server.

mod control;
mod export;
mod resolve;
#[cfg(test)]
mod tests;

pub use control::push;
pub use export::{export_fcpxml_package, export_png_sequences, FcpxmlExportResult};
pub use resolve::{push_resolve, push_resolve_to_dir};

use captions_core::project::data_dir;
use captions_core::render::RenderSettings;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Placement {
    /// Exactly at the cue times (SRT timing).
    SrtTimes,
    /// First cue starts at the editor playhead, others keep their spacing.
    Playhead,
    /// First cue starts at 0.
    Start,
}

#[derive(Clone, Debug)]
pub enum TrackChoice {
    /// Reuse the track used before for these cues, else create a new one (FilmCraft).
    Auto,
    New,
    Existing(Value),
}

#[derive(Clone, Debug)]
pub struct PushOptions {
    pub settings: RenderSettings,
    pub placement: Placement,
    pub track: TrackChoice,
    /// Only these cue ids (None = all).
    pub only: Option<Vec<u64>>,
    /// Re-render and replace even when the cue is unchanged.
    pub force: bool,
}

pub fn render_dir() -> PathBuf {
    data_dir().join("renders")
}

pub(super) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub(super) fn frame_progress(id: u64, log: &mut dyn FnMut(String)) -> impl FnMut(usize, usize) + '_ {
    let mut last = std::time::Instant::now();
    move |done, total| {
        if done == total || last.elapsed() >= std::time::Duration::from_secs(1) {
            log(format!("cue {id}: {done}/{total} frames"));
            last = std::time::Instant::now();
        }
    }
}
