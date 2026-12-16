mod ai_director;
mod preferences;

use super::state::*;
use cadence::components::{
    glass_dropdown, glass_text_field, icon_button, mono_badge, scrub_label_f32, scrub_label_int,
    segmented_control, tactile_button, toggle_switch, ButtonTone, Icon, ToastKind,
};
use cadence::i18n::{fmt1, tr};
use cadence::theme::{
    font_caption, font_section, Theme, RADIUS_CONTAINER, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS,
};
use cadence::ui_state::srt_draft_dirty;
use captions_client::{
    ensure_resolve_bridge_installed, is_resolve_bridge_installed, resolve_bridge_alive,
    resolve_bridge_dir,
};
use eframe::egui::{self, CornerRadius, Margin, Pos2, Rect, Stroke};

impl App {
    pub(super) fn render_popovers(&mut self, ctx: &egui::Context, theme: &Theme) {
        if self.popover == OpenPopover::None {
            return;
        }
        let screen = ctx.content_rect();

        match self.popover {
            OpenPopover::Connection => self.render_connection_popover(ctx, theme, screen),
            OpenPopover::Preferences => self.render_preferences_popover(ctx, theme, screen),
            OpenPopover::AiDirector => self.render_ai_director_popover(ctx, theme, screen),
            OpenPopover::ExportMenu => self.render_export_menu_popover(ctx, theme, screen),
            OpenPopover::None => {}
        }
    }

