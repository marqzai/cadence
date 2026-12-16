use super::state::*;
use cadence::components::{
    format_timecode, icon_button, mono_badge, paint_icon, preview_scrubber, segmented_control, Icon,
};
use cadence::glass::glass_card;
use cadence::i18n::{fmt1, tr, tr_dyn, tr_template_desc};
use cadence::theme::{
    font_body, font_caption, font_mono, font_title, Theme, RADIUS_CONTROL, SPACE_MD, SPACE_SM, SPACE_XS,
};
use cadence::ui_state::advance_preview;
use captions_core::font;
use captions_core::render::render_frame_with_words;
use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use std::time::Instant;

impl App {
    pub(super) fn center_stage(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;
        let inner_w = ui.available_width().max(240.0);

        ui.vertical(|ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);

            // Stage Header: Active template + Scope Switcher (strictly bounded to inner_w)
            let def = self.current_def();
            ui.horizontal(|ui| {
                ui.set_width(inner_w);
                let scope_reserve = if self.selected_cue.is_some() { 190.0 } else { 0.0 };
                let title_w = (inner_w - scope_reserve - SPACE_SM).max(120.0);
                ui.allocate_ui(Vec2::new(title_w, 40.0), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(egui::RichText::new(def.name).font(font_title()).color(p.text_primary));
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(tr_template_desc(lang, def.id, def.description))
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            )
                            .truncate(),
                        );
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(cue_id) = self.selected_cue {
                        let cue_lbl = fmt1(lang, "Cue #{0}", cue_id);
                        let mut scope = self.edit_selected;
                        if segmented_control(
                            ui,
                            theme,
                            &mut self.motion,
                            "scope_seg",
                            &mut scope,
                            &[(false, tr(lang, "Project")), (true, cue_lbl.as_str())],
                            false,
                        ) {
                            self.edit_selected = scope;
                        }
                    }
                });
            });

            if !self.edit_selected
                && self
                    .selected_cue
                    .and_then(|id| self.project.cues.iter().find(|cue| cue.id == id))
                    .is_some_and(|cue| cue.template.is_some() || cue.style.is_some())
            {
                ui.add_space(SPACE_XS);
                glass_card(ui, theme, 6.0, Some(p.warning), |ui| {
                    ui.horizontal(|ui| {
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        paint_icon(ui.painter(), ir.center(), 13.0, Icon::Alert, p.warning);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(tr(
                                    lang,
                                    "The selected cue has a custom style. Switch to the cue to preview exactly how it will be inserted.",
                                ))
                                .font(font_caption())
                                .color(p.text_primary),
                            )
                            .truncate(),
                        );
                    });
                });
            }

            ui.add_space(SPACE_SM);

            // Hero Preview Canvas Card
            self.live_preview_card(ui, theme);

            ui.add_space(SPACE_SM);

            // Cue Deck (fills remaining height; scrolling happens ONLY inside the cue list)
            self.cues_deck(ui, theme);
        });
    }

    pub(super) fn live_preview_card(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;
        let has_cues = !self.project.cues.is_empty();
        let full_seq = self.preview_mode == PreviewMode::FullSequence && has_cues;

        // Compute total timeline duration for the current preview mode
        if full_seq {
            let max_end = self
                .project
                .cues
                .iter()
                .map(|c| c.end)
                .fold(0.0f64, f64::max)
                .max(0.5);
            self.preview_dur = max_end as f32;
        } else if let Some(c) = self
            .selected_cue
            .and_then(|id| self.project.cues.iter().find(|c| c.id == id))
        {
            self.preview_dur = c.duration() as f32;
        } else {
            self.preview_dur = captions_core::encode::PREVIEW_DURATION;
        }

        let now = Instant::now();
        if self.play && font::library_ready() {
            self.t = advance_preview(self.t, (now - self.last_tick).as_secs_f32(), self.preview_dur);
        }
        self.t = self.t.clamp(0.0, self.preview_dur);
        self.last_tick = now;

        // Resolve what to render at current playhead `self.t`
        let active_seq_cue = if full_seq {
            let t64 = self.t as f64;
            self.project
                .cues
                .iter()
                .enumerate()
                .find(|(_, c)| t64 >= c.start && t64 <= c.end)
                .map(|(idx, c)| {
                    let (def, st) = self.project.resolve(c);
                    let local_t = (t64 - c.start).max(0.0) as f32;
                    let dur = c.duration() as f32;
                    (idx, def, st, c.text.clone(), c.words.clone(), local_t, dur)
                })
        } else {
            None
        };

        let single_fallback = if !full_seq {
            let style = self.preview_style();
            let (text, cue_words) = match self
                .selected_cue
                .and_then(|id| self.project.cues.iter().find(|c| c.id == id))
            {
                Some(c) => (c.text.clone(), c.words.clone()),
                None => (style.0.sample_text.to_string(), Vec::new()),
            };
            Some((style.0, style.1, text, cue_words, self.t.min(self.preview_dur), self.preview_dur))
        } else {
            None
        };

        glass_card(ui, theme, SPACE_MD, None, |ui| {
            let settings = self.settings();
            let ratio = settings.width.max(1) as f32 / settings.height.max(1) as f32;

            // Top mini-toolbar inside preview bezel: Resolution + Orientation + Reload + Single/Sequence switcher + Backdrop contrast
            ui.horizontal(|ui| {
                mono_badge(
                    ui,
                    theme,
                    &format!(
                        "{}×{} · {} · {:.0}fps",
                        settings.width,
                        settings.height,
                        tr_dyn(lang, orientation_label(settings.width, settings.height)),
                        settings.fps
                    ),
                    None,
                );
                if self.connected {
                    let can_reload = !self.refreshing_sequence && !self.connecting && !self.busy;
                    let reload_resp = ui
                        .add_enabled_ui(can_reload, |ui| {
                            icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "preview_reload_timeline",
                                Icon::Refresh,
                                tr(lang, "Reload resolution and orientation from editor"),
                                false,
                                24.0,
                            )
                        })
                        .inner;
                    if reload_resp.clicked() && can_reload {
                        self.refresh_sequence(true);
                    }
                }
                if has_cues {
                    let prev_mode = self.preview_mode;
                    if segmented_control(
                        ui,
                        theme,
                        &mut self.motion,
                        "preview_mode_seg",
                        &mut self.preview_mode,
                        &[
                            (PreviewMode::SingleCue, tr(lang, "Cue")),
                            (PreviewMode::FullSequence, tr(lang, "Sequence")),
                        ],
                        false,
                    ) && self.preview_mode != prev_mode
                    {
                        self.t = if self.preview_mode == PreviewMode::FullSequence {
                            self.selected_cue
                                .and_then(|id| self.project.cues.iter().find(|c| c.id == id))
                                .map(|c| c.start as f32)
                                .unwrap_or(0.0)
                        } else {
                            0.0
                        };
                    }
                    if let Some((idx, ..)) = &active_seq_cue {
                        mono_badge(
                            ui,
                            theme,
                            &format!("#{}/{}", idx + 1, self.project.cues.len()),
                            Some(p.accent),
                        );
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    segmented_control(
                        ui,
                        theme,
                        &mut self.motion,
                        "backdrop_seg",
                        &mut self.preview_backdrop,
                        &[
                            (PreviewBackdrop::Checker, tr(lang, "Alpha")),
                            (PreviewBackdrop::Dark, tr(lang, "Dark")),
                            (PreviewBackdrop::Light, tr(lang, "Light")),
                        ],
                        false,
                    );
                });
            });
            let (pw, ph) = if ratio >= 16.0 / 9.0 {
                (640, (640.0 / ratio).round().max(1.0) as u32)
            } else if ratio >= 1.0 {
                ((360.0 * ratio).round().max(1.0) as u32, 360)
            } else {
                ((480.0 * ratio).round().max(1.0) as u32, 480)
            };

            if let Some((def, ref st, ref text, ..)) = single_fallback {
                if let Err(message) = captions_core::render::validate_text(def, text, st, pw, ph) {
                    ui.add_space(SPACE_XS);
                    mono_badge(ui, theme, &message, Some(p.warning));
                }
            }

            ui.add_space(SPACE_SM);

            if !font::library_ready() {
                ui.allocate_ui(Vec2::new(ui.available_width(), 220.0), |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(egui::RichText::new(tr(lang, "Loading system fonts…")).font(font_body()).color(p.text_secondary));
                        });
                    });
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
                return;
            }

            // Compute a lightweight fingerprint for the current preview frame so paused or unchanged
            // frames skip CPU rasterization and GPU texture upload completely.
            let frame_key = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                pw.hash(&mut h);
                ph.hash(&mut h);
                (self.preview_backdrop as u8).hash(&mut h);
                (self.preview_mode as u8).hash(&mut h);
                if let Some((idx, def, ref st, ref text, ref cue_words, local_t, dur)) = active_seq_cue {
                    1u8.hash(&mut h);
                    idx.hash(&mut h);
                    def.id.hash(&mut h);
                    text.hash(&mut h);
                    ((local_t.min(dur) * 60.0).round() as i32).hash(&mut h);
                    (dur.to_bits()).hash(&mut h);
                    if let Ok(s) = serde_json::to_string(st) {
                        s.hash(&mut h);
                    }
                    if let Ok(w) = serde_json::to_string(cue_words) {
                        w.hash(&mut h);
                    }
                } else if let Some((def, ref st, ref text, ref cue_words, local_t, dur)) = single_fallback {
                    2u8.hash(&mut h);
                    def.id.hash(&mut h);
                    text.hash(&mut h);
                    ((local_t * 60.0).round() as i32).hash(&mut h);
                    (dur.to_bits()).hash(&mut h);
                    if let Ok(s) = serde_json::to_string(st) {
                        s.hash(&mut h);
                    }
                    if let Ok(w) = serde_json::to_string(cue_words) {
                        w.hash(&mut h);
                    }
                } else {
                    0u8.hash(&mut h);
                }
                h.finish().max(1)
            };

            if self.preview_tex.is_none() || self.preview_cache_key != frame_key {
                let len = (pw * ph * 4) as usize;
                self.preview_rgba_buf.resize(len, 255);
                let backdrop = self.preview_backdrop;
                let composite = |src: &[u8], dst: &mut [u8]| {
                    let w = pw as usize;
                    let h = ph as usize;
                    for y in 0..h {
                        let ty = y >> 4;
                        let row = y * w * 4;
                        for x in 0..w {
                            let off = row + x * 4;
                            let bg: u32 = match backdrop {
                                PreviewBackdrop::Checker => if ((x >> 4) + ty) & 1 == 0 { 34 } else { 24 },
                                PreviewBackdrop::Dark => 14,
                                PreviewBackdrop::Light => 232,
                            };
                            let a = src[off + 3] as u32;
                            if a == 0 {
                                let b = bg as u8;
                                dst[off] = b;
                                dst[off + 1] = b;
                                dst[off + 2] = b;
                                dst[off + 3] = 255;
                            } else if a == 255 {
                                dst[off] = src[off];
                                dst[off + 1] = src[off + 1];
                                dst[off + 2] = src[off + 2];
                                dst[off + 3] = 255;
                            } else {
                                let bg_part = (bg * (255 - a) + 128) >> 8;
                                dst[off] = (src[off] as u32 + bg_part).min(255) as u8;
                                dst[off + 1] = (src[off + 1] as u32 + bg_part).min(255) as u8;
                                dst[off + 2] = (src[off + 2] as u32 + bg_part).min(255) as u8;
                                dst[off + 3] = 255;
                            }
                        }
                    }
                };
                if let Some((_, def, st, text, cue_words, local_t, dur)) = active_seq_cue {
                    let pm = render_frame_with_words(def, &text, &st, &cue_words, pw, ph, local_t.min(dur), dur);
                    composite(pm.data(), &mut self.preview_rgba_buf);
                } else if let Some((def, st, text, cue_words, local_t, dur)) = single_fallback {
                    let pm = render_frame_with_words(def, &text, &st, &cue_words, pw, ph, local_t, dur);
                    composite(pm.data(), &mut self.preview_rgba_buf);
                } else {
                    let w = pw as usize;
                    let h = ph as usize;
                    for y in 0..h {
                        let ty = y >> 4;
                        let row = y * w * 4;
                        for x in 0..w {
                            let off = row + x * 4;
                            let b: u8 = match backdrop {
                                PreviewBackdrop::Checker => if ((x >> 4) + ty) & 1 == 0 { 34 } else { 24 },
                                PreviewBackdrop::Dark => 14,
                                PreviewBackdrop::Light => 232,
                            };
                            self.preview_rgba_buf[off] = b;
                            self.preview_rgba_buf[off + 1] = b;
                            self.preview_rgba_buf[off + 2] = b;
                            self.preview_rgba_buf[off + 3] = 255;
                        }
                    }
                }
                let img = egui::ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &self.preview_rgba_buf);
                match &mut self.preview_tex {
                    Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                    None => self.preview_tex = Some(ui.ctx().load_texture("preview", img, egui::TextureOptions::LINEAR)),
                }
                self.preview_cache_key = frame_key;
            }

            // Responsive centered video canvas (adapts to viewport height so the Cue Deck never needs outer scroll)
            let max_w = ui.available_width().max(160.0);
            let max_h = (ui.ctx().content_rect().height() * 0.28).clamp(170.0, 260.0);
            let disp_w = max_w.min(max_h * ratio);
            let disp_h = disp_w / ratio;

            ui.vertical_centered(|ui| {
                let (canvas_rect, resp) = ui.allocate_exact_size(Vec2::new(disp_w, disp_h), Sense::click());
                let cr = CornerRadius::same(RADIUS_CONTROL as u8);
                ui.painter().add(
                    egui::epaint::RectShape::filled(canvas_rect, cr, Color32::WHITE).with_texture(
                        self.preview_tex.as_ref().unwrap().id(),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    ),
                );
                ui.painter().rect_stroke(canvas_rect, cr, Stroke::new(1.0, p.border_subtle), StrokeKind::Inside);
                if resp.clicked() {
                    self.play = !self.play;
                }
            });

            ui.add_space(SPACE_SM);

            // Floating-style Integrated Transport Bar (exact width budget so timecode never clips)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_SM;
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "btn_play_pause",
                    if self.play { Icon::Pause } else { Icon::Play },
                    tr(lang, "Play / Pause (Space)"),
                    self.play,
                    30.0,
                )
                .clicked()
                {
                    self.play = !self.play;
                }
                if icon_button(ui, theme, &mut self.motion, "btn_reset_t", Icon::Reset, tr(lang, "Back to start"), false, 30.0).clicked() {
                    self.t = 0.0;
                }

                // Measure exact rendered width of timecode badge
                let tc = format!("{} / {}", format_timecode(self.t as f64), format_timecode(self.preview_dur as f64));
                let tc_galley = ui.painter().layout_no_wrap(tc.clone(), font_mono(), p.text_secondary);
                let tc_w = tc_galley.size().x + 22.0;

                // Scrubber takes remaining space strictly minus timecode badge & spacing
                let scrub_w = (ui.available_width() - tc_w - SPACE_SM).max(48.0);
                ui.allocate_ui(Vec2::new(scrub_w, 26.0), |ui| {
                    if preview_scrubber(ui, theme, &mut self.motion, &mut self.t, self.preview_dur) {
                        self.play = false;
                    }
                });

                mono_badge(ui, theme, &tc, None);
            });

            if self.play {
                ui.ctx().request_repaint();
            }
        });
    }

}
