mod actions;
mod cues_deck;
mod gallery;
mod inspector_style;
mod inspector_tools;
mod modals;
mod popovers;
mod stage;
mod state;
mod top_bar;
mod workers;

pub(crate) use state::App;

use cadence::theme::{apply_egui_theme, SPACE_LG, SPACE_MD, SPACE_SM};
use eframe::egui::{self, Margin, Stroke};
use std::time::Instant;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique("cadence_ui_language"), self.cfg.language));
        self.poll();
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(self.window_focused);
        if focused
            && !self.window_focused
            && self.connected
            && !self.connecting
            && !self.busy
            && !self.refreshing_sequence
            && self.last_auto_sync.elapsed() >= std::time::Duration::from_secs(2)
        {
            self.refresh_sequence(false);
        }
        self.window_focused = focused;
        self.handle_shortcuts(&ctx);

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;

        let theme_key = (self.cfg.light_mode, self.cfg.reduce_motion, self.cfg.reduce_transparency);
        let theme = self.theme();
        if self.theme_applied != Some(theme_key) {
            if self.theme_applied.is_none() {
                // Reinforce frameless window after initial map (guards against Wayland/X11 WM races)
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            }
            apply_egui_theme(&ctx, &theme);
            self.theme_applied = Some(theme_key);
        }

        self.motion.begin_frame(dt, theme.reduce_motion);
        let p = theme.palette;

        // 1. Top Floating Glass Bar
        egui::Panel::top("studio_top_bar")
            .frame(
                egui::Frame::NONE
                    .fill(if theme.reduce_transparency { p.bg_surface } else { p.bg_glass_strong })
                    .inner_margin(Margin::symmetric(SPACE_LG as i8, SPACE_SM as i8))
                    .stroke(Stroke::new(1.0, p.hairline)),
            )
            .show(ui, |ui| {
                self.top_bar(ui, &theme);
            });

        // 2. Slim Bottom Status Bar + Expandable Log Drawer
        egui::Panel::bottom("studio_status_bar")
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .inner_margin(Margin::symmetric(SPACE_LG as i8, 5))
                    .stroke(Stroke::new(1.0, p.hairline)),
            )
            .show(ui, |ui| {
                self.bottom_status_bar(ui, &theme);
            });

        // 3. Left Sidebar — Template Gallery
        egui::Panel::left("studio_gallery")
            .default_size(320.0)
            .min_size(250.0)
            .max_size(460.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .inner_margin(Margin::same(SPACE_MD as i8))
                    .stroke(Stroke::new(1.0, p.hairline)),
            )
            .show(ui, |ui| {
                if self.busy {
                    ui.disable();
                }
                self.template_gallery(ui, &theme);
            });

        // 4. Right Inspector — Style & Presets
        egui::Panel::right("studio_inspector")
            .default_size(356.0)
            .min_size(310.0)
            .max_size(460.0)
            .resizable(true)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_surface)
                    .inner_margin(Margin::same(SPACE_MD as i8))
                    .stroke(Stroke::new(1.0, p.hairline)),
            )
            .show(ui, |ui| {
                if self.busy {
                    ui.disable();
                }
                self.right_inspector(ui, &theme);
            });

        // 5. Center Stage — Live Canvas & Cue Deck
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.bg_canvas)
                    .inner_margin(Margin::same(SPACE_LG as i8)),
            )
            .show(ui, |ui| {
                if self.busy {
                    ui.disable();
                }
                self.center_stage(ui, &theme);
            });

        // 6. Track Undo/Redo history for ANY project or app customization performed this frame
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        let snap = self.snapshot();
        self.history.track(&snap, pointer_down);

        // 7. Frameless Window Edge Resize Handles (when not maximized)
        frameless_resize_handles(&ctx);

        // 7. Floating Popovers, Onboarding / About Modals & Glass Toasts
        self.render_popovers(&ctx, &theme);
        self.render_ai_onboarding_modal(&ctx, &theme);
        self.render_about_help_modal(&ctx, &theme);
        self.toasts.show(&ctx, &theme, &mut self.motion);

        // Perceptual performance: only request high-rate repaints while springs/toasts/jobs are active.
        if self.motion.any_active()
            || self.toasts.has_active()
            || self.busy
            || self.connecting
            || self.transcribing
            || self.ai_running
            || self.ai_downloading.is_some()
        {
            ctx.request_repaint();
        }
    }
}

fn frameless_resize_handles(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let rect = ctx.content_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let margin = 6.0;
    let left = pos.x <= rect.min.x + margin;
    let right = pos.x >= rect.max.x - margin;
    let top = pos.y <= rect.min.y + margin;
    let bottom = pos.y >= rect.max.y - margin;

    let dir = match (left, right, top, bottom) {
        (true, _, true, _) => Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe)),
        (_, true, true, _) => Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw)),
        (true, _, _, true) => Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw)),
        (_, true, _, true) => Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe)),
        (true, _, _, _) => Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal)),
        (_, true, _, _) => Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal)),
        (_, _, true, _) => Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical)),
        (_, _, _, true) => Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical)),
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

