use super::icons::{paint_icon, Icon};
use crate::glass::{paint_surface, GlassSpec};
use crate::motion::{MotionStore, SpringPreset};
use crate::theme::{
    font_body, font_body_bold, font_caption, Theme, CONTROL_HEIGHT, CONTROL_HEIGHT_PRIMARY,
    CONTROL_PAD_X, RADIUS_CAPSULE,
};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Response, Sense, Vec2};

// ============================================================================
// Optical Glass Full-Radius Tactile Buttons (Fresnel + Chromatic Dispersion)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn tactile_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    motion: &mut MotionStore,
    id_salt: impl egui::AsIdSalt,
    label: &str,
    icon: Option<Icon>,
    tone: ButtonTone,
    enabled: bool,
) -> Response {
    let p = theme.palette;
    let font = if tone == ButtonTone::Primary { font_body_bold() } else { font_body() };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, Color32::WHITE);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let pad_x = if tone == ButtonTone::Primary { CONTROL_PAD_X + 4.0 } else { CONTROL_PAD_X };
    let h = if tone == ButtonTone::Primary { CONTROL_HEIGHT_PRIMARY } else { CONTROL_HEIGHT };
    let w = (galley.size().x + icon_w + pad_x * 2.0).max(if label.is_empty() { h } else { 52.0 });

    let (alloc_rect, response) = ui.allocate_exact_size(
        Vec2::new(w, h),
        if enabled { Sense::click() } else { Sense::hover() },
    );

    let id = ui.make_persistent_id(id_salt);
    let press_target = if enabled && response.is_pointer_button_down_on() { 0.965 } else { 1.0 };
    let hover_target = if enabled && response.hovered() { 1.0 } else { 0.0 };
    let scale = motion.animate(id.with("scale"), press_target, SpringPreset::Precise);
    let hover = motion.animate(id.with("hover"), hover_target, SpringPreset::Responsive);

    let rect = Rect::from_center_size(alloc_rect.center(), alloc_rect.size() * scale);

    let fg = match tone {
        ButtonTone::Primary => {
            if enabled {
                let crystal = p.accent.lerp_to_gamma(p.accent_hover, hover);
                paint_surface(
                    ui.painter(),
                    rect,
                    theme,
                    GlassSpec {
                        radius: RADIUS_CAPSULE,
                        elevated: true,
                        recessed: false,
                        crystal_fill: Some(crystal),
                        accent_tint: None,
                        hover_pos: response.hover_pos(),
                        hover_strength: hover,
                        selected: false,
                        focused: response.has_focus(),
                        refraction: true,
                    },
                );
                p.text_on_accent
            } else {
                paint_surface(
                    ui.painter(),
                    rect,
                    theme,
                    GlassSpec {
                        radius: RADIUS_CAPSULE,
                        elevated: false,
                        recessed: true,
                        crystal_fill: None,
                        accent_tint: None,
                        hover_pos: None,
                        hover_strength: 0.0,
                        selected: false,
                        focused: false,
                        refraction: true,
                    },
                );
                p.text_tertiary
            }
        }
        ButtonTone::Secondary => {
            paint_surface(
                ui.painter(),
                rect,
                theme,
                GlassSpec {
                    radius: RADIUS_CAPSULE,
                    elevated: enabled,
                    recessed: !enabled,
                    crystal_fill: None,
                    accent_tint: if hover > 0.05 { Some(p.accent.gamma_multiply(hover * 0.25)) } else { None },
                    hover_pos: response.hover_pos(),
                    hover_strength: hover,
                    selected: false,
                    focused: response.has_focus(),
                    refraction: true,
                },
            );
            if enabled { p.text_primary } else { p.text_tertiary }
        }
        ButtonTone::Ghost => {
            paint_surface(
                ui.painter(),
                rect,
                theme,
                GlassSpec {
                    radius: RADIUS_CAPSULE,
                    elevated: hover > 0.25,
                    recessed: false,
                    crystal_fill: None,
                    accent_tint: None,
                    hover_pos: response.hover_pos(),
                    hover_strength: hover,
                    selected: false,
                    focused: response.has_focus(),
                    refraction: true,
                },
            );
            if enabled {
                p.text_secondary.lerp_to_gamma(p.text_primary, hover)
            } else {
                p.text_tertiary
            }
        }
        ButtonTone::Danger => {
            paint_surface(
                ui.painter(),
                rect,
                theme,
                GlassSpec {
                    radius: RADIUS_CAPSULE,
                    elevated: enabled,
                    recessed: false,
                    crystal_fill: if enabled && hover > 0.4 { Some(p.danger.gamma_multiply(0.85)) } else { None },
                    accent_tint: Some(p.danger),
                    hover_pos: response.hover_pos(),
                    hover_strength: hover,
                    selected: false,
                    focused: response.has_focus(),
                    refraction: true,
                },
            );
            if enabled {
                if hover > 0.4 { p.text_on_accent } else { p.danger }
            } else {
                p.text_tertiary
            }
        }
    };

    let content_w = galley.size().x + icon_w;
    let mut x = rect.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        paint_icon(ui.painter(), Pos2::new(x + 6.0, rect.center().y), 13.0, ic, fg);
        x += icon_w;
    }
    if !label.is_empty() {
        ui.painter().galley(Pos2::new(x, rect.center().y - galley.size().y * 0.5), galley, fg);
    }

    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn icon_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    motion: &mut MotionStore,
    id_salt: impl egui::AsIdSalt,
    icon: Icon,
    tooltip: &str,
    active: bool,
    size: f32,
) -> Response {
    let p = theme.palette;
    let (alloc_rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let id = ui.make_persistent_id(id_salt);
    let scale = motion.animate(
        id.with("s"),
        if response.is_pointer_button_down_on() { 0.92 } else { 1.0 },
        SpringPreset::Precise,
    );
    let hover = motion.animate(id.with("h"), if response.hovered() { 1.0 } else { 0.0 }, SpringPreset::Responsive);
    let rect = Rect::from_center_size(alloc_rect.center(), alloc_rect.size() * scale);

    paint_surface(
        ui.painter(),
        rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: active || hover > 0.2,
            recessed: false,
            crystal_fill: if active { Some(p.accent) } else { None },
            accent_tint: if active { None } else if hover > 0.1 { Some(p.accent.gamma_multiply(hover * 0.2)) } else { None },
            hover_pos: response.hover_pos(),
            hover_strength: hover,
            selected: active,
            focused: response.has_focus(),
            refraction: true,
        },
    );

    let fg = if active {
        p.text_on_accent
    } else {
        p.text_secondary.lerp_to_gamma(p.text_primary, hover)
    };
    paint_icon(ui.painter(), rect.center(), size * 0.45, icon, fg);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.on_hover_text(tooltip)
}

