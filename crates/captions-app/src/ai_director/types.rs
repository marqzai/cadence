use captions_core::project::{AiAccelMode, AiModelTier, Project};
use serde::{Deserialize, Serialize};

pub const BUNDLED_FAMILIES: &[&str] = &[
    "Poppins",
    "Playfair Display",
    "Anton",
    "Bebas Neue",
    "Oswald",
    "Caveat",
    "Roboto Mono",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DirectionPreset {
    #[default]
    Auto,
    Viral,
    Editorial,
    HookImpact,
    Minimal,
}

impl DirectionPreset {
    pub const ALL: [Self; 5] = [
        Self::Auto,
        Self::Viral,
        Self::Editorial,
        Self::HookImpact,
        Self::Minimal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic",
            Self::Viral => "Dynamic Viral",
            Self::Editorial => "Editorial",
            Self::HookImpact => "Hook / Impact",
            Self::Minimal => "Minimalist",
        }
    }

    pub fn prompt_hint(self) -> &'static str {
        match self {
            Self::Auto => "Automatically choose the most coherent visual direction for the script's tone.",
            Self::Viral => "Dynamic social-media viral style: high energy, vibrant accent colors, rhythmic pacing, and pop/scale keywords.",
            Self::Editorial => "Refined editorial style: clean sans-serif paired with italic serif (Playfair Display) on emphasized words, refined palette, and smooth curves.",
            Self::HookImpact => "High-impact hook and retention style: strong contrast, oversized typographic callouts on turning points, and selective uppercase.",
            Self::Minimal => "Clean minimalist style: maximum legibility, restrained palette with one elegant accent color, and subtle animations.",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VariationIntensity {
    Subtle,
    #[default]
    Balanced,
    Bold,
}

impl VariationIntensity {
    pub const ALL: [Self; 3] = [Self::Subtle, Self::Balanced, Self::Bold];

    pub fn label(self) -> &'static str {
        match self {
            Self::Subtle => "Subtle",
            Self::Balanced => "Balanced",
            Self::Bold => "Bold",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AiDirectionRequest {
    pub preset: DirectionPreset,
    pub intensity: VariationIntensity,
    pub user_prompt: String,
    pub regroup_cues: bool,
    pub allow_system_fonts: bool,
    pub tier: AiModelTier,
    pub accel: AiAccelMode,
    pub use_heuristic_only: bool,
}

impl Default for AiDirectionRequest {
    fn default() -> Self {
        Self {
            preset: DirectionPreset::Auto,
            intensity: VariationIntensity::Balanced,
            user_prompt: String::new(),
            regroup_cues: true,
            allow_system_fonts: false,
            tier: AiModelTier::Balanced,
            accel: AiAccelMode::Auto,
            use_heuristic_only: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiPalette {
    pub base_hex: Option<String>,
    pub accent_hex: Option<String>,
    pub secondary_hex: Option<String>,
    pub stroke_hex: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiGlobalPlan {
    pub template: Option<String>,
    pub font: Option<String>,
    pub secondary_font: Option<String>,
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub text_case: Option<String>,
    pub curve: Option<String>,
    pub pos_y: Option<f32>,
    pub stroke_width: Option<f32>,
    pub shadow_blur: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiRegroupRange {
    pub word_start: usize,
    pub word_end: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiCueOverridePlan {
    pub cue_index: usize,
    pub role: Option<String>,
    pub template: Option<String>,
    pub font: Option<String>,
    pub color_hex: Option<String>,
    pub gradient_to_hex: Option<String>,
    pub size_scale: Option<f32>,
    pub weight: Option<u16>,
    pub italic: Option<bool>,
    pub text_case: Option<String>,
    pub pos_y: Option<f32>,
    pub curve: Option<String>,
    pub stroke_width: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiWordOverridePlan {
    pub cue_index: usize,
    pub word_index: usize,
    pub template: Option<String>,
    pub font: Option<String>,
    pub color_hex: Option<String>,
    pub gradient_to_hex: Option<String>,
    pub scale: Option<f32>,
    pub weight: Option<u16>,
    pub italic: Option<bool>,
    pub text_case: Option<String>,
    pub curve: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiDirectorPlan {
    pub summary: Option<String>,
    pub palette: AiPalette,
    pub global: AiGlobalPlan,
    pub regroup: Vec<AiRegroupRange>,
    pub cue_overrides: Vec<AiCueOverridePlan>,
    pub word_overrides: Vec<AiWordOverridePlan>,
}

#[derive(Clone, Debug)]
pub struct ApplyReport {
    pub summary: String,
    pub cues_styled: usize,
    pub words_styled: usize,
    pub regrouped: bool,
    pub used_llm: bool,
    pub note: Option<String>,
}

#[derive(Clone, Debug)]
pub enum AiDirectorEvent {
    Progress(String),
    Done {
        project: Project,
        report: ApplyReport,
    },
    Cancelled,
    Error(String),
}

// ── Main Execution Pipeline ─────────────────────────────────────────────────

