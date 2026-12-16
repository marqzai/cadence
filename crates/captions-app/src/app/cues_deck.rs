use super::state::*;
use cadence::components::{
    filter_chip, format_timecode, glass_multiline_field, icon_button, mono_badge, tactile_button, ButtonTone, Icon, ToastKind,
};
use cadence::glass::glass_card;
use cadence::i18n::{fmt1, tr};
use cadence::theme::{
    font_body, font_body_bold, font_caption,
    font_section, Theme, CONTROL_HEIGHT, RADIUS_CONTROL, SPACE_MD, SPACE_SM, SPACE_XS,
};
use cadence::ui_state::srt_draft_dirty;
use captions_core::templates::{self};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2,
};

impl App {
    pub(super) fn cues_deck(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;
        let dirty = srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project);

        glass_card(ui, theme, SPACE_MD, None, |ui| {
            // Header row: Title + count on left, SRT mode toggle on right
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr(lang, "Captions")).font(font_section()).color(p.text_primary));
                mono_badge(ui, theme, &format!("{}", self.project.cues.len()), None);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let toggle_resp = tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "btn_srt_mode",
                        if self.srt_mode { tr(lang, "Back to list") } else { tr(lang, "SRT Editor") },
                        None,
                        if self.srt_mode { ButtonTone::Primary } else { ButtonTone::Secondary },
                        true,
                    );
                    if toggle_resp.clicked() {
                        if self.srt_mode {
                            if dirty {
                                match self.project.replace_srt(&self.srt_text) {
                                    Ok(removed) => {
                                        if removed > 0 {
                                            self.notify(
                                                ToastKind::Warning,
                                                fmt1(
                                                    lang,
                                                    "{0} caption(s) removed; old clips remain on the timeline.",
                                                    removed,
                                                ),
                                            );
                                        } else {
                                            self.notify(ToastKind::Success, tr(lang, "SRT applied"));
                                        }
                                        self.selected_cue = self
                                            .selected_cue
                                            .filter(|id| self.project.cues.iter().any(|c| c.id == *id))
                                            .or_else(|| self.project.cues.first().map(|c| c.id));
                                        if self.selected_cue.is_none() {
                                            self.edit_selected = false;
                                        }
                                        self.srt_text = self.project.export_srt();
                                        self.srt_mode = false;
                                    }
                                    Err(e) => self.notify(
                                        ToastKind::Error,
                                        fmt1(lang, "Invalid SRT: {0} (fix it or click Discard)", e),
                                    ),
                                }
                            } else {
                                self.srt_mode = false;
                            }
                        } else {
                            self.srt_text = self.project.export_srt();
                            self.srt_mode = true;
                        }
                    }
                });
            });

            ui.add_space(SPACE_XS);

            // Action toolbar (wraps cleanly without overflowing right)
            ui.add_enabled_ui(!self.srt_mode, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if tactile_button(ui, theme, &mut self.motion, "btn_add_cue", tr(lang, "New"), Some(Icon::Plus), ButtonTone::Secondary, !self.srt_mode).clicked() {
                        let start = self.project.cues.iter().map(|c| c.end).fold(0.0, f64::max);
                        let id = self.project.add_cue(start, start + 3.0, tr(lang, "New caption"));
                        self.selected_cue = Some(id);
                    }
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "btn_open_transcribe",
                        tr(lang, "Transcribe Audio"),
                        Some(Icon::Sparkles),
                        if self.inspector_tab == InspectorTab::Transcribe { ButtonTone::Primary } else { ButtonTone::Secondary },
                        !self.srt_mode,
                    )
                    .clicked()
                    {
                        self.inspector_tab = InspectorTab::Transcribe;
                    }
                    if tactile_button(ui, theme, &mut self.motion, "btn_imp_srt", tr(lang, "Import SRT"), Some(Icon::Folder), ButtonTone::Ghost, !self.srt_mode).clicked() {
                        if let Some(f) = rfd::FileDialog::new().add_filter("SRT", &["srt"]).pick_file() {
                            match std::fs::read_to_string(&f)
                                .map_err(|e| e.to_string())
                                .and_then(|s| self.project.import_srt(&s).map_err(|e| e.to_string()))
                            {
                                Ok(n) => {
                                    self.notify(ToastKind::Success, fmt1(lang, "{0} captions imported", n));
                                    if self.selected_cue.is_none() {
                                        self.selected_cue = self.project.cues.first().map(|c| c.id);
                                    }
                                }
                                Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Invalid SRT: {0}", e)),
                            }
                        }
                    }
                    if tactile_button(ui, theme, &mut self.motion, "btn_bridge_gaps", tr(lang, "Close gaps"), None, ButtonTone::Ghost, !self.srt_mode && self.project.cues.len() >= 2).clicked() {
                        let closed = self.project.bridge_gaps(captions_core::project::DEFAULT_MAX_GAP_BRIDGE_SEC);
                        if closed > 0 {
                            self.notify(ToastKind::Success, fmt1(lang, "{0} empty gap(s) bridged at the midpoint.", closed));
                        } else {
                            self.notify(ToastKind::Info, tr(lang, "No small empty gaps found between captions."));
                        }
                    }
                    if tactile_button(ui, theme, &mut self.motion, "btn_exp_srt", tr(lang, "Export SRT"), Some(Icon::Download), ButtonTone::Ghost, !self.srt_mode && !self.project.cues.is_empty()).clicked() {
                        if let Some(f) = rfd::FileDialog::new().set_file_name("captions.srt").save_file() {
                            match std::fs::write(&f, self.project.export_srt()) {
                                Ok(()) => self.notify(ToastKind::Success, fmt1(lang, "SRT saved to {0}", f.display())),
                                Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Could not save SRT: {0}", e)),
                            }
                        }
                    }
                    if !self.project.cues.is_empty()
                        && icon_button(ui, theme, &mut self.motion, "btn_clear_cues", Icon::Trash, tr(lang, "Clear all captions"), false, CONTROL_HEIGHT).clicked()
                    {
                        if !self.project.clips.is_empty() || self.project.editor_clips.values().any(|clips| !clips.is_empty()) {
                            self.notify(ToastKind::Info, tr(lang, "Previously inserted clips remain on the editor timelines."));
                        }
                        self.project.cues.clear();
                        self.selected_cue = None;
                        self.edit_selected = false;
                    }
                });
            });

            ui.add_space(SPACE_SM);

            if self.srt_mode {
                glass_multiline_field(ui, theme, &mut self.srt_text, tr(lang, "Paste or edit SRT captions…"), 8, true);
                if dirty {
                    ui.add_space(SPACE_XS);
                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            "Pending changes: apply or discard the text before saving or sending.",
                        ))
                        .font(font_caption())
                        .color(p.warning),
                    );
                }
                ui.add_space(SPACE_XS);
                ui.horizontal(|ui| {
                    if tactile_button(ui, theme, &mut self.motion, "srt_apply", tr(lang, "Apply SRT"), Some(Icon::Check), ButtonTone::Primary, true).clicked() {
                        match self.project.replace_srt(&self.srt_text) {
                            Ok(removed) => {
                                if removed > 0 {
                                    self.notify(
                                        ToastKind::Warning,
                                        fmt1(
                                            lang,
                                            "{0} caption(s) removed; old clips remain on the timeline.",
                                            removed,
                                        ),
                                    );
                                } else {
                                    self.notify(ToastKind::Success, tr(lang, "SRT applied"));
                                }
                                self.selected_cue = self
                                    .selected_cue
                                    .filter(|id| self.project.cues.iter().any(|c| c.id == *id))
                                    .or_else(|| self.project.cues.first().map(|c| c.id));
                                if self.selected_cue.is_none() {
                                    self.edit_selected = false;
                                }
                                self.srt_text = self.project.export_srt();
                                self.srt_mode = false;
                            }
                            Err(e) => self.notify(ToastKind::Error, fmt1(lang, "Invalid SRT: {0}", e)),
                        }
                    }
                    if tactile_button(ui, theme, &mut self.motion, "srt_discard", tr(lang, "Discard"), None, ButtonTone::Ghost, true).clicked() {
                        self.srt_text = self.project.export_srt();
                        self.srt_mode = false;
                    }
                });
                return;
            }

            // Cue list (sole scrollable container in the center stage; dynamically fills remaining height)
            let mut remove = None;
            let sel = self.selected_cue;
            let mut new_sel = None;
            let has_sel_cue = sel.is_some() && !self.project.cues.is_empty();
            let bottom_reserve = if has_sel_cue {
                if self.cue_text_editor_open { 188.0 } else { 112.0 }
            } else {
                12.0
            };
            let list_h = (ui.available_height() - bottom_reserve).clamp(96.0, 460.0);

            egui::ScrollArea::vertical()
                .max_height(list_h)
                .min_scrolled_height(list_h)
                .auto_shrink([false, false])
                .id_salt("cues_list_scroll")
                .show(ui, |ui| {
                let row_outer_w = (ui.available_width() - 4.0).max(200.0);
                if self.project.cues.is_empty() {
                    ui.add_space(SPACE_MD);
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(tr(lang, "No captions yet")).font(font_body_bold()).color(p.text_secondary));
                        ui.label(egui::RichText::new(tr(lang, "Click '+ New' or import an .srt file")).font(font_caption()).color(p.text_tertiary));
                    });
                }
                for c in &mut self.project.cues {
                    let selected = sel == Some(c.id);
                    let row_fill = if selected { p.accent_subtle } else { Color32::TRANSPARENT };
                    let row_stroke = if selected {
                        Stroke::new(1.0, p.accent.gamma_multiply(0.55))
                    } else {
                        Stroke::new(1.0, Color32::TRANSPARENT)
                    };
                    egui::Frame::NONE
                        .fill(row_fill)
                        .stroke(row_stroke)
                        .corner_radius(CornerRadius::same(RADIUS_CONTROL as u8))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            let inner_row_w = (row_outer_w - 16.0).max(160.0);
                            ui.set_min_width(inner_row_w);
                            ui.set_max_width(inner_row_w);
                            ui.horizontal(|ui| {
                                mono_badge(ui, theme, &format!("#{}", c.id), if selected { Some(p.accent) } else { None });
                                let has_custom = c.template.is_some() || c.style.is_some();
                                let right_reserve = if has_custom { 248.0 } else { 184.0 };
                                let summary_w = (ui.available_width() - right_reserve).max(48.0);
                                let text = c.text.replace('\n', " / ");
                                let lbl = ui.add_sized(
                                    Vec2::new(summary_w, 22.0),
                                    egui::Label::new(
                                        egui::RichText::new(if text.is_empty() { tr(lang, "(empty)") } else { &text })
                                            .font(if selected { font_body_bold() } else { font_body() })
                                            .color(if selected { p.text_primary } else { p.text_secondary }),
                                    )
                                    .truncate()
                                    .sense(Sense::click()),
                                );
                                if lbl.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if lbl.clicked() {
                                    new_sel = Some(c.id);
                                }

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if icon_button(ui, theme, &mut self.motion, ("del_cue", c.id), Icon::Trash, tr(lang, "Remove caption"), false, 24.0).clicked() {
                                        remove = Some(c.id);
                                    }
                                    if c.template.is_some() || c.style.is_some() {
                                        mono_badge(ui, theme, tr(lang, "custom"), Some(p.accent_rose));
                                    }
                                    if let Some(ref tpl_id) = c.template {
                                        let short = templates::find(tpl_id).map(|d| d.name).unwrap_or(tpl_id.as_str());
                                        mono_badge(ui, theme, short, Some(p.accent));
                                    }
                                    if !c.words.is_empty() {
                                        mono_badge(ui, theme, "sync", Some(p.success));
                                    }
                                    ui.add(
                                        egui::DragValue::new(&mut c.end)
                                            .range(0.0..=f64::MAX)
                                            .speed(0.05)
                                            .suffix(" s")
                                            .max_decimals(2),
                                    );
                                    ui.label(egui::RichText::new("→").font(font_caption()).color(p.text_tertiary));
                                    ui.add(
                                        egui::DragValue::new(&mut c.start)
                                            .range(0.0..=f64::MAX)
                                            .speed(0.05)
                                            .suffix(" s")
                                            .max_decimals(2),
                                    );
                                    if c.end <= c.start {
                                        c.end = c.start + 0.1;
                                    }
                                });
                            });
                        });
                }
            });

            if let Some(id) = new_sel {
                self.selected_cue = Some(id);
                self.edit_selected = true;
                self.selected_word = None;
                self.t = if self.preview_mode == PreviewMode::FullSequence {
                    self.project
                        .cues
                        .iter()
                        .find(|c| c.id == id)
                        .map(|c| c.start as f32)
                        .unwrap_or(0.0)
                } else {
                    0.0
                };
            }
            if let Some(id) = remove {
                if self.project.clips.contains_key(&id) || self.project.editor_clips.values().any(|clips| clips.contains_key(&id)) {
                    self.notify(ToastKind::Info, tr(lang, "The previously inserted clip remains on the editor timeline."));
                }
                self.project.cues.retain(|c| c.id != id);
                if self.selected_cue == Some(id) {
                    self.selected_cue = self.project.cues.first().map(|c| c.id);
                }
            }

            // Selected Cue: Prioritized Per-Word Selector + On-Demand Text Mini-Editor
            let mut jump_to_t: Option<f32> = None;
            let mut new_selected_word: Option<Option<usize>> = None;
            let cur_t = self.t;
            let cur_sel_word = self.selected_word;
            let is_full_seq = self.preview_mode == PreviewMode::FullSequence;
            let mut toggle_text_editor = false;
            if let Some(cue) = self.selected_cue.and_then(|id| self.project.cues.iter_mut().find(|c| c.id == id)) {
                if cue.words.is_empty() {
                    cue.ensure_words();
                }
                ui.add_space(SPACE_SM);
                ui.separator();
                ui.add_space(SPACE_XS);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(fmt1(lang, "Words in cue #{0}", cue.id))
                            .font(font_caption())
                            .color(p.text_secondary),
                    );
                    if !cue.words.is_empty() {
                        mono_badge(ui, theme, &fmt1(lang, "{0} words", cue.words.len()), Some(p.success));
                    }
                    mono_badge(ui, theme, &format!("{:.2}s", cue.duration()), None);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lbl = if self.cue_text_editor_open {
                            tr(lang, "Close text")
                        } else {
                            tr(lang, "Edit text")
                        };
                        if filter_chip(ui, theme, self.cue_text_editor_open, lbl).clicked() {
                            toggle_text_editor = true;
                        }
                    });
                });

                if self.cue_text_editor_open {
                    ui.add_space(SPACE_XS);
                    let text_changed =
                        glass_multiline_field(ui, theme, &mut cue.text, tr(lang, "Type the caption text…"), 2, false).changed();
                    if text_changed || cue.words.is_empty() {
                        cue.ensure_words();
                    }
                }

                if !cue.words.is_empty() {
                    ui.add_space(SPACE_XS);
                    egui::ScrollArea::vertical()
                        .max_height(66.0)
                        .auto_shrink([false, true])
                        .id_salt("cue_words_strip_scroll")
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(SPACE_XS + 2.0, SPACE_XS + 2.0);
                                let cue_abs_start = cue.start;
                                let local_cur_t = if is_full_seq {
                                    (cur_t as f64 - cue_abs_start) as f32
                                } else {
                                    cur_t
                                };
                                let shift_down = ui.input(|i| i.modifiers.shift);
                                for (idx, w) in cue.words.iter_mut().enumerate() {
                                    let is_sel = cur_sel_word == Some(idx);
                                    let spoken_now = local_cur_t >= w.start && local_cur_t <= w.end.max(w.start + 0.12);
                                    let abs_tc = format_timecode(cue_abs_start + w.start as f64);
                                    let mark = if w.style.template.is_some() || w.full_style.is_some() {
                                        "◈ "
                                    } else if w.emphasis {
                                        "★ "
                                    } else if !w.style.is_empty() {
                                        "✦ "
                                    } else {
                                        ""
                                    };
                                    let chip_txt = format!("{mark}{} · {}", w.word, abs_tc);
                                    let mut resp = filter_chip(ui, theme, is_sel || spoken_now, &chip_txt);
                                    if let Some(ref tpl_id) = w.style.template {
                                        let tname = templates::find(tpl_id).map(|d| d.name).unwrap_or(tpl_id.as_str());
                                        resp = resp.on_hover_text(fmt1(
                                            lang,
                                            "Word template: {0} · Click: customize · Shift/Right-click: ★ emphasis",
                                            tname,
                                        ));
                                    } else {
                                        resp = resp.on_hover_text(tr(
                                            lang,
                                            "Click: customize word · Shift+click/Right-click: ★ emphasis",
                                        ));
                                    }
                                    if resp.secondary_clicked() || (resp.clicked() && shift_down) {
                                        w.emphasis = !w.emphasis;
                                    } else if resp.clicked() {
                                        if is_sel {
                                            new_selected_word = Some(None);
                                        } else {
                                            new_selected_word = Some(Some(idx));
                                            jump_to_t = Some(if is_full_seq {
                                                (cue_abs_start + w.start as f64) as f32
                                            } else {
                                                w.start
                                            });
                                        }
                                    }
                                }
                            });
                        });
                }
            } else {
                self.edit_selected = false;
                self.selected_word = None;
            }
            if toggle_text_editor {
                self.cue_text_editor_open = !self.cue_text_editor_open;
            }
            if let Some(word_opt) = new_selected_word {
                self.selected_word = word_opt;
                if word_opt.is_some() {
                    self.inspector_tab = InspectorTab::Style;
                }
            }
            if let Some(target_t) = jump_to_t {
                self.t = target_t;
                self.play = false;
            }
        });
    }

    // ========================================================================
    // 4. Right Inspector Panel (Style & Presets)
    // ========================================================================

}
