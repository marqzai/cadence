//! Shared logic for the Cadence panel and CLI: render cues and push them into an editor.

pub mod ai_director;
pub mod components;
pub mod glass;
pub mod i18n;
pub mod mcp;
pub mod motion;
pub mod pipeline;
pub mod previews_gen;
pub mod theme;
pub mod transcribe;
pub mod ui_state;

pub use pipeline::{
    export_fcpxml_package, export_png_sequences, push, push_resolve, push_resolve_to_dir,
    render_dir, FcpxmlExportResult, Placement, PushOptions, TrackChoice,
};
