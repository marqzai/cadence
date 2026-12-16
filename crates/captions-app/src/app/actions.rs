use super::state::*;
use cadence::ai_director::{
    download_runtime_and_model, installed_models, is_model_installed, run_ai_direction, total_disk_bytes, AiDirectionRequest, DirectionPreset, HardwareInfo, VariationIntensity,
};
use cadence::components::{
    ToastKind,
    ToastManager,
};
use cadence::i18n::{fmt1, fmt2, tr};
use cadence::motion::MotionStore;
use cadence::theme::{
    apply_egui_theme, install_fonts, Theme,
};
use cadence::transcribe::{
    history_dir, list_history, CueGrouping, WhisperModel,
};
use cadence::ui_state::{
    editing_style, set_editing_style,
    ConnectionEpoch, History,
};
use captions_client::{
    Editor,
};
use captions_core::font;
use captions_core::project::{
    self, AiModelTier, Config, Project,
};
use captions_core::render::RenderSettings;
use captions_core::style::Style;
use captions_core::templates::{self, TemplateDef};
use eframe::egui::{
    self,
};
use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::Instant;

impl App {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        std::thread::spawn(|| {
            let _ = font::library();
        });
        install_fonts(&cc.egui_ctx);

        let cfg_dir = project::config_dir();
        let cfg = Config::load_from(&cfg_dir);
        let initial_language = cfg.language;
        let theme = Theme::new(cfg.light_mode, cfg.reduce_motion, cfg.reduce_transparency);
        apply_egui_theme(&cc.egui_ctx, &theme);

        let mut project = Project::default();
        if let Some(def) = cfg.last_template.as_deref().and_then(templates::find) {
            project.template = def.id.to_string();
            project.style = def.default_style();
        }
        if let Some(font) = &cfg.last_font {
            project.style.font_family = font.clone();
        }
        project.add_cue(
            0.0,
            3.0,
            templates::find(&project.template).map(|d| d.sample_text).unwrap_or("Text"),
        );

