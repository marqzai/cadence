//! Local AI Creative Director: hardware detection, on-demand llama.cpp + GGUF
//! model management, LLM-driven caption direction, heuristic fallback, and
//! validated 3-level (Global / Cue / Word) project application.

mod apply;
mod download;
mod hardware;
mod heuristic;
mod llm;
mod storage;
mod types;
#[cfg(test)]
mod tests;

pub use apply::{apply_plan_to_project, parse_hex_color};
pub use download::{download_runtime_and_model, AiDownloadEvent};
pub use hardware::HardwareInfo;
pub use heuristic::generate_heuristic_plan;
pub use llm::{build_director_prompts, extract_json_object, run_ai_direction};
pub use storage::{
    ai_bin_dir, ai_models_dir, ai_root_dir, delete_model, find_llama_cli, format_bytes,
    installed_models, is_model_installed, model_disk_bytes, model_path, total_disk_bytes,
};
pub use types::{
    AiCueOverridePlan, AiDirectionRequest, AiDirectorEvent, AiDirectorPlan, AiGlobalPlan,
    AiPalette, AiRegroupRange, AiWordOverridePlan, ApplyReport, DirectionPreset,
    VariationIntensity, BUNDLED_FAMILIES,
};
