use super::super::state::*;
use cadence::ai_director::{DirectionPreset, VariationIntensity};
use cadence::components::{
    filter_chip, glass_text_field, icon_button, mono_badge, segmented_control, tactile_button,
    toggle_switch, ButtonTone, Icon,
};
use cadence::glass::glass_card;
use cadence::i18n::{fmt2, tr};
use cadence::theme::{
    font_body, font_body_bold, font_caption, font_section, Theme, RADIUS_CONTAINER, SPACE_LG,
    SPACE_SM, SPACE_XS,
};
use eframe::egui::{self, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};

impl App {
    pub(super) fn render_ai_director_popover(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        screen: Rect,
    ) {
        let lang = self.cfg.language;
        let p = theme.palette;
        let width = 360.0;
        egui::Area::new(egui::Id::unique("popover_ai_director"))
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
                    let has_model = !self.ai_installed.is_empty();
                    let active_tier = if self.ai_installed.contains(&self.cfg.ai_model_tier) {
                        self.cfg.ai_model_tier
                    } else {
                        self.ai_installed
                            .first()
                            .copied()
                            .unwrap_or_else(|| self.ai_hw.recommended_tier())
                    };

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "AI Creative Direction"))
                                .font(font_section())
                                .color(p.text_primary),
                        );
                        if has_model {
                            mono_badge(
                                ui,
                                theme,
                                tr(lang, active_tier.short_label()),
                                Some(p.accent),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "close_ai_pop",
                                Icon::Close,
                                tr(lang, "Close"),
                                false,
                                24.0,
                            )
                            .clicked()
                            {
                                self.popover = OpenPopover::None;
                            }
                            if icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "open_ai_cfg_from_pop",
                                Icon::Sliders,
                                tr(lang, "Configure AI models and acceleration"),
                                false,
                                24.0,
                            )
                            .clicked()
                            {
                                self.prefs_tab = PrefsTab::AiAutomation;
                                self.popover = OpenPopover::Preferences;
                            }
                        });
                    });
                    ui.add_space(SPACE_SM);

                    if let Some((dl_tier, frac, stage)) = self.ai_downloading.clone() {
                        glass_card(ui, theme, 10.0, Some(p.accent), |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    egui::RichText::new(fmt2(
                                        lang,
                                        "Downloading {0} — {1}%",
                                        tr(lang, dl_tier.short_label()),
                                        format!("{:.0}", frac * 100.0),
                                    ))
                                    .font(font_body_bold())
                                    .color(p.text_primary),
                                );
                            });
                            ui.add_space(4.0);
                            ui.add(egui::ProgressBar::new(frac).desired_height(6.0));
                            ui.label(
                                egui::RichText::new(stage)
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            );
                            ui.add_space(4.0);
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "btn_cancel_ai_dl_pop",
                                tr(lang, "Cancel download"),
                                None,
                                ButtonTone::Ghost,
                                true,
                            )
                            .clicked()
                            {
                                self.cancel_ai_download();
                            }
                        });
                        ui.add_space(SPACE_SM);
                    }

                    if !has_model && self.ai_downloading.is_none() {
                        let rec = self.ai_hw.recommended_tier();
                        glass_card(ui, theme, 10.0, Some(p.accent), |ui| {
                            ui.label(
                                egui::RichText::new(tr(lang, "Enable Local AI (100% offline)"))
                                    .font(font_body_bold())
                                    .color(p.text_primary),
                            );
                            ui.label(
                                egui::RichText::new(tr(
                                    lang,
                                    "Download a local model so AI can analyze your script and create global styles, highlighted cues, and impact words.",
                                ))
                                .font(font_caption())
                                .color(p.text_secondary),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(fmt2(
                                    lang,
                                    "Recommended for your machine: {0} ({1})",
                                    tr(lang, rec.display_label()),
                                    rec.approx_size_label(),
                                ))
                                .font(font_caption())
                                .color(p.accent),
                            );
                            ui.add_space(SPACE_SM);
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "btn_ai_dl_rec_pop",
                                &fmt2(
                                    lang,
                                    "Download {0} ({1})",
                                    tr(lang, rec.short_label()),
                                    rec.approx_size_label(),
                                ),
                                Some(Icon::Download),
                                ButtonTone::Primary,
                                true,
                            )
                            .clicked()
                            {
                                self.start_ai_download(rec);
                            }
                        });
                        ui.add_space(SPACE_SM);
                    }

                    // Direction Preset
                    ui.label(
                        egui::RichText::new(tr(lang, "Creative direction"))
                            .font(font_caption())
                            .color(p.text_secondary),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for preset in DirectionPreset::ALL {
                            if filter_chip(
                                ui,
                                theme,
                                self.ai_preset == preset,
                                tr(lang, preset.label()),
                            )
                            .clicked()
                            {
                                self.ai_preset = preset;
                            }
                        }
                    });
                    ui.add_space(SPACE_SM);

                    // Intensity
                    ui.label(
                        egui::RichText::new(tr(lang, "Variation intensity"))
                            .font(font_caption())
                            .color(p.text_secondary),
                    );
                    ui.add_space(4.0);
                    segmented_control(
                        ui,
                        theme,
                        &mut self.motion,
                        "ai_intensity_seg",
                        &mut self.ai_intensity,
                        &[
                            (VariationIntensity::Subtle, tr(lang, "Subtle")),
                            (VariationIntensity::Balanced, tr(lang, "Balanced")),
                            (VariationIntensity::Bold, tr(lang, "Bold")),
                        ],
                        true,
                    );
                    ui.add_space(SPACE_SM);

                    // Optional custom instruction
                    ui.label(
                        egui::RichText::new(tr(lang, "Optional instruction"))
                            .font(font_caption())
                            .color(p.text_secondary),
                    );
                    ui.add_space(4.0);
                    glass_text_field(
                        ui,
                        theme,
                        &mut self.ai_prompt,
                        tr(lang, "e.g., blue and gold tones, highlight numbers and CTA"),
                        ui.available_width(),
                        None,
                        false,
                        false,
                    );
                    ui.add_space(SPACE_SM);

                    // Regroup toggle
                    let has_timings = self.project.cues.iter().any(|c| !c.words.is_empty());
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "Regroup cues by rhythm"))
                                .font(font_body())
                                .color(if has_timings {
                                    p.text_primary
                                } else {
                                    p.text_tertiary
                                }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled_ui(has_timings, |ui| {
                                toggle_switch(
                                    ui,
                                    theme,
                                    &mut self.motion,
                                    "sw_ai_regroup",
                                    &mut self.ai_regroup,
                                );
                            });
                        });
                    });
                    ui.add_space(SPACE_SM);

                    if self.ai_running {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                egui::RichText::new(&self.ai_status)
                                    .font(font_caption())
                                    .color(p.text_primary),
                            );
                        });
                        ui.add_space(SPACE_XS);
                        if tactile_button(
                            ui,
                            theme,
                            &mut self.motion,
                            "btn_ai_cancel_run",
                            tr(lang, "Cancel generation"),
                            None,
                            ButtonTone::Ghost,
                            true,
                        )
                        .clicked()
                        {
                            self.cancel_ai_direction();
                        }
                    } else {
                        let has_cues = !self.project.cues.is_empty();
                        if has_model {
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "btn_ai_run_llm",
                                tr(lang, "Generate AI direction"),
                                Some(Icon::Sparkles),
                                ButtonTone::Primary,
                                has_cues && !self.busy,
                            )
                            .clicked()
                            {
                                self.start_ai_direction(false);
                            }
                            ui.add_space(4.0);
                        }
                        if tactile_button(
                            ui,
                            theme,
                            &mut self.motion,
                            "btn_ai_run_fast",
                            if has_model {
                                tr(lang, "Instant fast mode (no LLM)")
                            } else {
                                tr(lang, "Apply fast mode (no download)")
                            },
                            Some(Icon::Sparkles),
                            if has_model {
                                ButtonTone::Ghost
                            } else {
                                ButtonTone::Secondary
                            },
                            has_cues && !self.busy,
                        )
                        .clicked()
                        {
                            self.start_ai_direction(true);
                        }
                        if !has_cues {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(tr(
                                    lang,
                                    "Transcribe audio or add captions first.",
                                ))
                                .font(font_caption())
                                .color(p.text_tertiary),
                            );
                        }
                    }

                    if let Some(ref summary) = self.ai_last_summary {
                        ui.add_space(SPACE_SM);
                        ui.separator();
                        ui.add_space(SPACE_XS);
                        ui.label(
                            egui::RichText::new(summary)
                                .font(font_caption())
                                .color(p.text_secondary),
                        );
                        ui.label(
                            egui::RichText::new(tr(
                                lang,
                                "Tip: press Ctrl+Z to undo the entire direction at once.",
                            ))
                            .font(font_caption())
                            .color(p.text_tertiary),
                        );
                    }
                });
            });
    }
}