        let transcript_dir = history_dir();
        let transcript_history = list_history(&transcript_dir);
        let (tx, rx) = channel();
        let editor = TargetEditor::FilmCraft;
        let now = Instant::now();
        let initial_snap = AppSnapshot {
            project: project.clone(),
            selected_cue: project.cues.first().map(|c| c.id),
            selected_word: None,
            edit_selected: false,
            srt_mode: false,
            srt_text: String::new(),
            cue_text_editor_open: false,
            preview_backdrop: PreviewBackdrop::Checker,
            preview_mode: PreviewMode::SingleCue,
            override_res: false,
            res: RenderSettings::default(),
            track_idx: 0,
            place: PlaceMode::Srt,
            light_mode: cfg.light_mode,
            reduce_motion: cfg.reduce_motion,
            reduce_transparency: cfg.reduce_transparency,
            favorites: cfg.favorites.clone(),
            transcribe_source: AudioSourceMode::LocalFile,
            transcribe_audio: None,
            transcribe_audio_track_idx: 0,
            transcribe_model: WhisperModel::Balanced,
            transcribe_lang: "auto".to_string(),
            transcribe_grouping: CueGrouping::ShortPhrases,
        };
        let brand_icon_tex = eframe::icon_data::from_png_bytes(APP_ICON_PNG).ok().map(|ic| {
            let img = egui::ColorImage::from_rgba_unmultiplied([ic.width as usize, ic.height as usize], &ic.rgba);
            cc.egui_ctx.load_texture("cadence_brand_icon", img, egui::TextureOptions::LINEAR)
        });
        let ai_hw = HardwareInfo::detect();
        let ai_recommended = ai_hw.recommended_tier();
        let ai_installed = installed_models();
        let ai_disk_bytes = total_disk_bytes();
        let ai_onboarding_open = !cfg.ai_onboarding_dismissed && ai_installed.is_empty();
        let initial_undo_limit = cfg.undo_limit;
        Self {
            presets: project::list_presets(&cfg_dir),
            cfg_dir,
            port_text: cfg.filmcraft_port.unwrap_or(Editor::FilmCraft.default_port()).to_string(),
            token_text: cfg.filmcraft_token.clone().unwrap_or_default(),
            theme_applied: Some((cfg.light_mode, cfg.reduce_motion, cfg.reduce_transparency)),
            cfg,
            selected_cue: project.cues.first().map(|c| c.id),
            selected_word: None,
            edit_selected: false,
            history: History::with_max_entries(initial_snap, initial_undo_limit),
            project,
            project_path: None,
            search: String::new(),
            category: TemplateCategory::All,
            cards: HashMap::new(),
            started: now,
            inspector_tab: InspectorTab::Style,
            font_query: String::new(),
            font_popup: false,
            srt_mode: false,
            srt_text: String::new(),
            cue_text_editor_open: false,
            preset_name: String::new(),
            transcribe_source: AudioSourceMode::LocalFile,
            transcribe_audio: None,
            transcribe_audio_track_idx: 0,
            transcribe_model: WhisperModel::Balanced,
            transcribe_lang: "auto".to_string(),
            transcribe_grouping: CueGrouping::ShortPhrases,
            transcribing: false,
            transcribe_progress: 0.0,
            transcribe_status: String::new(),
            active_transcript: transcript_history.first().cloned(),
            transcript_history,
            transcript_dir,
            brand_icon_tex,
            preview_tex: None,
            preview_cache_key: 0,
            preview_rgba_buf: Vec::new(),
            preview_backdrop: PreviewBackdrop::Checker,
            preview_mode: PreviewMode::SingleCue,
            play: true,
            t: 0.0,
            last_tick: now,
            preview_dur: captions_core::encode::PREVIEW_DURATION,
            editor,
            info: None,
            connected: false,
            connecting: false,
            refreshing_sequence: false,
            window_focused: true,
            last_auto_sync: now,
            connection_epoch: ConnectionEpoch::default(),
            track_idx: 0,
            place: PlaceMode::Srt,
            override_res: false,
            res: RenderSettings::default(),
            busy: false,
            popover: OpenPopover::None,
            prefs_tab: PrefsTab::General,
            about_help_open: false,
            about_help_tab: AboutHelpTab::About,
            ffmpeg_ok: None,
            ai_hw,
            ai_installed,
            ai_disk_bytes,
            ai_onboarding_open,
            ai_onboarding_tier: ai_recommended,
            ai_preset: DirectionPreset::Auto,
            ai_intensity: VariationIntensity::Balanced,
            ai_prompt: String::new(),
            ai_regroup: true,
            ai_downloading: None,
            ai_download_cancel: None,
            ai_running: false,
            ai_status: String::new(),
            ai_run_cancel: None,
            ai_last_summary: None,
            log_open: false,
            log: vec![tr(initial_language, "Ready to create kinetic captions.").to_string()],
            toasts: ToastManager::default(),
            motion: MotionStore::default(),
            last_frame: now,
            tx,
            rx,
        }
    }

    pub(super) fn theme(&self) -> Theme {
        Theme::new(self.cfg.light_mode, self.cfg.reduce_motion, self.cfg.reduce_transparency)
    }

    pub(super) fn save_cfg(&mut self) {
        if let Err(e) = self.cfg.save_to(&self.cfg_dir) {
            let lang = self.cfg.language;
            self.notify(ToastKind::Error, fmt1(lang, "Could not save settings: {0}", e));
        }
    }

    pub(super) fn say(&mut self, s: impl Into<String>) {
        self.log.push(s.into());
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    pub(super) fn notify(&mut self, kind: ToastKind, s: impl Into<String>) {
        let text = s.into();
        self.say(text.clone());
        self.toasts.push(kind, text);
    }

    pub(super) fn current_def(&self) -> &'static TemplateDef {
        self.editing_style().0
    }

    pub(super) fn editing_cue(&self) -> Option<u64> {
        if self.edit_selected {
            self.selected_cue
        } else {
            None
        }
    }

    pub(super) fn preview_style(&self) -> (&'static TemplateDef, Style) {
        editing_style(&self.project, self.editing_cue())
    }

    pub(super) fn editing_style(&self) -> (&'static TemplateDef, Style) {
        if let (Some(cue_id), Some(word_idx)) = (self.selected_cue, self.selected_word) {
            if let Some(cue) = self.project.cues.iter().find(|c| c.id == cue_id) {
                if let Some(w) = cue.words.get(word_idx) {
                    let (cue_def, cue_style) = self.project.resolve(cue);
                    let def = w
                        .style
                        .template
                        .as_deref()
                        .and_then(templates::find)
                        .unwrap_or(cue_def);
                    let st = w.full_style.clone().unwrap_or(cue_style);
                    return (def, st);
                }
            }
        }
        editing_style(&self.project, self.editing_cue())
    }

    pub(super) fn set_editing_style(&mut self, template: &str, style: Style) {
        if let (Some(cue_id), Some(word_idx)) = (self.selected_cue, self.selected_word) {
            let cue_tpl_id = self
                .project
                .cues
                .iter()
                .find(|c| c.id == cue_id)
                .map(|c| self.project.resolve(c).0.id);
            if let Some(cue) = self.project.cues.iter_mut().find(|c| c.id == cue_id) {
                if let Some(w) = cue.words.get_mut(word_idx) {
                    // Only assign a per-word template when it actually differs from the cue's template!
                    if Some(template) != cue_tpl_id {
                        w.style.template = Some(template.to_string());
                    }
                    w.full_style = Some(style);
                    return;
                }
            }
        }
        let cue_id_opt = self.editing_cue();
        let prev_style = self.editing_style().1;
        set_editing_style(&mut self.project, cue_id_opt, template, style.clone());
        // Non-destructively propagate ONLY the changed field(s) to child scopes that haven't overridden that field
        if let Some(cid) = cue_id_opt {
            if let Some(cue) = self.project.cues.iter_mut().find(|c| c.id == cid) {
                for w in &mut cue.words {
                    if let Some(ref mut ws) = w.full_style {
                        ws.propagate_diff(&prev_style, &style);
                    }
                }
            }
        } else {
            for cue in &mut self.project.cues {
                if let Some(ref mut cs) = cue.style {
                    cs.propagate_diff(&prev_style, &style);
                }
                for w in &mut cue.words {
                    if let Some(ref mut ws) = w.full_style {
                        ws.propagate_diff(&prev_style, &style);
                    }
                }
            }
        }
    }

    pub(super) fn select_template(&mut self, def: &'static TemplateDef) {
        // Keep ALL existing user settings (color, opacity, stroke, shadow, typography, position, curves, speed)
        // and only populate any missing default params specific to the newly selected template!
        let mut st = self.editing_style().1;
        for p in (def.params)() {
            st.params.entry(p.key).or_insert(p.default);
        }

        if let (Some(cue_id), Some(word_idx)) = (self.selected_cue, self.selected_word) {
            if let Some(cue) = self.project.cues.iter_mut().find(|c| c.id == cue_id) {
                if let Some(w) = cue.words.get_mut(word_idx) {
                    w.style.template = Some(def.id.to_string());
                    w.full_style = Some(st);
                    let word_text = w.word.clone();
                    let word_start = w.start;
                    self.t = word_start;
                    let lang = self.cfg.language;
                    self.notify(
                        ToastKind::Success,
                        fmt2(lang, "Template \"{0}\" applied only to word \"{1}\".", def.name, word_text),
                    );
                    return;
                }
            }
        }

        self.set_editing_style(def.id, st);
        self.cfg.last_template = Some(def.id.to_string());
        self.t = 0.0;
        self.save_cfg();
        if self.edit_selected {
            if let Some(cid) = self.selected_cue {
                let lang = self.cfg.language;
                self.notify(
                    ToastKind::Info,
                    fmt2(lang, "Template \"{0}\" applied only to Cue #{1}.", def.name, cid),
                );
            }
        }
    }

    pub(super) fn settings(&self) -> RenderSettings {
        if self.override_res {
            return self.res;
        }
        match &self.info {
            Some(i) => RenderSettings { width: i.width, height: i.height, fps: i.fps as f32 },
            None => RenderSettings::default(),
        }
    }


    pub(super) fn open_project(&mut self) {
        if let Some(f) = rfd::FileDialog::new().add_filter("Cadence", &["ccproj"]).pick_file() {
            match Project::load(&f) {
                Ok(p) => {
                    self.selected_cue = p.cues.first().map(|c| c.id);
                    if self.selected_cue.is_none() {
                        self.edit_selected = false;
                    }
                    self.project = p;
                    self.srt_mode = false;
                    let snap = self.snapshot();
                    self.history.reset(snap);
                    let name = f.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    self.project_path = Some(f);
                    let lang = self.cfg.language;
                    self.notify(ToastKind::Success, fmt1(lang, "Project '{0}' loaded", name));
                }
                Err(e) => {
                    let lang = self.cfg.language;
                    self.notify(ToastKind::Error, fmt1(lang, "Invalid project: {0}", e));
                }
            }
        }
    }

    pub(super) fn save_project(&mut self) {
        let path = self
            .project_path
            .clone()
            .or_else(|| rfd::FileDialog::new().set_file_name("captions.ccproj").save_file());
        if let Some(p) = path {
            let lang = self.cfg.language;
            match self.project.save(&p) {
                Ok(()) => {
                    let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    self.project_path = Some(p);
                    self.notify(ToastKind::Success, fmt1(lang, "Project saved to {0}", name));
                }
                Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Error saving: {0}", e)),
            }
        }
    }


    pub(super) fn refresh_ai_cache(&mut self) {
        self.ai_installed = installed_models();
        self.ai_disk_bytes = total_disk_bytes();
    }

    pub(super) fn start_ai_download(&mut self, tier: AiModelTier) {
        if self.ai_downloading.is_some() {
            return;
        }
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        let tx = self.tx.clone();
        let use_vulkan = self.ai_hw.should_use_vulkan(self.cfg.ai_accel);
        let lang = self.cfg.language;
        self.ai_download_cancel = Some(cancel);
        self.ai_downloading = Some((tier, 0.01, fmt1(lang, "Preparing download for {0}...", tr(lang, tier.short_label()))));
        std::thread::spawn(move || {
            download_runtime_and_model(tier, use_vulkan, cancel_bg, |ev| {
                let _ = tx.send(Msg::AiDownload(ev));
            });
        });
    }

    pub(super) fn cancel_ai_download(&mut self) {
        if let Some(flag) = &self.ai_download_cancel {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub(super) fn start_ai_direction(&mut self, heuristic_only: bool) {
        if self.ai_running {
            return;
        }
        let lang = self.cfg.language;
        if self.project.cues.is_empty() {
            self.notify(
                ToastKind::Error,
                tr(lang, "Transcribe or add captions before generating AI direction."),
            );
            return;
        }
        let tier = if is_model_installed(self.cfg.ai_model_tier) {
            self.cfg.ai_model_tier
        } else {
            installed_models().into_iter().next().unwrap_or(self.cfg.ai_model_tier)
        };
        let req = AiDirectionRequest {
            preset: self.ai_preset,
            intensity: self.ai_intensity,
            user_prompt: self.ai_prompt.clone(),
            regroup_cues: self.ai_regroup,
            allow_system_fonts: self.cfg.ai_allow_system_fonts,
            tier,
            accel: self.cfg.ai_accel,
            use_heuristic_only: heuristic_only,
        };
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        let tx = self.tx.clone();
        let project = self.project.clone();
        let hw = self.ai_hw.clone();
        self.ai_run_cancel = Some(cancel);
        self.ai_running = true;
        self.ai_status = if heuristic_only {
            tr(lang, "Generating fast direction...").to_string()
        } else {
            fmt1(lang, "Starting local AI ({0})...", tr(lang, tier.short_label()))
        };
        std::thread::spawn(move || {
            run_ai_direction(project, req, hw, cancel_bg, |ev| {
                let _ = tx.send(Msg::AiDirector(ev));
            });
        });
    }

    pub(super) fn cancel_ai_direction(&mut self) {
        if let Some(flag) = &self.ai_run_cancel {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub(super) fn snapshot(&self) -> AppSnapshot {
        AppSnapshot {
            project: self.project.clone(),
            selected_cue: self.selected_cue,
            selected_word: self.selected_word,
            edit_selected: self.edit_selected,
            srt_mode: self.srt_mode,
            srt_text: self.srt_text.clone(),
            cue_text_editor_open: self.cue_text_editor_open,
            preview_backdrop: self.preview_backdrop,
            preview_mode: self.preview_mode,
            override_res: self.override_res,
            res: self.res,
            track_idx: self.track_idx,
            place: self.place,
            light_mode: self.cfg.light_mode,
            reduce_motion: self.cfg.reduce_motion,
            reduce_transparency: self.cfg.reduce_transparency,
            favorites: self.cfg.favorites.clone(),
            transcribe_source: self.transcribe_source,
            transcribe_audio: self.transcribe_audio.clone(),
            transcribe_audio_track_idx: self.transcribe_audio_track_idx,
            transcribe_model: self.transcribe_model,
            transcribe_lang: self.transcribe_lang.clone(),
            transcribe_grouping: self.transcribe_grouping,
        }
    }

    pub(super) fn apply_snapshot(&mut self, snap: AppSnapshot) {
        let cfg_changed = self.cfg.light_mode != snap.light_mode
            || self.cfg.reduce_motion != snap.reduce_motion
            || self.cfg.reduce_transparency != snap.reduce_transparency
            || self.cfg.favorites != snap.favorites;
        self.project = snap.project;
        self.selected_cue = snap.selected_cue;
        self.selected_word = snap.selected_word;
        self.edit_selected = snap.edit_selected;
        self.srt_mode = snap.srt_mode;
        self.srt_text = snap.srt_text;
        self.cue_text_editor_open = snap.cue_text_editor_open;
        self.preview_backdrop = snap.preview_backdrop;
        self.preview_mode = snap.preview_mode;
        self.override_res = snap.override_res;
        self.res = snap.res;
        self.track_idx = snap.track_idx;
        self.place = snap.place;
        self.cfg.light_mode = snap.light_mode;
        self.cfg.reduce_motion = snap.reduce_motion;
        self.cfg.reduce_transparency = snap.reduce_transparency;
        self.cfg.favorites = snap.favorites;
        self.transcribe_source = snap.transcribe_source;
        self.transcribe_audio = snap.transcribe_audio;
        self.transcribe_audio_track_idx = snap.transcribe_audio_track_idx;
        self.transcribe_model = snap.transcribe_model;
        self.transcribe_lang = snap.transcribe_lang;
        self.transcribe_grouping = snap.transcribe_grouping;
        if cfg_changed {
            self.save_cfg();
        }
        if let Some(cid) = self.selected_cue {
            if let Some(cue) = self.project.cues.iter().find(|c| c.id == cid) {
                if let Some(wi) = self.selected_word {
                    if wi >= cue.words.len() {
                        self.selected_word = None;
                    }
                }
            } else {
                self.selected_cue = self.project.cues.first().map(|c| c.id);
                self.selected_word = None;
            }
        }
    }

    pub(super) fn undo(&mut self) {
        let mut snap = self.snapshot();
        if self.history.undo(&mut snap) {
            self.apply_snapshot(snap);
            let lang = self.cfg.language;
            self.notify(ToastKind::Info, fmt1(lang, "Undone ({0} in history)", self.history.undo_len()));
        }
    }

    pub(super) fn redo(&mut self) {
        let mut snap = self.snapshot();
        if self.history.redo(&mut snap) {
            self.apply_snapshot(snap);
            let lang = self.cfg.language;
            self.notify(ToastKind::Info, fmt1(lang, "Redone ({0} to redo)", self.history.redo_len()));
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.popover = OpenPopover::None;
            self.font_popup = false;
            self.about_help_open = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.about_help_open = !self.about_help_open;
            if self.about_help_open {
                self.popover = OpenPopover::None;
                self.font_popup = false;
                if self.ffmpeg_ok.is_none() {
                    self.ffmpeg_ok = Some(captions_core::encode::ffmpeg_available());
                }
            }
        }
        if !typing && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.play = !self.play;
        }
        if !typing && !self.busy {
            let redo_key = ctx.input(|i| {
                (i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z))
                    || (i.modifiers.command && i.key_pressed(egui::Key::Y))
            });
            let undo_key = ctx.input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z));
            if redo_key {
                self.redo();
            } else if undo_key {
                self.undo();
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) && !self.busy {
            self.save_project();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) && !self.busy {
            self.open_project();
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)) && !self.busy && self.connected {
            self.start_push(None);
        }
    }

    // ========================================================================
    // 1. Floating Glass Top Bar
    // ========================================================================

}