    fn render_connection_popover(&mut self, ctx: &egui::Context, theme: &Theme, screen: Rect) {
        let lang = self.cfg.language;
        let p = theme.palette;
        let width = 360.0;
        let x =
            (screen.center().x - width * 0.5).clamp(16.0, (screen.max.x - width - 16.0).max(16.0));
        egui::Area::new(egui::Id::unique("popover_connection"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(x, 58.0))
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
                            egui::RichText::new(fmt1(lang, "Connection — {0}", self.editor.name()))
                                .font(font_section())
                                .color(p.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "close_conn",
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

                    if self.editor.is_resolve() {
                        let bridge_active = resolve_bridge_alive(&resolve_bridge_dir());
                        let bridge_installed = is_resolve_bridge_installed();
                        let hint = if bridge_active {
                            tr(lang, "Bridge active in DaVinci Resolve. Click Connect to sync the timeline automatically.")
                        } else {
                            tr(lang, "Automatic connection for DaVinci Resolve (Free and Studio). In Resolve Free, open Workspace → Scripts → Cadence Bridge inside Resolve.")
                        };
                        ui.label(
                            egui::RichText::new(hint)
                                .font(font_caption())
                                .color(p.text_secondary),
                        );
                        ui.add_space(SPACE_SM);
                        ui.horizontal(|ui| {
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "pop_connect_resolve",
                                tr(lang, "Connect"),
                                Some(Icon::Link),
                                ButtonTone::Primary,
                                !self.busy,
                            )
                            .clicked()
                            {
                                self.connect();
                            }
                            if !bridge_installed {
                                if tactile_button(
                                    ui,
                                    theme,
                                    &mut self.motion,
                                    "pop_install_resolve_bridge",
                                    tr(lang, "Install Bridge"),
                                    Some(Icon::Download),
                                    ButtonTone::Secondary,
                                    !self.busy,
                                )
                                .clicked()
                                {
                                    match ensure_resolve_bridge_installed() {
                                        Ok(path) => self.notify(
                                            ToastKind::Success,
                                            fmt1(
                                                lang,
                                                "Bridge installed at {0}. In Resolve, open Workspace → Scripts → Cadence Bridge.",
                                                path.display(),
                                            ),
                                        ),
                                        Err(e) => self.notify(
                                            ToastKind::Error,
                                            fmt1(lang, "Failed to install bridge: {0}", e),
                                        ),
                                    }
                                }
                            } else {
                                let badge = if bridge_active {
                                    tr(lang, "Bridge active")
                                } else {
                                    tr(lang, "Bridge installed")
                                };
                                let color = if bridge_active {
                                    p.success
                                } else {
                                    p.text_tertiary
                                };
                                ui.add_space(SPACE_XS);
                                ui.label(egui::RichText::new(badge).font(font_caption()).color(color));
                            }
                        });
                    } else {
                        egui::Grid::new("conn_grid")
                            .num_columns(2)
                            .spacing([SPACE_SM, SPACE_SM])
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(tr(lang, "Port"))
                                        .font(font_caption())
                                        .color(p.text_secondary),
                                );
                                if glass_text_field(
                                    ui,
                                    theme,
                                    &mut self.port_text,
                                    "9886",
                                    120.0,
                                    None,
                                    false,
                                    true,
                                )
                                .changed()
                                {
                                    self.disconnect();
                                }
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new("Token")
                                        .font(font_caption())
                                        .color(p.text_secondary),
                                );
                                if glass_text_field(
                                    ui,
                                    theme,
                                    &mut self.token_text,
                                    tr(lang, "64 hex (optional when launching)"),
                                    230.0,
                                    None,
                                    true,
                                    true,
                                )
                                .changed()
                                {
                                    self.disconnect();
                                }
                                ui.end_row();
                            });

                        ui.add_space(SPACE_SM);
                        ui.horizontal(|ui| {
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "pop_connect",
                                tr(lang, "Connect"),
                                Some(Icon::Link),
                                ButtonTone::Primary,
                                !self.busy,
                            )
                            .clicked()
                            {
                                self.connect();
                            }
                            if tactile_button(
                                ui,
                                theme,
                                &mut self.motion,
                                "pop_launch",
                                tr(lang, "Launch editor"),
                                Some(Icon::External),
                                ButtonTone::Secondary,
                                !self.busy,
                            )
                            .clicked()
                            {
                                self.launch();
                            }
                        });
                    }

                    ui.add_space(SPACE_MD);
                    ui.separator();
                    ui.add_space(SPACE_SM);
                    ui.label(
                        egui::RichText::new(tr(lang, "Target & Output"))
                            .font(font_section())
                            .color(p.text_primary),
                    );
                    ui.add_space(SPACE_XS);

                    // Track selector
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "Track:"))
                                .font(font_caption())
                                .color(p.text_secondary),
                        );
                        let tracks: Vec<String> = self
                            .info
                            .as_ref()
                            .map(|i| i.tracks.iter().map(|t| t.name.clone()).collect())
                            .unwrap_or_default();
                        let label = match self.track_idx {
                            0 => tr(lang, "Automatic").to_string(),
                            1 => tr(lang, "New video track").to_string(),
                            n => tracks.get(n - 2).cloned().unwrap_or_else(|| "?".into()),
                        };
                        let mut track_opts = vec![
                            (0usize, tr(lang, "Automatic").to_string()),
                            (1usize, tr(lang, "New video track").to_string()),
                        ];
                        for (i, t) in tracks.iter().enumerate() {
                            track_opts.push((i + 2, t.clone()));
                        }
                        let old_track = self.track_idx;
                        glass_dropdown(
                            ui,
                            theme,
                            &mut self.motion,
                            "track_pop",
                            &mut self.track_idx,
                            &label,
                            &track_opts,
                            220.0,
                        );
                        if self.track_idx != old_track {
                            self.cfg.track = match self.track_idx {
                                0 => None,
                                1 => Some("new".into()),
                                n => self
                                    .info
                                    .as_ref()
                                    .and_then(|i| i.tracks.get(n - 2))
                                    .and_then(|t| serde_json::to_string(&t.id).ok()),
                            };
                            self.save_cfg();
                        }
                    });

                    ui.add_space(SPACE_XS);
                    ui.label(
                        egui::RichText::new(tr(lang, "Timeline placement"))
                            .font(font_caption())
                            .color(p.text_secondary),
                    );
                    segmented_control(
                        ui,
                        theme,
                        &mut self.motion,
                        "place_seg",
                        &mut self.place,
                        &[
                            (PlaceMode::Srt, "SRT"),
                            (PlaceMode::Playhead, "Playhead"),
                            (PlaceMode::Start, tr(lang, "Start")),
                        ],
                        true,
                    );

                    ui.add_space(SPACE_SM);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(lang, "Manual resolution"))
                                .font(font_caption())
                                .color(p.text_secondary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            toggle_switch(
                                ui,
                                theme,
                                &mut self.motion,
                                "override_res_sw",
                                &mut self.override_res,
                            );
                        });
                    });
                    if self.connected {
                        ui.add_space(SPACE_XS);
                        ui.horizontal(|ui| {
                            if let Some(info) = &self.info {
                                mono_badge(
                                    ui,
                                    theme,
                                    &format!(
                                        "{}×{} · {} · {:.0}fps",
                                        info.width,
                                        info.height,
                                        tr(lang, orientation_label(info.width, info.height)),
                                        info.fps
                                    ),
                                    None,
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let can_reload = !self.refreshing_sequence
                                        && !self.connecting
                                        && !self.busy;
                                    if tactile_button(
                                        ui,
                                        theme,
                                        &mut self.motion,
                                        "pop_reload_timeline",
                                        tr(lang, "Reload"),
                                        Some(Icon::Refresh),
                                        ButtonTone::Ghost,
                                        can_reload,
                                    )
                                    .on_hover_text(tr(
                                        lang,
                                        "Reload resolution, orientation, and tracks from the active editor timeline",
                                    ))
                                    .clicked()
                                        && can_reload
                                    {
                                        self.refresh_sequence(true);
                                    }
                                },
                            );
                        });
                    }
                    if self.override_res {
                        ui.add_space(SPACE_XS);
                        egui::Grid::new("res_override_grid")
                            .num_columns(2)
                            .spacing([SPACE_SM, SPACE_XS])
                            .show(ui, |ui| {
                                let mut w = self.res.width as i32;
                                scrub_label_int(
                                    ui,
                                    theme,
                                    "res_w",
                                    tr(lang, "Width"),
                                    &mut w,
                                    64..=7680,
                                    0.25,
                                    Some(1920),
                                );
                                self.res.width = w as u32;
                                ui.add(
                                    egui::DragValue::new(&mut self.res.width)
                                        .range(64..=7680)
                                        .suffix(" px"),
                                );
                                ui.end_row();

                                let mut h = self.res.height as i32;
                                scrub_label_int(
                                    ui,
                                    theme,
                                    "res_h",
                                    tr(lang, "Height"),
                                    &mut h,
                                    64..=4320,
                                    0.25,
                                    Some(1080),
                                );
                                self.res.height = h as u32;
                                ui.add(
                                    egui::DragValue::new(&mut self.res.height)
                                        .range(64..=4320)
                                        .suffix(" px"),
                                );
                                ui.end_row();

                                scrub_label_f32(
                                    ui,
                                    theme,
                                    "FPS",
                                    &mut self.res.fps,
                                    1.0..=120.0,
                                    0.25,
                                    Some(30.0),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut self.res.fps)
                                        .range(1.0..=120.0)
                                        .suffix(" fps"),
                                );
                                ui.end_row();
                            });
                    }
                });
            });
    }

    fn render_export_menu_popover(&mut self, ctx: &egui::Context, theme: &Theme, screen: Rect) {
        let lang = self.cfg.language;
        let p = theme.palette;
        let width = 260.0;
        egui::Area::new(egui::Id::unique("popover_export"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new((screen.max.x - width - 16.0).max(16.0), 58.0))
            .show(ctx, |ui| {
                let frame = egui::Frame::NONE
                    .inner_margin(Margin::same(SPACE_MD as i8))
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
                    ui.set_width(width - SPACE_MD * 2.0);
                    let dirty = srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project);
                    let can_single =
                        !self.busy && self.connected && !dirty && self.selected_cue.is_some();
                    let can_png = !self.busy && !dirty && !self.project.cues.is_empty();

                    ui.label(
                        egui::RichText::new(tr(lang, "Render Options"))
                            .font(font_section())
                            .color(p.text_primary),
                    );
                    ui.add_space(SPACE_XS);
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "exp_single_cue",
                        tr(lang, "Push selected cue only"),
                        Some(Icon::Play),
                        ButtonTone::Secondary,
                        can_single,
                    )
                    .clicked()
                        && can_single
                    {
                        self.popover = OpenPopover::None;
                        self.start_push(self.selected_cue.map(|i| vec![i]));
                    }
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "exp_fcpxml_pkg",
                        tr(lang, "Export FCPXML Package (Resolve)…"),
                        Some(Icon::Download),
                        ButtonTone::Secondary,
                        can_png,
                    )
                    .clicked()
                        && can_png
                    {
                        self.popover = OpenPopover::None;
                        self.start_fcpxml_export();
                    }
                    if tactile_button(
                        ui,
                        theme,
                        &mut self.motion,
                        "exp_png_seq",
                        tr(lang, "Export PNG sequences…"),
                        Some(Icon::Download),
                        ButtonTone::Secondary,
                        can_png,
                    )
                    .clicked()
                        && can_png
                    {
                        self.popover = OpenPopover::None;
                        self.start_png_export();
                    }
                });
            });
    }
}
