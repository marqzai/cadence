use super::icons::{paint_icon, Icon};
use crate::glass::{paint_surface, GlassSpec};
use crate::motion::{MotionStore, SpringPreset};
use crate::theme::{font_caption, Theme, RADIUS_CAPSULE, SPACE_SM, SPACE_XS};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Vec2};
use std::time::{Duration, Instant};

// ============================================================================
// Non-blocking Optical Glass Toast Notification System
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

struct Toast {
    id: u64,
    kind: ToastKind,
    text: String,
    created: Instant,
    ttl: Duration,
}

#[derive(Default)]
pub struct ToastManager {
    next_id: u64,
    items: Vec<Toast>,
}

impl ToastManager {
    pub fn push(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.next_id += 1;
        let ttl = match kind {
            ToastKind::Error => Duration::from_secs(6),
            ToastKind::Warning => Duration::from_secs(5),
            ToastKind::Success | ToastKind::Info => Duration::from_secs(3),
        };
        self.items.push(Toast {
            id: self.next_id,
            kind,
            text: text.into(),
            created: Instant::now(),
            ttl,
        });
        if self.items.len() > 4 {
            self.items.remove(0);
        }
    }

    pub fn has_active(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, motion: &mut MotionStore) {
        let now = Instant::now();
        self.items.retain(|t| now.duration_since(t.created) < t.ttl);
        if self.items.is_empty() {
            return;
        }

        let p = theme.palette;
        let screen = ctx.content_rect();
        let mut dismiss_id = None;

        egui::Area::new(egui::Id::unique("cadence_toasts"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(screen.max.x - 344.0, screen.max.y - 44.0 - (self.items.len() as f32) * 48.0))
            .show(ctx, |ui| {
                ui.set_width(328.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_SM;
                    for toast in &self.items {
                        let age = now.duration_since(toast.created).as_secs_f32();
                        let remain = toast.ttl.as_secs_f32() - age;
                        let target_alpha = if remain < 0.35 { 0.0 } else { 1.0 };
                        let anim = motion.animate(
                            ui.make_persistent_id(("toast", toast.id)),
                            target_alpha,
                            SpringPreset::Smooth,
                        );
                        let slide_y = if theme.reduce_motion { 0.0 } else { (1.0 - anim) * 14.0 };

                        let (accent, icon) = match toast.kind {
                            ToastKind::Success => (p.success, Icon::Check),
                            ToastKind::Warning => (p.warning, Icon::Alert),
                            ToastKind::Error => (p.danger, Icon::Alert),
                            ToastKind::Info => (p.accent, Icon::Sparkles),
                        };

                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(328.0, 40.0), Sense::click());
                        let draw_rect = rect.translate(Vec2::new(0.0, slide_y));
                        paint_surface(
                            ui.painter(),
                            draw_rect,
                            theme,
                            GlassSpec {
                                radius: RADIUS_CAPSULE,
                                elevated: true,
                                recessed: false,
                                crystal_fill: None,
                                accent_tint: Some(accent),
                                hover_pos: resp.hover_pos(),
                                hover_strength: if resp.hovered() { 1.0 } else { 0.0 },
                                selected: false,
                                focused: false,
                                refraction: true,
                            },
                        );

                        let icon_pos = Pos2::new(draw_rect.min.x + 22.0, draw_rect.center().y);
                        ui.painter().circle_filled(icon_pos, 10.0, accent.gamma_multiply(0.22));
                        paint_icon(ui.painter(), icon_pos, 11.0, icon, accent);

                        let text_rect = Rect::from_min_max(
                            Pos2::new(draw_rect.min.x + 40.0, draw_rect.min.y + SPACE_XS),
                            Pos2::new(draw_rect.max.x - 16.0, draw_rect.max.y - SPACE_XS),
                        );
                        let clipped = ui.painter().with_clip_rect(text_rect);
                        clipped.text(
                            Pos2::new(text_rect.min.x, draw_rect.center().y),
                            Align2::LEFT_CENTER,
                            &toast.text,
                            font_caption(),
                            p.text_primary,
                        );

                        if resp.clicked() {
                            dismiss_id = Some(toast.id);
                        }
                    }
                });
            });

        if let Some(id) = dismiss_id {
            self.items.retain(|t| t.id != id);
        }
    }
}
