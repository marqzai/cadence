use cadence::ai_director::{
    AiDirectorEvent, AiDownloadEvent, DirectionPreset, HardwareInfo, VariationIntensity,
};
use cadence::components::ToastManager;
use cadence::motion::MotionStore;
use cadence::transcribe::{CueGrouping, TranscriptRecord, WhisperModel};
use cadence::ui_state::{ConnectionEpoch, GifFrames, History};
use cadence::FcpxmlExportResult;
use captions_client::{Editor, SequenceInfo};
use captions_core::project::{AiModelTier, Config, Preset, Project};
use captions_core::render::RenderSettings;
use captions_core::style::Color;
use eframe::egui::{self, Color32};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

pub(super) const APP_ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/cadence-64.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TargetEditor {
    FilmCraft,
    EffectCraft,
    DaVinciResolve,
}

impl TargetEditor {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::FilmCraft => "FilmCraft",
            Self::EffectCraft => "EffectCraft",
            Self::DaVinciResolve => "DaVinci Resolve",
        }
    }

    pub(super) fn control_editor(self) -> Option<Editor> {
        match self {
            Self::FilmCraft => Some(Editor::FilmCraft),
            Self::EffectCraft => Some(Editor::EffectCraft),
            Self::DaVinciResolve => None,
        }
    }

    pub(super) fn is_resolve(self) -> bool {
        self == Self::DaVinciResolve
    }
}

pub(super) fn orientation_label(width: u32, height: u32) -> &'static str {
    if width > height {
        "Horizontal"
    } else if height > width {
        "Vertical"
    } else {
        "Square"
    }
}

pub(super) enum Msg {
    Log(String),
    Connected(TargetEditor, u64, Result<SequenceInfo, String>),
    SequenceRefreshed(TargetEditor, u64, bool, Result<SequenceInfo, String>),
    PushDone(Result<usize, String>, Project),
    PngDone(Result<usize, String>),
    FcpxmlDone(Result<FcpxmlExportResult, String>),
    Launched(TargetEditor, u64, Result<(), String>),
    TranscribeProgress(f32, String),
    TranscribeDone(Result<TranscriptRecord, String>),
    AiDownload(AiDownloadEvent),
    AiDirector(AiDirectorEvent),
}

pub(super) struct Card {
    pub(super) gif: GifFrames,
    pub(super) tex: Option<egui::TextureHandle>,
    pub(super) shown: usize,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum PlaceMode {
    Srt,
    Playhead,
    Start,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum TemplateCategory {
    All,
    Viral,
    Favorites,
    Kinetic,
    Typography,
    Effects,
    Highlight,
}

impl TemplateCategory {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Viral => "Viral",
            Self::Favorites => "Favorites",
            Self::Kinetic => "Kinetic",
            Self::Typography => "Typography",
            Self::Effects => "Effects",
            Self::Highlight => "Highlight",
        }
    }

