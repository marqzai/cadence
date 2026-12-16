use super::state::*;
use cadence::components::{
    format_timecode, glass_dropdown,
    glass_text_field, icon_button, mono_badge, paint_icon, segmented_control, tactile_button, ButtonTone, Icon, ToastKind,
};
use cadence::glass::glass_card;
use cadence::i18n::{fmt1, fmt2, tr, tr_dyn};
use cadence::theme::{
    font_body, font_body_bold, font_caption,
    font_section, Theme, CONTROL_HEIGHT, RADIUS_CARD, SPACE_MD, SPACE_SM, SPACE_XS,
};
use cadence::transcribe::{
    delete_history, list_history, CueGrouping, TranscriptRecord, WhisperModel,
};
use captions_core::project::{
    self, Preset,
};
use captions_core::templates::{self};
use eframe::egui::{
    self, CornerRadius, Margin, Rect, Sense, Stroke, Vec2,
};

impl App {
    pub(super) fn transcribe_inspector(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;

        // Card 1: Audio Source + Model + Transcribe CTA
        glass_card(ui, theme, SPACE_MD, Some(p.accent), |ui| {
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint_icon(ui.painter(), ir.center(), 13.0, Icon::Sparkles, p.accent);
                ui.add(
                    egui::Label::new(egui::RichText::new(tr(lang, "Word-Level Transcription")).font(font_section()).color(p.text_primary))
                        .truncate(),
                );
            });
            ui.add_space(SPACE_SM);

            // Audio source mode: Local File vs Editor Timeline Audio Track
            ui.label(egui::RichText::new(tr(lang, "Audio source")).font(font_caption()).color(p.text_secondary));
            ui.add_space(2.0);
            let mut switched_to_timeline = false;
            ui.add_enabled_ui(!self.transcribing, |ui| {
                if segmented_control(
                    ui,
                    theme,
                    &mut self.motion,
                    "transcribe_src_seg",
                    &mut self.transcribe_source,
                    &[
                        (AudioSourceMode::LocalFile, tr(lang, "Local file")),
                        (AudioSourceMode::TimelineTrack, tr(lang, "Timeline track")),
                    ],
                    true,
                ) && self.transcribe_source == AudioSourceMode::TimelineTrack
                {
                    switched_to_timeline = true;
                }
            });
            if switched_to_timeline && self.connected && !self.connecting {
                self.refresh_sequence(false);
            }
            ui.add_space(SPACE_XS);

            let avail_w = ui.available_width();
            match self.transcribe_source {
                AudioSourceMode::LocalFile => {
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "btn_pick_audio",
                        if self.transcribe_audio.is_some() { tr(lang, "Change file…") } else { tr(lang, "Choose file…") },
                        Some(Icon::Folder),
                        ButtonTone::Secondary,
                        !self.transcribing,
                    )
                    .clicked()
                        && !self.transcribing
                    {
                        if let Some(f) = rfd::FileDialog::new()
                            .set_title(tr(lang, "Select the voiceover audio or video file"))
                            .add_filter(
                                tr(lang, "Audio & Video"),
                                &["wav", "mp3", "m4a", "flac", "ogg", "aac", "opus", "mp4", "mov", "mkv", "webm"],
                            )
                            .pick_file()
                        {
                            self.transcribe_audio = Some(f);
                        }
                    }
                    if let Some(path) = &self.transcribe_audio {
                        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or(tr(lang, "audio"));
                        ui.add_space(2.0);
                        mono_badge(ui, theme, name, Some(p.accent));
                    } else {
                        ui.label(
                            egui::RichText::new("WAV, MP3, M4A, FLAC, OGG, MP4, MOV…")
                                .font(font_caption())
                                .color(p.text_tertiary),
                        );
                    }
                }
                AudioSourceMode::TimelineTrack => {
                    if !self.connected {
                        ui.label(
                            egui::RichText::new(fmt1(
                                lang,
                                "Connect to {0} to list audio tracks from the timeline.",
                                self.editor.name(),
                            ))
                            .font(font_caption())
                            .color(p.text_tertiary),
                        );
                        ui.add_space(2.0);
                        if tactile_button(ui, theme, &mut self.motion, "btn_tr_conn", tr(lang, "Connect editor"), Some(Icon::Link), ButtonTone::Secondary, !self.connecting).clicked() {
                            self.connect();
                        }
                    } else {
                        let audio_tracks = self.info.as_ref().map(|i| i.audio_tracks.clone()).unwrap_or_default();
                        if audio_tracks.is_empty() {
                            ui.label(
                                egui::RichText::new(tr(lang, "No audio tracks found in the active timeline."))
                                    .font(font_caption())
                                    .color(p.text_tertiary),
                            );
                            if tactile_button(ui, theme, &mut self.motion, "btn_tr_refresh_empty", tr(lang, "Refresh tracks"), Some(Icon::Refresh), ButtonTone::Ghost, !self.connecting && !self.refreshing_sequence).clicked() {
                                self.refresh_sequence(true);
                            }
                        } else {
                            if self.transcribe_audio_track_idx >= audio_tracks.len()
                                || (audio_tracks[self.transcribe_audio_track_idx].clips.is_empty()
                                    && audio_tracks.iter().any(|t| !t.clips.is_empty()))
                            {
                                self.transcribe_audio_track_idx = audio_tracks
                                    .iter()
                                    .position(|t| !t.clips.is_empty())
                                    .unwrap_or(0);
                            }
                            let opts: Vec<(usize, String)> = audio_tracks
                                .iter()
                                .enumerate()
                                .map(|(idx, t)| {
                                    let suffix = if t.clips.is_empty() {
                                        tr(lang, "empty").to_string()
                                    } else {
                                        fmt1(lang, "{0} clip(s)", t.clips.len())
                                    };
                                    (idx, format!("{} · {}", t.name, suffix))
                                })
                                .collect();
                            let sel_label = opts[self.transcribe_audio_track_idx].1.clone();
                            ui.horizontal(|ui| {
                                let dd_w = (avail_w - 38.0).max(120.0);
                                ui.add_enabled_ui(!self.transcribing, |ui| {
                                    glass_dropdown(
                                        ui,
                                        theme,
                                        &mut self.motion,
                                        "timeline_audio_dd",
                                        &mut self.transcribe_audio_track_idx,
                                        &sel_label,
                                        &opts,
                                        dd_w,
                                    );
                                });
                                if icon_button(
                                    ui,
                                    theme,
                                    &mut self.motion,
                                    "btn_tr_refresh",
                                    Icon::Refresh,
                                    tr(lang, "Refresh timeline tracks"),
                                    false,
                                    CONTROL_HEIGHT,
                                )
                                .clicked()
                                {
                                    self.refresh_sequence(true);
                                }
                            });
                            let chosen = &audio_tracks[self.transcribe_audio_track_idx];
                            if chosen.clips.is_empty() {
                                ui.label(
                                    egui::RichText::new(tr(lang, "This track is empty or has no local media file."))
                                        .font(font_caption())
                                        .color(p.warning),
                                );
                            } else {
                                ui.add_space(2.0);
                                mono_badge(
                                    ui,
                                    theme,
                                    &fmt2(lang, "{0} · {1} clip(s) ready", &chosen.name, chosen.clips.len()),
                                    Some(p.success),
                                );
                            }
                        }
                    }
                }
            }

