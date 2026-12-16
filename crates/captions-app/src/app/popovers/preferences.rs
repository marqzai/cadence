use super::super::state::*;
use cadence::ai_director::{delete_model, format_bytes, model_disk_bytes};
use cadence::components::{
    filter_chip, icon_button, mono_badge, scrub_label_int, segmented_control, tactile_button,
    toggle_switch, ButtonTone, Icon, ToastKind,
};
use cadence::glass::glass_card;
use cadence::i18n::{fmt1, tr};
use cadence::theme::{
    font_body, font_body_bold, font_caption, font_mono, font_section, Theme, RADIUS_CONTAINER,
    SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS,
};
use captions_core::project::{self, AiAccelMode, AiModelTier, Language};
use eframe::egui::{self, CornerRadius, Margin, Pos2, Rect, Stroke};

impl App {
    pub(super) fn render_preferences_popover(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        screen: Rect,
    ) {
        let lang = self.cfg.language;
        let p = theme.palette;
        let width = 370.0;
        egui::Area::new(egui::Id::unique("popover_prefs"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new((screen.max.x - width - 16.0).max(16.0), 58.0))
            .show(ctx, |ui| {
                let frame = egui::Frame::NONE
                    .inner_margin(Margin::same(SPACE_LG as i8))
                    .corner_radius(CornerRadius::same(RADIUS_CONTAINER as u8))
                    .fill(if theme.reduce_transparency {
                        p.bg_elevated
                    } else {
                        p.bg_glass_strong
                    })
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .shadow(egui::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: p.shadow_color,
                    });
                frame.show(ui, |ui| {
                    ui.set_width(width - SPACE_LG * 2.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "Preferences"))
                                .font(font_section())
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "close_pref",
                                Icon::Close,
                                tr(lang, "Close"),
                                false,
                                24.0,
                            )
                            .clicked()
                            {
                                self.popover = OpenPopover::None;
                            }
                        });
                    });
                    ui.add_space(SPACE_SM);

                    segmented_control(
                        ui,
                        theme,
                        &mut self.motion,
                        "prefs_tabs",
                        &mut self.prefs_tab,
                        &[
                            (PrefsTab::General, tr(lang, "General")),
                            (PrefsTab::AiAutomation, tr(lang, "AI & Automation")),
                        ],
                        true,
                    );
                    ui.add_space(SPACE_MD);

                    let mut changed = false;
                    match self.prefs_tab {
                        PrefsTab::General => {
                            ui.label(
                                egui::RichText::new(tr(lang, "Language"))
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            );
                            ui.add_space(SPACE_XS);
                            if segmented_control(
                                ui,
                                theme,
                                &mut self.motion,
                                "prefs_lang_seg",
                                &mut self.cfg.language,
                                &[
                                    (Language::En, Language::En.native_label()),
                                    (Language::Pt, Language::Pt.native_label()),
                                ],
                                true,
                            ) {
                                changed = true;
                            }
                            let lang = self.cfg.language;

                            ui.add_space(SPACE_SM);
                            ui.separator();
                            ui.add_space(SPACE_SM);

                            ui.label(
                                egui::RichText::new(tr(lang, "Appearance & Accessibility"))
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            );
                            ui.add_space(SPACE_XS);

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Light Mode"))
                                        .font(font_body())
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            theme,
                                            &mut self.motion,
                                            "sw_light",
                                            &mut self.cfg.light_mode,
                                        );
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Reduce Motion"))
                                        .font(font_body())
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            theme,
                                            &mut self.motion,
                                            "sw_red_motion",
                                            &mut self.cfg.reduce_motion,
                                        );
                                    },
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Reduce Transparency"))
                                        .font(font_body())
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            theme,
                                            &mut self.motion,
                                            "sw_red_trans",
                                            &mut self.cfg.reduce_transparency,
                                        );
                                    },
                                );
                            });

                            ui.add_space(SPACE_SM);
                            ui.separator();
                            ui.add_space(SPACE_SM);

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Undo History"))
                                        .font(font_caption())
                                        .color(p.text_secondary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} / {}",
                                                self.history.undo_len(),
                                                self.history.max_entries()
                                            ))
                                            .font(font_mono())
                                            .color(p.text_secondary),
                                        );
                                    },
                                );
                            });
                            ui.add_space(SPACE_XS);

                            let mut limit = self.cfg.undo_limit as i32;
                            let min_l = project::MIN_UNDO_LIMIT as i32;
                            let max_l = project::MAX_UNDO_LIMIT as i32;
                            let def_l = project::DEFAULT_UNDO_LIMIT as i32;
                            let mut undo_changed = false;
                            ui.horizontal(|ui| {
                                undo_changed |= scrub_label_int(
                                    ui,
                                    theme,
                                    "pref_undo_limit",
                                    tr(lang, "Undo steps"),
                                    &mut limit,
                                    min_l..=max_l,
                                    0.5,
                                    Some(def_l),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut limit)
                                                    .range(min_l..=max_l)
                                                    .speed(1.0)
                                                    .suffix(tr(lang, " steps")),
                                            )
                                            .changed()
                                        {
                                            undo_changed = true;
                                        }
                                    },
                                );
                            });
                            ui.add_space(SPACE_XS);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for preset in [50usize, 120, 300, 500] {
                                    let active = self.cfg.undo_limit == preset;
                                    if filter_chip(ui, theme, active, &preset.to_string()).clicked()
                                    {
                                        limit = preset as i32;
                                        undo_changed = true;
                                    }
                                }
                            });

                            if undo_changed {
                                let clamped = (limit as usize)
                                    .clamp(project::MIN_UNDO_LIMIT, project::MAX_UNDO_LIMIT);
                                self.cfg.undo_limit = clamped;
                                self.history.set_max_entries(clamped);
                                changed = true;
                            }
                        }
                        PrefsTab::AiAutomation => {
                            // Hardware summary + disk usage
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Detected hardware"))
                                        .font(font_caption())
                                        .color(p.text_secondary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(fmt1(
                                                lang,
                                                "On disk: {0}",
                                                format_bytes(self.ai_disk_bytes),
                                            ))
                                            .font(font_mono())
                                            .color(p.text_tertiary),
                                        );
                                    },
                                );
                            });
                            ui.label(
                                egui::RichText::new(self.ai_hw.summary_line())
                                    .font(font_caption())
                                    .color(p.text_primary),
                            );
                            ui.add_space(SPACE_SM);

                            // Acceleration mode
                            ui.label(
                                egui::RichText::new(tr(lang, "Acceleration"))
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            );
                            ui.add_space(SPACE_XS);
                            if segmented_control(
                                ui,
                                theme,
                                &mut self.motion,
                                "ai_accel_seg",
                                &mut self.cfg.ai_accel,
                                &[
                                    (AiAccelMode::Auto, tr(lang, "Auto")),
                                    (AiAccelMode::CpuOnly, "CPU"),
                                    (AiAccelMode::VulkanGpu, tr(lang, "Vulkan GPU")),
                                ],
                                true,
                            ) {
                                changed = true;
                            }
                            ui.add_space(SPACE_SM);

                            // Allow system fonts toggle
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Allow system fonts in AI"))
                                        .font(font_body())
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        changed |= toggle_switch(
                                            ui,
                                            theme,
                                            &mut self.motion,
                                            "sw_ai_sysfonts",
                                            &mut self.cfg.ai_allow_system_fonts,
                                        );
                                    },
                                );
                            });
                            ui.add_space(SPACE_SM);
                            ui.separator();
                            ui.add_space(SPACE_SM);

                            // Models list
                            ui.label(
                                egui::RichText::new(tr(lang, "Local Models (GGUF)"))
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            );
                            ui.add_space(SPACE_XS);

                            let rec_tier = self.ai_hw.recommended_tier();
                            let is_downloading = self.ai_downloading.is_some();

                            if let Some((dl_tier, frac, stage)) = self.ai_downloading.clone() {
                                glass_card(ui, theme, 10.0, Some(p.accent), |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} — {:.0}%",
                                                tr(lang, dl_tier.short_label()),
                                                frac * 100.0
                                            ))
                                            .font(font_body_bold())
                                            .color(p.text_primary),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if tactile_button(
                                                    ui,
                                                    theme,
                                                    &mut self.motion,
                                                    "btn_cancel_ai_dl_pref",
                                                    tr(lang, "Cancel"),
                                                    None,
                                                    ButtonTone::Ghost,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    self.cancel_ai_download();
                                                }
                                            },
                                        );
                                    });
                                    ui.add(egui::ProgressBar::new(frac).desired_height(6.0));
                                    ui.label(
                                        egui::RichText::new(stage)
                                            .font(font_caption())
                                            .color(p.text_secondary),
                                    );
                                });
                                ui.add_space(SPACE_XS);
                            }

                            for tier in AiModelTier::ALL {
                                let installed = self.ai_installed.contains(&tier);
                                let active = installed && self.cfg.ai_model_tier == tier;
                                let is_rec = tier == rec_tier;
                                glass_card(
                                    ui,
                                    theme,
                                    10.0,
                                    if active { Some(p.accent) } else { None },
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(tr(lang, tier.short_label()))
                                                    .font(font_body_bold())
                                                    .color(p.text_primary),
                                            );
                                            if is_rec {
                                                mono_badge(
                                                    ui,
                                                    theme,
                                                    tr(lang, "Recommended"),
                                                    Some(p.accent),
                                                );
                                            }
                                            if active {
                                                mono_badge(
                                                    ui,
                                                    theme,
                                                    tr(lang, "Active"),
                                                    Some(p.success),
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let size_lbl = if installed {
                                                        format_bytes(model_disk_bytes(tier))
                                                    } else {
                                                        tier.approx_size_label().to_string()
                                                    };
                                                    ui.label(
                                                        egui::RichText::new(size_lbl)
                                                            .font(font_mono())
                                                            .color(p.text_tertiary),
                                                    );
                                                },
                                            );
                                        });
                                        ui.label(
                                            egui::RichText::new(tr(lang, tier.description()))
                                                .font(font_caption())
                                                .color(p.text_secondary),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            if installed {
                                                if !active
                                                    && tactile_button(
                                                        ui,
                                                        theme,
                                                        &mut self.motion,
                                                        &format!("ai_use_{:?}", tier),
                                                        tr(lang, "Use this model"),
                                                        Some(Icon::Check),
                                                        ButtonTone::Secondary,
                                                        true,
                                                    )
                                                    .clicked()
                                                {
                                                    self.cfg.ai_model_tier = tier;
                                                    changed = true;
                                                }
                                                if tactile_button(
                                                    ui,
                                                    theme,
                                                    &mut self.motion,
                                                    &format!("ai_del_{:?}", tier),
                                                    tr(lang, "Delete"),
                                                    Some(Icon::Trash),
                                                    ButtonTone::Ghost,
                                                    !self.ai_running,
                                                )
                                                .clicked()
                                                {
                                                    match delete_model(tier) {
                                                        Ok(()) => {
                                                            self.refresh_ai_cache();
                                                            if let Some(&other) =
                                                                self.ai_installed.first()
                                                            {
                                                                self.cfg.ai_model_tier = other;
                                                                changed = true;
                                                            }
                                                            self.notify(
                                                                ToastKind::Info,
                                                                fmt1(
                                                                    lang,
                                                                    "Model {0} removed from disk.",
                                                                    tr(lang, tier.short_label()),
                                                                ),
                                                            );
                                                        }
                                                        Err(e) => self.notify(ToastKind::Error, e),
                                                    }
                                                }
                                            } else if tactile_button(
                                                ui,
                                                theme,
                                                &mut self.motion,
                                                &format!("ai_dl_{:?}", tier),
                                                tr(lang, "Download model"),
                                                Some(Icon::Download),
                                                if is_rec {
                                                    ButtonTone::Primary
                                                } else {
                                                    ButtonTone::Secondary
                                                },
                                                !is_downloading,
                                            )
                                            .clicked()
                                            {
                                                self.start_ai_download(tier);
                                            }
                                        });
                                    },
                                );
                                ui.add_space(SPACE_XS);
                            }

                            ui.add_space(SPACE_XS);
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "btn_reopen_ai_guide",
                                tr(lang, "Reopen AI setup guide"),
                                Some(Icon::Sparkles),
                                ButtonTone::Ghost,
                                true,
                            )
                            .clicked()
                            {
                                self.ai_onboarding_open = true;
                                self.popover = OpenPopover::None;
                            }
                        }
                    }

                    if changed {
                        self.save_cfg();
                    }
                });
            });
    }
}
