use super::state::*;
use cadence::components::{
    icon_button, mono_badge, paint_icon, segmented_control, tactile_button, ButtonTone, Icon,
    ToastKind,
};
use cadence::glass::glass_card;
use cadence::i18n::{fmt1, fmt2, tr};
use cadence::theme::{
    font_body, font_body_bold, font_caption, font_mono, font_title, Theme, RADIUS_CONTAINER,
    SPACE_MD, SPACE_SM, SPACE_XS,
};
use captions_core::project::AiModelTier;
use captions_core::templates::{self};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2,
};

impl App {
    pub(super) fn render_ai_onboarding_modal(&mut self, ctx: &egui::Context, theme: &Theme) {
        if !self.ai_onboarding_open {
            return;
        }
        let lang = self.cfg.language;
        let p = theme.palette;
        let screen = ctx.content_rect();

        // Translucent backdrop
        egui::Area::new(egui::Id::unique("ai_onboarding_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if p.is_dark { 155 } else { 95 }),
                );
                if resp.clicked() {
                    // Keep modal open until explicit action to avoid accidental dismissal
                }
            });

        let modal_w = 460.0f32.min(screen.width() - 32.0);
        egui::Area::new(egui::Id::unique("ai_onboarding_modal"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let frame = egui::Frame::NONE
                    .inner_margin(Margin::same(20))
                    .corner_radius(CornerRadius::same(RADIUS_CONTAINER as u8))
                    .fill(if theme.reduce_transparency {
                        p.bg_elevated
                    } else {
                        p.bg_glass_strong
                    })
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .shadow(egui::Shadow {
                        offset: [0, 18],
                        blur: 36,
                        spread: 0,
                        color: p.shadow_color,
                    });
                frame.show(ui, |ui| {
                    ui.set_width(modal_w - 40.0);

                    ui.horizontal(|ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                        paint_icon(
                            ui.painter(),
                            icon_rect.center(),
                            18.0,
                            Icon::Sparkles,
                            p.accent,
                        );
                        ui.label(
                            egui::RichText::new(tr(lang, "Local AI Creative Direction"))
                                .font(font_title())
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "close_ai_modal",
                                Icon::Close,
                                tr(lang, "Not now"),
                                false,
                                24.0,
                            )
                            .clicked()
                            {
                                self.ai_onboarding_open = false;
                                self.cfg.ai_onboarding_dismissed = true;
                                self.save_cfg();
                            }
                        });
                    });
                    ui.add_space(SPACE_SM);

                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            "Cadence can analyze your transcript 100% locally (no cloud) and automatically create global styling, key-cue highlights, and word emphasis.",
                        ))
                        .font(font_body())
                        .color(p.text_secondary),
                    );
                    ui.add_space(SPACE_SM);

                    // Hardware summary banner
                    glass_card(ui, theme, 10.0, None, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr(lang, "Your computer:"))
                                    .font(font_caption())
                                    .color(p.text_secondary),
                            );
                            ui.label(
                                egui::RichText::new(self.ai_hw.summary_line())
                                    .font(font_caption())
                                    .color(p.text_primary),
                            );
                        });
                    });
                    ui.add_space(SPACE_SM);

                    let rec = self.ai_hw.recommended_tier();
                    ui.label(
                        egui::RichText::new(tr(
                            lang,
                            "Choose a model to download (you can switch or remove it later in Preferences → AI & Automation):",
                        ))
                        .font(font_caption())
                        .color(p.text_secondary),
                    );
                    ui.add_space(SPACE_XS);

                    for tier in AiModelTier::ALL {
                        let selected = self.ai_onboarding_tier == tier;
                        let is_rec = tier == rec;
                        let resp = ui.scope(|ui| {
                            glass_card(
                                ui,
                                theme,
                                10.0,
                                if selected { Some(p.accent) } else { None },
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.radio_value(&mut self.ai_onboarding_tier, tier, "");
                                        ui.label(
                                            egui::RichText::new(tr(lang, tier.display_label()))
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
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    egui::RichText::new(tier.approx_size_label())
                                                        .font(font_mono())
                                                        .color(p.text_secondary),
                                                );
                                            },
                                        );
                                    });
                                    ui.label(
                                        egui::RichText::new(tr(lang, tier.description()))
                                            .font(font_caption())
                                            .color(p.text_secondary),
                                    );
                                },
                            );
                        });
                        if resp.response.interact(Sense::click()).clicked() {
                            self.ai_onboarding_tier = tier;
                        }
                        ui.add_space(6.0);
                    }

                    ui.add_space(SPACE_SM);
                    ui.horizontal(|ui| {
                        if tactile_button(
                            ui,
                            theme,
                            &mut self.motion,
                            "btn_ai_modal_skip",
                            tr(lang, "Not now"),
                            None,
                            ButtonTone::Ghost,
                            true,
                        )
                        .clicked()
                        {
                            self.ai_onboarding_open = false;
                            self.cfg.ai_onboarding_dismissed = true;
                            self.save_cfg();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let tier = self.ai_onboarding_tier;
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "btn_ai_modal_download",
                                &fmt2(
                                    lang,
                                    "Download {0} ({1})",
                                    tr(lang, tier.short_label()),
                                    tier.approx_size_label(),
                                ),
                                Some(Icon::Download),
                                ButtonTone::Primary,
                                self.ai_downloading.is_none(),
                            )
                            .clicked()
                            {
                                self.ai_onboarding_open = false;
                                self.cfg.ai_onboarding_dismissed = true;
                                self.cfg.ai_model_tier = tier;
                                self.save_cfg();
                                self.start_ai_download(tier);
                                self.notify(
                                    ToastKind::Info,
                                    fmt1(
                                        lang,
                                        "Downloading {0} model in the background — you can keep using the app normally.",
                                        tr(lang, tier.short_label()),
                                    ),
                                );
                            }
                        });
                    });
                });
            });
    }

    pub(super) fn render_about_help_modal(&mut self, ctx: &egui::Context, theme: &Theme) {
        if !self.about_help_open {
            return;
        }
        let lang = self.cfg.language;
        let p = theme.palette;
        let screen = ctx.content_rect();

        // Translucent backdrop (click outside to close)
        egui::Area::new(egui::Id::unique("about_help_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(if p.is_dark { 155 } else { 95 }),
                );
                if resp.clicked() {
                    self.about_help_open = false;
                }
            });

        let modal_w = 560.0f32.min(screen.width() - 32.0);
        let max_body_h = (screen.height() - 230.0).clamp(220.0, 440.0);

        egui::Area::new(egui::Id::unique("about_help_modal"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let frame = egui::Frame::NONE
                    .inner_margin(Margin::same(20))
                    .corner_radius(CornerRadius::same(RADIUS_CONTAINER as u8))
                    .fill(if theme.reduce_transparency {
                        p.bg_elevated
                    } else {
                        p.bg_glass_strong
                    })
                    .stroke(Stroke::new(1.0, p.border_subtle))
                    .shadow(egui::Shadow {
                        offset: [0, 18],
                        blur: 36,
                        spread: 0,
                        color: p.shadow_color,
                    });
                frame.show(ui, |ui| {
                    ui.set_width(modal_w - 40.0);

                    // Header: brand icon + Cadence + version badge + Close button
                    ui.horizontal(|ui| {
                        let (badge_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                        if let Some(tex) = &self.brand_icon_tex {
                            ui.painter().image(
                                tex.id(),
                                badge_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().rect_filled(
                                badge_rect,
                                CornerRadius::same(8),
                                p.accent,
                            );
                            paint_icon(
                                ui.painter(),
                                badge_rect.center(),
                                15.0,
                                Icon::Sparkles,
                                Color32::WHITE,
                            );
                        }
                        ui.label(
                            egui::RichText::new("Cadence")
                                .font(font_title())
                                .color(p.text_primary),
                        );
                        mono_badge(
                            ui,
                            theme,
                            &format!("v{}", env!("CARGO_PKG_VERSION")),
                            Some(p.accent),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "close_about_help_modal",
                                Icon::Close,
                                tr(lang, "Close (Esc)"),
                                false,
                                24.0,
                            )
                            .clicked()
                            {
                                self.about_help_open = false;
                            }
                        });
                    });

                    ui.add_space(SPACE_SM);

                    segmented_control(
                        ui,
                        theme,
                        &mut self.motion,
                        "about_help_tabs",
                        &mut self.about_help_tab,
                        &[
                            (AboutHelpTab::About, tr(lang, "About Cadence")),
                            (AboutHelpTab::Help, tr(lang, "Help")),
                        ],
                        true,
                    );

                    ui.add_space(SPACE_MD);

                    egui::ScrollArea::vertical()
                        .id_salt("about_help_scroll")
                        .max_height(max_body_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| match self.about_help_tab {
                            AboutHelpTab::About => {
                                ui.label(
                                    egui::RichText::new(tr(
                                        lang,
                                        "Local studio for kinetic captions and animated titles, 100% offline, with word-level transcription, 3-level customization (Global, Cue, and Word), local AI Creative Direction, and direct integration with video editors.",
                                    ))
                                    .font(font_body())
                                    .color(p.text_secondary),
                                );
                                ui.add_space(SPACE_MD);

                                glass_card(ui, theme, 12.0, None, |ui| {
                                    let rows: [(&str, String); 6] = [
                                        (
                                            tr(lang, "Version"),
                                            format!("v{}", env!("CARGO_PKG_VERSION")),
                                        ),
                                        (
                                            tr(lang, "Templates"),
                                            fmt1(
                                                lang,
                                                "{0} animated templates",
                                                templates::all().len(),
                                            ),
                                        ),
                                        (
                                            tr(lang, "Editors"),
                                            "FilmCraft (9886), EffectCraft (9877), DaVinci Resolve Studio + FCPXML 1.10"
                                                .into(),
                                        ),
                                        (
                                            tr(lang, "Export"),
                                            tr(
                                                lang,
                                                "ProRes 4444 (.mov alpha), PNG RGBA, FCPXML 1.10, and overlay video",
                                            )
                                            .into(),
                                        ),
                                        (
                                            tr(lang, "Automation"),
                                            tr(lang, "CLI (cadence-cli) and MCP Server (cadence-mcp)")
                                                .into(),
                                        ),
                                        (
                                            tr(lang, "License"),
                                            fmt1(
                                                lang,
                                                "GNU AGPLv3+ ({0}) · Bundled OFL fonts",
                                                env!("CARGO_PKG_LICENSE"),
                                            ),
                                        ),
                                    ];
                                    egui::Grid::new("about_specs_grid")
                                        .num_columns(2)
                                        .spacing(Vec2::new(14.0, 6.0))
                                        .show(ui, |ui| {
                                            for (k, v) in rows {
                                                ui.label(
                                                    egui::RichText::new(k)
                                                        .font(font_caption())
                                                        .color(p.text_tertiary),
                                                );
                                                ui.label(
                                                    egui::RichText::new(v)
                                                        .font(font_caption())
                                                        .color(p.text_primary),
                                                );
                                                ui.end_row();
                                            }
                                        });
                                });

                                ui.add_space(SPACE_SM);

                                glass_card(ui, theme, 12.0, None, |ui| {
                                    ui.label(
                                        egui::RichText::new(tr(lang, "Environment diagnostics"))
                                            .font(font_body_bold())
                                            .color(p.text_primary),
                                    );
                                    ui.add_space(SPACE_XS);

                                    let ffmpeg_ok = self.ffmpeg_ok.unwrap_or(false);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("FFmpeg:")
                                                .font(font_caption())
                                                .color(p.text_secondary),
                                        );
                                        mono_badge(
                                            ui,
                                            theme,
                                            if ffmpeg_ok {
                                                tr(lang, "Available")
                                            } else {
                                                tr(lang, "Unavailable (use PNG)")
                                            },
                                            Some(if ffmpeg_ok { p.success } else { p.warning }),
                                        );
                                    });

                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Hardware:")
                                                .font(font_caption())
                                                .color(p.text_secondary),
                                        );
                                        ui.label(
                                            egui::RichText::new(self.ai_hw.summary_line())
                                                .font(font_caption())
                                                .color(p.text_primary),
                                        );
                                    });

                                    let cfg_path = self.cfg_dir.display().to_string();
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(tr(lang, "Config:"))
                                                .font(font_caption())
                                                .color(p.text_secondary),
                                        );
                                        ui.label(
                                            egui::RichText::new(&cfg_path)
                                                .font(font_mono())
                                                .color(p.text_primary),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if icon_button(
                                                    ui,
                                                    theme,
                                                    &mut self.motion,
                                                    "btn_copy_cfg_dir",
                                                    Icon::Copy,
                                                    tr(lang, "Copy config folder path"),
                                                    false,
                                                    24.0,
                                                )
                                                .clicked()
                                                {
                                                    ui.ctx().copy_text(cfg_path.clone());
                                                    self.notify(
                                                        ToastKind::Info,
                                                        tr(lang, "Path copied to clipboard."),
                                                    );
                                                }
                                            },
                                        );
                                    });
                                });
                            }
                            AboutHelpTab::Help => {
                                let steps = [
                                    (
                                        tr(lang, "1. Connect to your editor"),
                                        tr(lang, "Select FilmCraft, EffectCraft, or Resolve in the top bar and click the status pill to launch the editor with the control protocol, connect, and choose track, resolution, and FPS."),
                                    ),
                                    (
                                        tr(lang, "2. Add captions or transcribe"),
                                        tr(lang, "Import an .srt file, edit cues manually, or use local transcription (faster-whisper) from an audio file or directly from a timeline audio track."),
                                    ),
                                    (
                                        tr(lang, "3. Customize at 3 levels"),
                                        tr(lang, "Pick a template in the left gallery and refine style at Global, Cue, or Word scope: font, solid/gradient color, stroke, shadow, position, Bezier curves, and granularity (By cue / By word). Drag numeric labels (scrub) for fine adjustments."),
                                    ),
                                    (
                                        tr(lang, "4. Local AI Creative Direction"),
                                        tr(lang, "Click the sparkles button in the top bar to automatically style your project 100% offline, using fast heuristic mode or local GGUF models (managed in Preferences → AI & Automation)."),
                                    ),
                                    (
                                        tr(lang, "5. Render and push to timeline"),
                                        tr(lang, "Use Push to Editor (Ctrl+Enter) to render ProRes 4444 alpha clips at the exact timecode, or open the export menu (↑) for a single cue, PNG sequences, FCPXML 1.10, or overlay video."),
                                    ),
                                ];
                                for (title, body) in steps {
                                    glass_card(ui, theme, 10.0, None, |ui| {
                                        ui.label(
                                            egui::RichText::new(title)
                                                .font(font_body_bold())
                                                .color(p.text_primary),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(
                                            egui::RichText::new(body)
                                                .font(font_caption())
                                                .color(p.text_secondary),
                                        );
                                    });
                                    ui.add_space(SPACE_XS);
                                }
                            }
                        });

                    ui.add_space(SPACE_MD);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(
                                lang,
                                "Tip: press F1 at any time to open this window.",
                            ))
                            .font(font_caption())
                            .color(p.text_tertiary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "btn_about_help_close",
                                tr(lang, "Close"),
                                None,
                                ButtonTone::Primary,
                                true,
                            )
                            .clicked()
                            {
                                self.about_help_open = false;
                            }
                        });
                    });
                });
            });
    }
}