            ui.add_space(SPACE_SM);

            // Model selector ("Light - ...", "Balanced - ...", "Accurate - ...")
            ui.label(egui::RichText::new(tr(lang, "Transcription model")).font(font_caption()).color(p.text_secondary));
            ui.add_space(2.0);
            let model_opts: Vec<(WhisperModel, String)> = WhisperModel::ALL
                .iter()
                .map(|m| (*m, tr_dyn(lang, m.display_label())))
                .collect();
            let model_label = tr_dyn(lang, self.transcribe_model.display_label());
            ui.add_enabled_ui(!self.transcribing, |ui| {
                glass_dropdown(
                    ui,
                    theme,
                    &mut self.motion,
                    "whisper_model_dd",
                    &mut self.transcribe_model,
                    &model_label,
                    &model_opts,
                    avail_w,
                );
            });

            ui.add_space(SPACE_SM);

            // Language selector
            ui.label(egui::RichText::new(tr(lang, "Speech language")).font(font_caption()).color(p.text_secondary));
            ui.add_space(2.0);
            let lang_opts = vec![
                ("auto".to_string(), tr(lang, "Automatic").to_string()),
                ("pt".to_string(), tr(lang, "Portuguese (pt)").to_string()),
                ("en".to_string(), tr(lang, "English (en)").to_string()),
                ("es".to_string(), tr(lang, "Spanish (es)").to_string()),
            ];
            let lang_label = lang_opts
                .iter()
                .find(|(k, _)| k == &self.transcribe_lang)
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| self.transcribe_lang.clone());
            ui.add_enabled_ui(!self.transcribing, |ui| {
                glass_dropdown(
                    ui,
                    theme,
                    &mut self.motion,
                    "whisper_lang_dd",
                    &mut self.transcribe_lang,
                    &lang_label,
                    &lang_opts,
                    avail_w,
                );
            });

            ui.add_space(SPACE_SM);

            // Cue grouping mode
            ui.label(egui::RichText::new(tr(lang, "Generated cue format")).font(font_caption()).color(p.text_secondary));
            ui.add_space(2.0);
            segmented_control(
                ui,
                theme,
                &mut self.motion,
                "transcribe_group_seg",
                &mut self.transcribe_grouping,
                &[
                    (CueGrouping::WordByWord, tr(lang, "Word")),
                    (CueGrouping::ShortPhrases, tr(lang, "Phrases")),
                    (CueGrouping::Segments, tr(lang, "Blocks")),
                ],
                true,
            );

            ui.add_space(SPACE_MD);

            if self.transcribing {
                // Optical glass live progress bar
                let bar_w = ui.available_width();
                let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 10.0), Sense::hover());
                let br = CornerRadius::same(5);
                ui.painter().rect_filled(bar_rect, br, p.bg_glass_recessed);
                let fill_w = (bar_rect.width() * self.transcribe_progress.clamp(0.02, 1.0)).max(10.0);
                ui.painter().rect_filled(
                    Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height())),
                    br,
                    p.accent,
                );
                ui.add_space(SPACE_XS);
                ui.horizontal(|ui| {
                    ui.spinner();
                    mono_badge(ui, theme, &format!("{:.0}%", self.transcribe_progress * 100.0), Some(p.accent));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tr_dyn(lang, &self.transcribe_status)).font(font_caption()).color(p.text_secondary),
                        )
                        .truncate(),
                    );
                });
            } else {
                let can_run = match self.transcribe_source {
                    AudioSourceMode::LocalFile => self.transcribe_audio.is_some(),
                    AudioSourceMode::TimelineTrack => self
                        .info
                        .as_ref()
                        .and_then(|i| i.audio_tracks.get(self.transcribe_audio_track_idx))
                        .is_some_and(|t| !t.clips.is_empty()),
                };
                if tactile_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "btn_run_transcribe",
                    tr(lang, "Transcribe now"),
                    Some(Icon::Sparkles),
                    ButtonTone::Primary,
                    can_run,
                )
                .clicked()
                    && can_run
                {
                    self.start_transcription();
                }
            }
        });

        ui.add_space(SPACE_SM);

        // Card 2: Active Transcript (word-level timestamps preview + instant re-grouping)
        if let Some(record) = self.active_transcript.clone() {
            glass_card(ui, theme, SPACE_MD, None, |ui| {
                ui.label(egui::RichText::new(fmt1(lang, "Active · {0}", &record.audio_name)).font(font_section()).color(p.text_primary));
                ui.add_space(SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    mono_badge(ui, theme, &fmt1(lang, "{0} words", record.total_words()), Some(p.accent));
                    mono_badge(ui, theme, &format_timecode(record.duration), None);
                    mono_badge(ui, theme, &record.language, None);
                });
                ui.add_space(SPACE_XS);
                ui.horizontal_wrapped(|ui| {
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "btn_apply_tr_replace",
                        tr(lang, "Apply to captions"),
                        Some(Icon::Check),
                        ButtonTone::Secondary,
                        true,
                    )
                    .clicked()
                    {
                        self.apply_transcript_to_cues(&record, true);
                    }
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "btn_apply_tr_append",
                        tr(lang, "Append"),
                        Some(Icon::Plus),
                        ButtonTone::Ghost,
                        true,
                    )
                    .clicked()
                    {
                        self.apply_transcript_to_cues(&record, false);
                    }
                });

                ui.add_space(SPACE_SM);
                let words = record.all_words();
                egui::ScrollArea::vertical()
                    .id_salt("active_transcript_words")
                    .max_height(150.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for w in words.iter().take(250) {
                            ui.horizontal(|ui| {
                                mono_badge(ui, theme, &format!("{:.2}s", w.start), None);
                                ui.label(egui::RichText::new(&w.word).font(font_body()).color(p.text_primary));
                            });
                        }
                        if words.len() > 250 {
                            ui.label(
                                egui::RichText::new(fmt1(lang, "+ {0} additional words loaded…", words.len() - 250))
                                    .font(font_caption())
                                    .color(p.text_tertiary),
                            );
                        }
                    });
            });
            ui.add_space(SPACE_SM);
        }

        // Card 3: Transcript History
        let mut load_rec: Option<TranscriptRecord> = None;
        let mut del_id: Option<String> = None;

        glass_card(ui, theme, SPACE_MD, None, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr(lang, "Transcription History")).font(font_section()).color(p.text_primary));
                mono_badge(ui, theme, &format!("{}", self.transcript_history.len()), None);
            });
            ui.add_space(SPACE_XS);

            if self.transcript_history.is_empty() {
                ui.label(
                    egui::RichText::new(tr(lang, "Your saved transcriptions will appear here for 1-click reload."))
                        .font(font_caption())
                        .color(p.text_tertiary),
                );
            } else {
                for rec in &self.transcript_history {
                    let is_active = self.active_transcript.as_ref().is_some_and(|a| a.id == rec.id);
                    egui::Frame::NONE
                        .fill(if is_active { p.accent_subtle } else { p.bg_glass_recessed })
                        .stroke(Stroke::new(1.0, if is_active { p.accent.gamma_multiply(0.6) } else { p.hairline }))
                        .corner_radius(CornerRadius::same(RADIUS_CARD as u8))
                        .inner_margin(Margin::same(SPACE_SM as i8))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width()).max(120.0));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&rec.audio_name).font(font_body_bold()).color(p.text_primary),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if icon_button(ui, theme, &mut self.motion, ("del_hist", &rec.id), Icon::Trash, tr(lang, "Remove from history"), false, 24.0).clicked() {
                                        del_id = Some(rec.id.clone());
                                    }
                                    if tactile_button(ui, theme, &mut self.motion, ("load_hist", &rec.id), tr(lang, "Load"), None, ButtonTone::Secondary, true).clicked() {
                                        load_rec = Some(rec.clone());
                                    }
                                });
                            });
                            ui.add_space(2.0);
                            ui.horizontal_wrapped(|ui| {
                                mono_badge(ui, theme, &tr_dyn(lang, &rec.model_tier), None);
                                mono_badge(ui, theme, &fmt1(lang, "{0} w.", rec.total_words()), None);
                                ui.label(egui::RichText::new(&rec.created_at).font(font_caption()).color(p.text_tertiary));
                            });
                        });
                    ui.add_space(SPACE_XS);
                }
            }
        });

        if let Some(rec) = load_rec {
            self.apply_transcript_to_cues(&rec, true);
            self.active_transcript = Some(rec);
        }
        if let Some(id) = del_id {
            match delete_history(&self.transcript_dir, &id) {
                Ok(()) => {
                    if self.active_transcript.as_ref().is_some_and(|a| a.id == id) {
                        self.active_transcript = None;
                    }
                    self.transcript_history = list_history(&self.transcript_dir);
                    self.notify(ToastKind::Info, tr(lang, "Transcription removed from history"));
                }
                Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Error removing from history: {0}", e)),
            }
        }
    }


    pub(super) fn presets_inspector(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;

        glass_card(ui, theme, SPACE_MD, None, |ui| {
            ui.label(egui::RichText::new(tr(lang, "Save Current Preset")).font(font_section()).color(p.text_primary));
            ui.add_space(SPACE_XS);
            glass_text_field(ui, theme, &mut self.preset_name, tr(lang, "Preset name…"), f32::INFINITY, None, false, false);
            ui.add_space(SPACE_XS);
            let name = self.preset_name.trim().to_string();
            let exists = self.presets.iter().any(|preset| preset.name == name);
            ui.horizontal(|ui| {
                if tactile_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "preset_save",
                    if exists { tr(lang, "Update") } else { tr(lang, "Save") },
                    Some(Icon::Save),
                    ButtonTone::Primary,
                    !name.is_empty(),
                )
                .clicked()
                    && !name.is_empty()
                {
                    let (def, style) = self.editing_style();
                    let preset = Preset { name: name.clone(), template: def.id.to_string(), style };
                    match project::save_preset(&self.cfg_dir, &preset) {
                        Ok(()) => {
                            self.presets = project::list_presets(&self.cfg_dir);
                            self.notify(ToastKind::Success, fmt1(lang, "Preset '{0}' saved", &preset.name));
                        }
                        Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Could not save preset: {0}", e)),
                    }
                }
                if tactile_button(ui, theme, &mut self.motion, "preset_import", tr(lang, "Import JSON"), Some(Icon::Folder), ButtonTone::Secondary, true).clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("preset", &["json"]).pick_file() {
                        match project::import_preset(&f) {
                            Ok(mut pr) => {
                                if self.presets.iter().any(|existing| existing.name == pr.name) {
                                    pr.name = project::unique_preset_name(&self.presets, &pr.name, tr(lang, "imported"));
                                }
                                match project::save_preset(&self.cfg_dir, &pr) {
                                    Ok(()) => {
                                        self.presets = project::list_presets(&self.cfg_dir);
                                        self.notify(ToastKind::Success, fmt1(lang, "Preset '{0}' imported", &pr.name));
                                    }
                                    Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Could not import preset: {0}", e)),
                                }
                            }
                            Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Invalid preset: {0}", e)),
                        }
                    }
                }
            });
        });

        ui.add_space(SPACE_SM);

        let mut apply = None;
        let mut del = None;
        let mut dup = None;
        let mut export = None;

        if self.presets.is_empty() {
            glass_card(ui, theme, SPACE_MD, None, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(SPACE_XS);
                    ui.label(egui::RichText::new(tr(lang, "No saved presets")).font(font_body_bold()).color(p.text_secondary));
                    ui.label(
                        egui::RichText::new(tr(lang, "Save template, font, and color combinations to reuse in 1 click."))
                            .font(font_caption())
                            .color(p.text_tertiary),
                    );
                    ui.add_space(SPACE_XS);
                });
            });
        } else {
            for pr in &self.presets {
                glass_card(ui, theme, SPACE_MD, None, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(egui::RichText::new(&pr.name).font(font_body_bold()).color(p.text_primary));
                            mono_badge(ui, theme, &pr.template, None);
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, theme, &mut self.motion, ("del_pr", &pr.name), Icon::Trash, tr(lang, "Remove preset"), false, 26.0).clicked() {
                                del = Some(pr.name.clone());
                            }
                            if icon_button(ui, theme, &mut self.motion, ("exp_pr", &pr.name), Icon::Download, tr(lang, "Export JSON"), false, 26.0).clicked() {
                                export = Some(pr.clone());
                            }
                            if icon_button(ui, theme, &mut self.motion, ("dup_pr", &pr.name), Icon::Copy, tr(lang, "Duplicate preset"), false, 26.0).clicked() {
                                dup = Some(pr.clone());
                            }
                            if tactile_button(ui, theme, &mut self.motion, ("app_pr", &pr.name), tr(lang, "Apply"), None, ButtonTone::Secondary, true).clicked() {
                                apply = Some(pr.clone());
                            }
                        });
                    });
                });
                ui.add_space(SPACE_XS);
            }
        }

        if let Some(pr) = apply {
            if let Some(def) = templates::find(&pr.template) {
                self.set_editing_style(def.id, pr.style);
                self.notify(ToastKind::Success, fmt1(lang, "Preset '{0}' applied", &pr.name));
            } else {
                self.notify(ToastKind::Error, fmt1(lang, "Template '{0}' not found", &pr.template));
            }
        }
        if let Some(mut pr) = dup {
            pr.name = project::unique_preset_name(&self.presets, &pr.name, tr(lang, "copy"));
            match project::save_preset(&self.cfg_dir, &pr) {
                Ok(()) => {
                    self.presets = project::list_presets(&self.cfg_dir);
                    self.notify(ToastKind::Success, fmt1(lang, "Preset '{0}' created", &pr.name));
                }
                Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Could not duplicate preset: {0}", e)),
            }
        }
        if let Some(pr) = export {
            if let Some(f) = rfd::FileDialog::new().set_file_name(format!("{}.json", pr.name)).save_file() {
                match project::export_preset(&pr, &f) {
                    Ok(()) => self.notify(ToastKind::Success, fmt1(lang, "Preset exported to {0}", f.display())),
                    Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Could not export preset: {0}", e)),
                }
            }
        }
        if let Some(n) = del {
            match project::delete_preset(&self.cfg_dir, &n) {
                Ok(()) => {
                    self.presets = project::list_presets(&self.cfg_dir);
                    self.notify(ToastKind::Info, fmt1(lang, "Preset '{0}' removed", &n));
                }
                Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Could not remove preset: {0}", e)),
            }
        }
    }

    // ========================================================================
    // 5. Slim Status Bar + Expandable Activity Log Drawer
    // ========================================================================

}
