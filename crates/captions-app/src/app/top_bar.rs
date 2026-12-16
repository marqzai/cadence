use super::state::*;
use cadence::components::{
    filter_chip, icon_button, paint_icon, segmented_control, tactile_button, ButtonTone, Icon,
};
use cadence::glass::{paint_surface, GlassSpec};
use cadence::i18n::{fmt1, fmt3, tr, tr_dyn};
use cadence::motion::SpringPreset;
use cadence::theme::{
    font_body_bold, font_caption, font_mono, Theme, CONTROL_HEIGHT, RADIUS_CAPSULE, SPACE_MD, SPACE_SM, SPACE_XS,
};
use cadence::ui_state::srt_draft_dirty;
use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2,
};

impl App {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;
        let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let bar_rect = ui.max_rect();

        ui.horizontal(|ui| {
            ui.set_height(38.0);
            ui.spacing_mut().item_spacing.x = SPACE_MD;

            // Brand mark + title (also serves as window drag handle)
            let brand_resp = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_SM;
                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                    if let Some(tex) = &self.brand_icon_tex {
                        ui.painter().image(
                            tex.id(),
                            badge_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        let br = CornerRadius::same(7);
                        ui.painter().rect_filled(badge_rect, br, p.accent);
                        paint_icon(ui.painter(), badge_rect.center(), 14.0, Icon::Sparkles, Color32::WHITE);
                    }
                    ui.label(egui::RichText::new("Cadence").font(font_body_bold()).color(p.text_primary));
                })
                .response
                .interact(Sense::click_and_drag());
            if brand_resp.drag_started_by(egui::PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if brand_resp.double_clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
            }

            // Editor segmented switcher
            let mut ed = self.editor;
            if segmented_control(
                ui,
                theme,
                &mut self.motion,
                "editor_switch",
                &mut ed,
                &[
                    (TargetEditor::FilmCraft, "FilmCraft"),
                    (TargetEditor::EffectCraft, "EffectCraft"),
                    (TargetEditor::DaVinciResolve, "Resolve"),
                ],
                false,
            ) {
                self.switch_editor(ed);
            }

            // Connection & Output status pill (opens rich popover)
            let s = self.settings();
            let (status_col, status_txt) = if self.connected {
                (
                    p.success,
                    fmt3(
                        lang,
                        "Connected · {0} · {1} @ {2}fps",
                        format!("{}×{}", s.width, s.height),
                        tr_dyn(lang, orientation_label(s.width, s.height)),
                        format!("{:.0}", s.fps),
                    ),
                )
            } else if self.connecting {
                (p.warning, fmt1(lang, "Connecting to {0}…", self.editor.name()))
            } else {
                (p.text_tertiary, tr(lang, "Disconnected · Configure").to_string())
            };

            let g = ui.painter().layout_no_wrap(status_txt.clone(), font_caption(), p.text_primary);
            let pill_w = g.size().x + 46.0;
            let (pill_rect, pill_resp) = ui.allocate_exact_size(Vec2::new(pill_w, CONTROL_HEIGHT), Sense::click());
            let open_conn = self.popover == OpenPopover::Connection;
            paint_surface(
                ui.painter(),
                pill_rect,
                theme,
                GlassSpec {
                    radius: RADIUS_CAPSULE,
                    elevated: true,
                    recessed: false,
                    crystal_fill: None,
                    accent_tint: if self.connected { Some(p.success) } else if self.connecting { Some(p.warning) } else { None },
                    hover_pos: pill_resp.hover_pos(),
                    hover_strength: if pill_resp.hovered() { 1.0 } else { 0.0 },
                    selected: open_conn,
                    focused: pill_resp.has_focus(),
                    refraction: true,
                },
            );
            let dot_pos = Pos2::new(pill_rect.min.x + 14.0, pill_rect.center().y);
            if self.connected || self.connecting {
                ui.painter().circle_filled(dot_pos, 6.5, status_col.gamma_multiply(0.28));
            }
            ui.painter().circle_filled(dot_pos, 3.6, status_col);
            ui.painter().galley(Pos2::new(pill_rect.min.x + 25.0, pill_rect.center().y - g.size().y * 0.5), g, p.text_primary);
            paint_icon(ui.painter(), Pos2::new(pill_rect.max.x - 13.0, pill_rect.center().y), 10.0, Icon::ChevronDown, p.text_secondary);
            if pill_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if pill_resp.clicked() {
                self.popover = if open_conn { OpenPopover::None } else { OpenPopover::Connection };
            }

            if self.connected {
                let can_reload = !self.refreshing_sequence && !self.connecting && !self.busy;
                let reload_resp = ui
                    .add_enabled_ui(can_reload, |ui| {
                        icon_button(
                            ui,
                            theme,
                            &mut self.motion,
                            "top_reload_timeline",
                            Icon::Refresh,
                            tr(lang, "Reload resolution and orientation from timeline/sequence/composition"),
                            false,
                            CONTROL_HEIGHT,
                        )
                    })
                    .inner;
                if reload_resp.clicked() && can_reload {
                    self.refresh_sequence(true);
                }
            }

            // Right-aligned window controls + actions & Primary Dominant CTA
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_SM;

                // Frameless window controls (Close, Maximize/Restore, Minimize)
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "win_close",
                    Icon::Close,
                    tr(lang, "Close"),
                    false,
                    28.0,
                )
                .clicked()
                {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "win_maximize",
                    if is_maximized { Icon::Restore } else { Icon::Maximize },
                    if is_maximized { tr(lang, "Restore") } else { tr(lang, "Maximize") },
                    false,
                    28.0,
                )
                .clicked()
                {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                }
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "win_minimize",
                    Icon::Minimize,
                    tr(lang, "Minimize"),
                    false,
                    28.0,
                )
                .clicked()
                {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }

                // Subtle vertical divider between window controls and app actions
                let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 20.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        Pos2::new(sep_rect.center().x, sep_rect.min.y + 2.0),
                        Pos2::new(sep_rect.center().x, sep_rect.max.y - 2.0),
                    ],
                    Stroke::new(1.0, p.hairline),
                );

                let dirty = srt_draft_dirty(self.srt_mode, &self.srt_text, &self.project);
                let can_push = !self.busy && self.connected && !dirty;

                // Dominant Primary CTA
                let primary_label = if self.busy { tr(lang, "Rendering…") } else { tr(lang, "Insert into Editor") };
                let primary_resp = tactile_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "cta_push_all",
                    primary_label,
                    Some(Icon::Play),
                    ButtonTone::Primary,
                    can_push,
                );
                if primary_resp.clicked() && can_push {
                    self.start_push(None);
                }
                if !self.connected {
                    primary_resp.on_hover_text(tr(
                        lang,
                        "Connect to FilmCraft, EffectCraft, or DaVinci Resolve Studio first (click the status pill)",
                    ));
                }

                // Secondary Export / Single-cue menu button
                let open_exp = self.popover == OpenPopover::ExportMenu;
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "btn_export_menu",
                    Icon::Upload,
                    tr(lang, "More send and export options (Single cue, FCPXML, PNG)"),
                    open_exp,
                    32.0,
                )
                .clicked()
                {
                    self.popover = if open_exp { OpenPopover::None } else { OpenPopover::ExportMenu };
                }

                // About & Help modal button
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "btn_help_about",
                    Icon::Help,
                    tr(lang, "Help & About Cadence (F1)"),
                    self.about_help_open,
                    32.0,
                )
                .clicked()
                {
                    self.about_help_open = !self.about_help_open;
                    if self.about_help_open {
                        self.popover = OpenPopover::None;
                        self.font_popup = false;
                        if self.ffmpeg_ok.is_none() {
                            self.ffmpeg_ok = Some(captions_core::encode::ffmpeg_available());
                        }
                    }
                }

                // Preferences popover (General + AI & Automations)
                let open_pref = self.popover == OpenPopover::Preferences;
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "btn_prefs",
                    if self.cfg.light_mode { Icon::Sun } else { Icon::Moon },
                    tr(lang, "Preferences (Appearance, History, AI & Automation)"),
                    open_pref,
                    32.0,
                )
                .clicked()
                {
                    if !open_pref {
                        self.refresh_ai_cache();
                    }
                    self.popover = if open_pref { OpenPopover::None } else { OpenPopover::Preferences };
                }

                // AI Creative Director popover button
                let open_ai = self.popover == OpenPopover::AiDirector;
                let ai_active = open_ai || self.ai_running || self.ai_downloading.is_some();
                let ai_tip = if self.ai_running {
                    tr(lang, "Local AI: generating creative direction…")
                } else if self.ai_downloading.is_some() {
                    tr(lang, "Local AI: downloading model in the background…")
                } else if self.ai_installed.is_empty() {
                    tr(lang, "Local AI Creative Direction (click to enable or use quick mode)")
                } else {
                    tr(lang, "Local AI Creative Direction (style Global, Cues, and Words)")
                };
                if icon_button(
                    ui,
                    theme,
                    &mut self.motion,
                    "btn_ai_director",
                    Icon::Sparkles,
                    ai_tip,
                    ai_active,
                    32.0,
                )
                .clicked()
                {
                    if !open_ai {
                        self.refresh_ai_cache();
                    }
                    self.popover = if open_ai { OpenPopover::None } else { OpenPopover::AiDirector };
                }

                // Project Save & Open + Undo / Redo
                if icon_button(ui, theme, &mut self.motion, "btn_save_proj", Icon::Save, tr(lang, "Save project (Ctrl+S)"), false, 32.0).clicked() {
                    self.save_project();
                }
                if icon_button(ui, theme, &mut self.motion, "btn_open_proj", Icon::Folder, tr(lang, "Open project (Ctrl+O)"), false, 32.0).clicked() {
                    self.open_project();
                }
                let can_redo = self.history.can_redo() && !self.busy;
                ui.add_enabled_ui(can_redo, |ui| {
                    if icon_button(ui, theme, &mut self.motion, "btn_redo", Icon::Redo, tr(lang, "Redo (Ctrl+Shift+Z)"), false, 32.0).clicked() && can_redo {
                        self.redo();
                    }
                });
                let can_undo = self.history.can_undo() && !self.busy;
                ui.add_enabled_ui(can_undo, |ui| {
                    if icon_button(ui, theme, &mut self.motion, "btn_undo", Icon::Undo, tr(lang, "Undo (Ctrl+Z)"), false, 32.0).clicked() && can_undo {
                        self.undo();
                    }
                });

                if self.busy {
                    ui.spinner();
                }

                // Remaining flexible spacer inside top bar acts as native window drag & double-click maximize area
                let rem_w = ui.available_width();
                if rem_w > 8.0 {
                    let (_, drag_resp) = ui.allocate_exact_size(Vec2::new(rem_w, 34.0), Sense::click_and_drag());
                    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if drag_resp.double_clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }
                }
            });
        });
        let _ = bar_rect;
    }


    pub(super) fn bottom_status_bar(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let p = theme.palette;
        let lang = self.cfg.language;
        let last_msg = self.log.last().map(String::as_str).unwrap_or_else(|| tr(lang, "Ready."));

        ui.horizontal(|ui| {
            ui.set_height(22.0);
            if self.busy || self.ai_running || self.ai_downloading.is_some() {
                ui.spinner();
            }
            if let Some((tier, frac, ref stage)) = self.ai_downloading {
                ui.label(
                    egui::RichText::new(fmt3(
                        lang,
                        "AI ({0}): {1} ({2}%)",
                        tr_dyn(lang, tier.short_label()),
                        tr_dyn(lang, stage),
                        format!("{:.0}", frac * 100.0),
                    ))
                    .font(font_caption())
                    .color(p.accent),
                );
            } else if self.ai_running {
                ui.label(
                    egui::RichText::new(fmt1(lang, "AI: {0}", tr_dyn(lang, &self.ai_status)))
                        .font(font_caption())
                        .color(p.accent),
                );
            } else {
                ui.label(egui::RichText::new(last_msg).font(font_caption()).color(p.text_secondary));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let log_lbl = fmt1(lang, "Log ({0})", self.log.len());
                if filter_chip(ui, theme, self.log_open, &log_lbl).clicked() {
                    self.log_open = !self.log_open;
                }
                ui.label(
                    egui::RichText::new(tr(lang, "Space: Play/Pause · Ctrl+S: Save · Ctrl+Enter: Insert"))
                        .font(font_caption())
                        .color(p.text_tertiary),
                );
            });
        });

        let drawer_h = self.motion.animate(
            egui::Id::unique("log_drawer_h"),
            if self.log_open { 130.0 } else { 0.0 },
            SpringPreset::Smooth,
        );
        if drawer_h > 2.0 {
            ui.add_space(SPACE_XS);
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(drawer_h)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for l in &self.log {
                        ui.label(egui::RichText::new(l).font(font_mono()).color(p.text_secondary));
                    }
                });
        }
    }
}
