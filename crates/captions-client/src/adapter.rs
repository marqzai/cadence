//! Unified editor adapter abstraction shared by FilmCraft, EffectCraft, DaVinci Resolve Studio, and future editors.

use crate::{Result, SequenceInfo};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// Request to place an already-imported media item on a video track at a timeline timestamp.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceClipRequest {
    pub item_id: Value,
    /// Editor-specific track identifier (e.g. FilmCraft track id, Resolve 1-based track index, or `Null` for EffectCraft).
    pub track: Value,
    /// Timeline start time in seconds (>= 0).
    pub start: f64,
    /// Clip duration in seconds (informational for editors that need it).
    pub duration: f64,
}

/// Reference to a newly placed clip on the editor timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedClip {
    pub clip_id: Value,
    pub track: Value,
    pub start: f64,
}

/// Identifies the active project + timeline/sequence in an editor, used to prevent accidental
/// replacements when the user switches projects or timelines between pushes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EditorTargetIdentity {
    pub target_id: Value,
    pub project_path: Option<String>,
}

/// Common interface implemented by every live editor connector.
pub trait EditorAdapter: Send {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn inspect_sequence(&mut self) -> Result<SequenceInfo>;
    fn target_identity(&mut self) -> Result<EditorTargetIdentity>;
    fn add_video_track(&mut self) -> Result<Value>;
    fn import_clip(&mut self, path: &Path) -> Result<Value>;
    fn place_clip(&mut self, req: PlaceClipRequest) -> Result<PlacedClip>;
    fn remove_clip(&mut self, clip_id: &Value) -> Result<()>;
    fn set_playhead(&mut self, seconds: f64) -> Result<()>;
}
