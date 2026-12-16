//! Cadence core: text layout, 41 animated templates, rasteriser, SRT, FCPXML, ProRes/overlay encoding.

pub mod ease;
pub mod encode;
pub mod fcpxml;
pub mod font;
pub mod layout;
pub mod patch;
pub mod project;
pub mod render;
pub mod scene;
pub mod srt;
pub mod style;
pub mod templates;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("invalid render settings: {0}")]
    InvalidRender(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("srt: {0}")]
    Srt(String),
    #[error("ffmpeg: {0}")]
    Ffmpeg(String),
    #[error("image: {0}")]
    Image(String),
}