    pub(super) fn matches(self, id: &str, is_fav: bool) -> bool {
        match self {
            Self::All => true,
            Self::Viral => matches!(
                id,
                "viral_mix"
                    | "karaoke_pop"
                    | "editorial_serif_mix"
                    | "selection_box"
                    | "torn_paper"
                    | "stacked_echo"
                    | "duo_invert"
                    | "numbered_badge"
                    | "dark_pill_caption"
                    | "split_tier_headline"
                    | "word_stagger"
                    | "marker_highlight"
                    | "zoom_punch"
                    | "box_flick"
            ),
            Self::Favorites => is_fav,
            Self::Kinetic => matches!(
                id,
                "viral_mix"
                    | "karaoke_pop"
                    | "stacked_echo"
                    | "duo_invert"
                    | "split_tier_headline"
                    | "mask_rise"
                    | "word_stagger"
                    | "letter_bounce"
                    | "wave"
                    | "letter_flip"
                    | "slide_left_blur"
                    | "slide_right_blur"
                    | "slide_top_blur"
                    | "slide_bottom_blur"
                    | "zoom_punch"
                    | "split_halves"
            ),
            Self::Typography => matches!(
                id,
                "viral_mix"
                    | "editorial_serif_mix"
                    | "curved_arc"
                    | "split_tier_headline"
                    | "saas_rack_focus"
                    | "typewriter"
                    | "scramble_decode"
                    | "number_count_up"
                    | "rotating_word"
                    | "tracking_expand"
                    | "write_on"
                    | "strike_replace"
            ),
            Self::Effects => matches!(
                id,
                "spotlight_sweep"
                    | "saas_rack_focus"
                    | "curved_arc"
                    | "gradient_flow"
                    | "blur_in"
                    | "outline_to_fill"
                    | "rgb_glitch"
                    | "extrude_3d"
                    | "reveal"
            ),
            Self::Highlight => matches!(
                id,
                "selection_box"
                    | "torn_paper"
                    | "corner_crosshair"
                    | "numbered_badge"
                    | "dark_pill_caption"
                    | "karaoke_pop"
                    | "marker_highlight"
                    | "squiggle_underline"
                    | "box_flick"
            ),
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum InspectorTab {
    Style,
    Transcribe,
    Presets,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum AudioSourceMode {
    LocalFile,
    TimelineTrack,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum PreviewBackdrop {
    Checker,
    Dark,
    Light,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum PreviewMode {
    SingleCue,
    FullSequence,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum OpenPopover {
    None,
    Connection,
    Preferences,
    ExportMenu,
    AiDirector,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum PrefsTab {
    General,
    AiAutomation,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub(super) enum AboutHelpTab {
    About,
    Help,
}

/// Complete undoable snapshot covering ALL project edits and app customizations.
#[derive(Clone, PartialEq)]
pub(super) struct AppSnapshot {
    pub(super) project: Project,
    pub(super) selected_cue: Option<u64>,
    pub(super) selected_word: Option<usize>,
    pub(super) edit_selected: bool,
    pub(super) srt_mode: bool,
    pub(super) srt_text: String,
    pub(super) cue_text_editor_open: bool,
    pub(super) preview_backdrop: PreviewBackdrop,
    pub(super) preview_mode: PreviewMode,
    pub(super) override_res: bool,
    pub(super) res: RenderSettings,
    pub(super) track_idx: usize,
    pub(super) place: PlaceMode,
    pub(super) light_mode: bool,
    pub(super) reduce_motion: bool,
    pub(super) reduce_transparency: bool,
    pub(super) favorites: std::collections::BTreeSet<String>,
    pub(super) transcribe_source: AudioSourceMode,
    pub(super) transcribe_audio: Option<std::path::PathBuf>,
    pub(super) transcribe_audio_track_idx: usize,
    pub(super) transcribe_model: WhisperModel,
    pub(super) transcribe_lang: String,
    pub(super) transcribe_grouping: CueGrouping,
}

pub(crate) struct App {
    pub(super) cfg: Config,
    pub(super) cfg_dir: std::path::PathBuf,
    pub(super) project: Project,
    pub(super) project_path: Option<std::path::PathBuf>,
    pub(super) selected_cue: Option<u64>,
    pub(super) selected_word: Option<usize>,
    pub(super) edit_selected: bool,
    // gallery
    pub(super) search: String,
    pub(super) category: TemplateCategory,
    pub(super) cards: HashMap<&'static str, Card>,
    pub(super) started: Instant,
    // editor & inspector
    pub(super) inspector_tab: InspectorTab,
    pub(super) font_query: String,
    pub(super) font_popup: bool,
    pub(super) srt_mode: bool,
    pub(super) srt_text: String,
    pub(super) cue_text_editor_open: bool,
    pub(super) presets: Vec<Preset>,
    pub(super) preset_name: String,
    pub(super) history: History<AppSnapshot>,
    // transcription
    pub(super) transcribe_source: AudioSourceMode,
    pub(super) transcribe_audio: Option<std::path::PathBuf>,
    pub(super) transcribe_audio_track_idx: usize,
    pub(super) transcribe_model: WhisperModel,
    pub(super) transcribe_lang: String,
    pub(super) transcribe_grouping: CueGrouping,
    pub(super) transcribing: bool,
    pub(super) transcribe_progress: f32,
    pub(super) transcribe_status: String,
    pub(super) active_transcript: Option<TranscriptRecord>,
    pub(super) transcript_history: Vec<TranscriptRecord>,
    pub(super) transcript_dir: std::path::PathBuf,
    // preview
    pub(super) brand_icon_tex: Option<egui::TextureHandle>,
    pub(super) preview_tex: Option<egui::TextureHandle>,
    pub(super) preview_cache_key: u64,
    pub(super) preview_rgba_buf: Vec<u8>,
    pub(super) preview_backdrop: PreviewBackdrop,
    pub(super) preview_mode: PreviewMode,
    pub(super) play: bool,
    pub(super) t: f32,
    pub(super) last_tick: Instant,
    pub(super) preview_dur: f32,
    // connection & output
    pub(super) editor: TargetEditor,
    pub(super) info: Option<SequenceInfo>,
    pub(super) connected: bool,
    pub(super) connecting: bool,
    pub(super) refreshing_sequence: bool,
    pub(super) window_focused: bool,
    pub(super) last_auto_sync: Instant,
    pub(super) connection_epoch: ConnectionEpoch,
    pub(super) port_text: String,
    pub(super) token_text: String,
    pub(super) track_idx: usize,
    pub(super) place: PlaceMode,
    pub(super) override_res: bool,
    pub(super) res: RenderSettings,
    pub(super) busy: bool,
    // overlays, log & motion
    pub(super) popover: OpenPopover,
    pub(super) prefs_tab: PrefsTab,
    pub(super) about_help_open: bool,
    pub(super) about_help_tab: AboutHelpTab,
    pub(super) ffmpeg_ok: Option<bool>,
    // local AI creative director
    pub(super) ai_hw: HardwareInfo,
    pub(super) ai_installed: Vec<AiModelTier>,
    pub(super) ai_disk_bytes: u64,
    pub(super) ai_onboarding_open: bool,
    pub(super) ai_onboarding_tier: AiModelTier,
    pub(super) ai_preset: DirectionPreset,
    pub(super) ai_intensity: VariationIntensity,
    pub(super) ai_prompt: String,
    pub(super) ai_regroup: bool,
    pub(super) ai_downloading: Option<(AiModelTier, f32, String)>,
    pub(super) ai_download_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(super) ai_running: bool,
    pub(super) ai_status: String,
    pub(super) ai_run_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(super) ai_last_summary: Option<String>,
    pub(super) log_open: bool,
    pub(super) log: Vec<String>,
    pub(super) toasts: ToastManager,
    pub(super) motion: MotionStore,
    pub(super) last_frame: Instant,
    pub(super) theme_applied: Option<(bool, bool, bool)>,
    pub(super) tx: Sender<Msg>,
    pub(super) rx: Receiver<Msg>,
}

pub(super) fn color32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}


pub(super) fn color_edit(ui: &mut egui::Ui, c: &mut Color) {
    let mut col = color32(*c);
    if ui.color_edit_button_srgba(&mut col).changed() {
        *c = [col.r(), col.g(), col.b(), col.a()];
    }
}