// ============================================================================
// Spring-Animated Optical Glass Segmented Control (Full-Radius Gliding Lens)
// ============================================================================

pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    theme: &Theme,
    motion: &mut MotionStore,
    id_salt: impl egui::AsIdSalt,
    current: &mut T,
    options: &[(T, &str)],
    full_width: bool,
) -> bool {
    let p = theme.palette;
    let count = options.len().max(1);
    let height = CONTROL_HEIGHT + 2.0; // 34px outer track -> 28px inner gliding glass lens
    let total_w = if full_width {
        ui.available_width().max(count as f32 * 56.0)
    } else {
        options
            .iter()
            .map(|(_, lbl)| {
                let g = ui.painter().layout_no_wrap((*lbl).to_owned(), font_caption(), p.text_primary);
                g.size().x + CONTROL_PAD_X * 2.0
            })
            .sum::<f32>()
            .max(count as f32 * 64.0)
    };

    let (track_rect, track_resp) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());

    // Recessed full-radius glass trough
    paint_surface(
        ui.painter(),
        track_rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: false,
            recessed: true,
            crystal_fill: None,
            accent_tint: None,
            hover_pos: track_resp.hover_pos(),
            hover_strength: if track_resp.hovered() { 0.35 } else { 0.0 },
            selected: false,
            focused: false,
            refraction: true,
        },
    );

    let pad = 3.0;
    let inner = track_rect.shrink(pad);
    let seg_w = inner.width() / count as f32;
    let active_idx = options.iter().position(|(v, _)| v == current).unwrap_or(0);

    let id = ui.make_persistent_id(id_salt);
    let anim_idx = motion.animate(id.with("seg"), active_idx as f32, SpringPreset::Responsive);

    // Gliding Optical Glass Lens Indicator (pure clear crystal capsule with Fresnel & specular arcs)
    let pill_min_x = inner.min.x + anim_idx * seg_w;
    let pill_rect = Rect::from_min_size(Pos2::new(pill_min_x, inner.min.y), Vec2::new(seg_w, inner.height()));
    paint_surface(
        ui.painter(),
        pill_rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: true,
            recessed: false,
            crystal_fill: None,
            accent_tint: None,
            hover_pos: track_resp.hover_pos(),
            hover_strength: if track_resp.hovered() { 0.85 } else { 0.35 },
            selected: false,
            focused: false,
            refraction: true,
        },
    );

    let mut changed = false;
    for (i, (val, label)) in options.iter().enumerate() {
        let seg_rect = Rect::from_min_size(Pos2::new(inner.min.x + i as f32 * seg_w, inner.min.y), Vec2::new(seg_w, inner.height()));
        let resp = ui.interact(seg_rect, id.with(i), Sense::click());
        if resp.clicked() && *current != *val {
            *current = *val;
            changed = true;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let is_selected = *val == *current;
        let text_col = if is_selected {
            p.text_primary
        } else if resp.hovered() {
            p.text_primary.gamma_multiply(0.9)
        } else {
            p.text_secondary
        };
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            if is_selected { font_body_bold() } else { font_caption() },
            text_col,
        );
    }
    changed
}
