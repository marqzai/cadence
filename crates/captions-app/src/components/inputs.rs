use super::icons::{paint_icon, Icon};
use crate::glass::{build_surface_shapes, paint_surface, GlassSpec};
use crate::motion::{MotionStore, SpringPreset};
use crate::theme::{
    font_body, font_body_bold, font_caption, font_mono, Theme, BADGE_HEIGHT, CONTROL_HEIGHT,
    CONTROL_HEIGHT_SM, CONTROL_PAD_X, RADIUS_CAPSULE, RADIUS_CARD,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, Response, Sense, Stroke, Vec2,
};

// ============================================================================
// Standardized Full-Radius Optical Glass Inputs & Dropdowns
// ============================================================================

/// Standardized 32px full-radius Optical Glass single-line text field with Fresnel focus glow.
pub fn glass_text_field(
    ui: &mut egui::Ui,
    theme: &Theme,
    text: &mut String,
    hint: &str,
    width: f32,
    icon: Option<Icon>,
    password: bool,
    monospace: bool,
) -> Response {
    let p = theme.palette;
    let desired_w = if width.is_finite() { width } else { ui.available_width().max(80.0) };

    let outer = ui.allocate_ui_with_layout(
        Vec2::new(desired_w, CONTROL_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let rect = ui.max_rect();
            let bg_idx = ui.painter().add(egui::Shape::Noop);

            let pad_left = if icon.is_some() { 32.0 } else { CONTROL_PAD_X };
            let pad_right = CONTROL_PAD_X;
            let inner_rect = Rect::from_min_max(
                Pos2::new(rect.min.x + pad_left, rect.min.y + 4.0),
                Pos2::new((rect.max.x - pad_right).max(rect.min.x + pad_left + 16.0), rect.max.y - 4.0),
            );

            let mut edit = egui::TextEdit::singleline(text)
                .frame(egui::Frame::NONE)
                .hint_text(hint)
                .password(password)
                .desired_width(inner_rect.width());
            if monospace {
                edit = edit.font(font_mono());
            }

            let resp = ui.put(inner_rect, edit);

            // Paint concave optical glass well behind the TextEdit now that we know focus/hover state!
            let focused = resp.has_focus();
            let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
            let bg_shapes = build_surface_shapes(
                ui.ctx(),
                rect,
                theme,
                GlassSpec {
                    radius: RADIUS_CAPSULE,
                    elevated: false,
                    recessed: true,
                    crystal_fill: None,
                    accent_tint: None,
                    hover_pos: None,
                    hover_strength: if hovered { 0.65 } else { 0.0 },
                    selected: false,
                    focused,
                    refraction: false,
                },
            );
            ui.painter().set(bg_idx, egui::Shape::Vec(bg_shapes));

            if let Some(ic) = icon {
                paint_icon(
                    ui.painter(),
                    Pos2::new(rect.min.x + 16.0, rect.center().y),
                    13.0,
                    ic,
                    if focused { p.accent } else { p.text_tertiary },
                );
            }
            resp
        },
    );
    outer.inner
}

/// Standardized optical glass multiline text editor (16px rounded recessed glass well).
pub fn glass_multiline_field(
    ui: &mut egui::Ui,
    theme: &Theme,
    text: &mut String,
    hint: &str,
    rows: usize,
    monospace: bool,
) -> Response {
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let inner_resp = egui::Frame::NONE
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let mut edit = egui::TextEdit::multiline(text)
                .frame(egui::Frame::NONE)
                .desired_rows(rows)
                .desired_width(f32::INFINITY)
                .hint_text(hint);
            if monospace {
                edit = edit.font(font_mono());
            }
            ui.add(edit)
        });
    let rect = inner_resp.response.rect;
    let resp = inner_resp.inner;
    let focused = resp.has_focus();
    let bg_shapes = build_surface_shapes(
        ui.ctx(),
        rect,
        theme,
        GlassSpec {
            radius: RADIUS_CARD,
            elevated: false,
            recessed: true,
            crystal_fill: None,
            accent_tint: None,
            hover_pos: None,
            hover_strength: if resp.hovered() { 0.45 } else { 0.0 },
            selected: false,
            focused,
            refraction: false,
        },
    );
    ui.painter().set(bg_idx, egui::Shape::Vec(bg_shapes));
    resp
}

/// Standardized 32px full-radius Optical Glass dropdown trigger + floating glass popup menu.
pub fn glass_dropdown<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    theme: &Theme,
    motion: &mut MotionStore,
    id_salt: impl egui::AsIdSalt,
    current: &mut T,
    selected_text: &str,
    options: &[(T, String)],
    width: f32,
) -> bool {
    let p = theme.palette;
    let id = ui.make_persistent_id(id_salt);
    let popup_id = id.with("popup");
    let is_open = egui::Popup::is_id_open(ui.ctx(), popup_id);

    let desired_w = width.max(110.0);
    let (alloc_rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w, CONTROL_HEIGHT), Sense::click());
    let scale = motion.animate(
        id.with("s"),
        if resp.is_pointer_button_down_on() { 0.975 } else { 1.0 },
        SpringPreset::Precise,
    );
    let hover = motion.animate(id.with("h"), if resp.hovered() || is_open { 1.0 } else { 0.0 }, SpringPreset::Responsive);
    let rect = Rect::from_center_size(alloc_rect.center(), alloc_rect.size() * scale);

    paint_surface(
        ui.painter(),
        rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: false,
            recessed: true,
            crystal_fill: None,
            accent_tint: if is_open { Some(p.accent.gamma_multiply(0.25)) } else { None },
            hover_pos: None,
            hover_strength: hover,
            selected: is_open,
            focused: resp.has_focus(),
            refraction: false,
        },
    );

    let text_rect = Rect::from_min_max(
        Pos2::new(rect.min.x + CONTROL_PAD_X, rect.min.y),
        Pos2::new(rect.max.x - 28.0, rect.max.y),
    );
    ui.painter().with_clip_rect(text_rect).text(
        Pos2::new(text_rect.min.x, rect.center().y),
        Align2::LEFT_CENTER,
        selected_text,
        font_body(),
        p.text_primary,
    );
    paint_icon(
        ui.painter(),
        Pos2::new(rect.max.x - 15.0, rect.center().y),
        10.0,
        Icon::ChevronDown,
        if is_open { p.accent } else { p.text_secondary },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut changed = false;
    egui::Popup::menu(&resp)
        .id(popup_id)
        .width(desired_w)
        .show(|ui| {
            ui.set_min_width(desired_w - 16.0);
            for (val, label) in options {
                let active = val == current;
                let item_w = ui.available_width().max(desired_w - 16.0);
                let (item_rect, item_resp) = ui.allocate_exact_size(Vec2::new(item_w, CONTROL_HEIGHT_SM + 2.0), Sense::click());
                if active || item_resp.hovered() {
                    paint_surface(
                        ui.painter(),
                        item_rect,
                        theme,
                        GlassSpec {
                            radius: RADIUS_CAPSULE,
                            elevated: active,
                            recessed: false,
                            crystal_fill: if active { Some(p.accent) } else { None },
                            accent_tint: None,
                            hover_pos: item_resp.hover_pos(),
                            hover_strength: if item_resp.hovered() { 0.8 } else { 0.0 },
                            selected: false,
                            focused: false,
                            refraction: true,
                        },
                    );
                }
                ui.painter().text(
                    Pos2::new(item_rect.min.x + 12.0, item_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    if active { font_body_bold() } else { font_caption() },
                    if active { p.text_on_accent } else { p.text_primary },
                );
                if item_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if item_resp.clicked() {
                    if *current != *val {
                        *current = val.clone();
                        changed = true;
                    }
                    ui.close();
                }
            }
        });
    changed
}

// ============================================================================
// Spring Optical Glass Toggle Switch
// ============================================================================

pub fn toggle_switch(
    ui: &mut egui::Ui,
    theme: &Theme,
    motion: &mut MotionStore,
    id_salt: impl egui::AsIdSalt,
    value: &mut bool,
) -> bool {
    let p = theme.palette;
    let size = Vec2::new(42.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let id = ui.make_persistent_id(id_salt);
    let t = motion.animate(id.with("on"), if *value { 1.0 } else { 0.0 }, SpringPreset::Precise).clamp(0.0, 1.0);

    paint_surface(
        ui.painter(),
        rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: false,
            recessed: t < 0.5,
            crystal_fill: if t > 0.05 { Some(p.bg_control_hover.lerp_to_gamma(p.accent, t)) } else { None },
            accent_tint: None,
            hover_pos: resp.hover_pos(),
            hover_strength: if resp.hovered() { 0.6 } else { 0.0 },
            selected: false,
            focused: resp.has_focus(),
            refraction: true,
        },
    );

    let knob_r = 9.0;
    let x = egui::lerp((rect.min.x + 12.0)..=(rect.max.x - 12.0), t);
    let knob_center = Pos2::new(x, rect.center().y);
    ui.painter().circle_filled(knob_center + Vec2::new(0.0, 1.2), knob_r, Color32::from_black_alpha(65));
    ui.painter().circle_filled(knob_center, knob_r, Color32::WHITE);
    if !theme.reduce_transparency {
        ui.painter().circle_stroke(knob_center, knob_r, Stroke::new(0.9, p.specular_top));
    }
    changed
}

// ============================================================================
// Precision Interactive Timeline Scrubber (tabular timecode)
// ============================================================================

pub fn preview_scrubber(
    ui: &mut egui::Ui,
    theme: &Theme,
    motion: &mut MotionStore,
    t: &mut f32,
    duration: f32,
) -> bool {
    let p = theme.palette;
    let dur = duration.max(0.1);
    let avail_w = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail_w, 26.0), Sense::click_and_drag());

    let mut scrubbed = false;
    if (resp.dragged() || resp.clicked()) && rect.width() > 1.0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
            *t = frac * dur;
            scrubbed = true;
        }
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let id = ui.make_persistent_id("preview_scrubber");
    let active = resp.hovered() || resp.dragged();
    let expand = motion.animate(id.with("exp"), if active { 1.0 } else { 0.0 }, SpringPreset::Responsive);

    let track_h = egui::lerp(5.0..=7.0, expand);
    let track_rect = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));
    let track_r = CornerRadius::same((track_h * 0.5).ceil() as u8);
    ui.painter().rect_filled(track_rect, track_r, p.bg_glass_recessed);
    ui.painter().rect_stroke(track_rect, track_r, Stroke::new(0.8, p.hairline), egui::StrokeKind::Inside);

    let frac = (*t / dur).clamp(0.0, 1.0);
    let fill_w = (rect.width() * frac).max(track_h);
    let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w.min(rect.width()), track_h));
    ui.painter().rect_filled(fill_rect, track_r, p.accent);

    // Optical Glass thumb lens
    let thumb_x = rect.min.x + rect.width() * frac;
    let thumb_r = egui::lerp(6.5..=8.5, expand);
    let thumb_pos = Pos2::new(thumb_x.clamp(rect.min.x + thumb_r, rect.max.x - thumb_r), rect.center().y);
    let thumb_rect = Rect::from_center_size(thumb_pos, Vec2::splat(thumb_r * 2.0));
    paint_surface(
        ui.painter(),
        thumb_rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: true,
            recessed: false,
            crystal_fill: Some(Color32::WHITE),
            accent_tint: None,
            hover_pos: None,
            hover_strength: expand,
            selected: false,
            focused: false,
            refraction: true,
        },
    );
    ui.painter().circle_stroke(thumb_pos, thumb_r, Stroke::new(1.5, p.accent));

    scrubbed
}

// ============================================================================
// Optical Glass Full-Radius Filter Chips & Badges/Tags/Pills
// ============================================================================

pub fn filter_chip(
    ui: &mut egui::Ui,
    theme: &Theme,
    selected: bool,
    label: &str,
) -> Response {
    let p = theme.palette;
    let g = ui.painter().layout_no_wrap(label.to_owned(), font_caption(), Color32::WHITE);
    let size = Vec2::new(g.size().x + 24.0, CONTROL_HEIGHT_SM);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    paint_surface(
        ui.painter(),
        rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: selected || resp.hovered(),
            recessed: false,
            crystal_fill: if selected { Some(p.accent) } else { None },
            accent_tint: if !selected && resp.hovered() { Some(p.accent.gamma_multiply(0.3)) } else { None },
            hover_pos: resp.hover_pos(),
            hover_strength: if resp.hovered() { 1.0 } else { 0.0 },
            selected: false,
            focused: resp.has_focus(),
            refraction: true,
        },
    );

    let fg = if selected {
        p.text_on_accent
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };
    ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn mono_badge(ui: &mut egui::Ui, theme: &Theme, text: &str, tone_color: Option<Color32>) {
    let p = theme.palette;
    let g = ui.painter().layout_no_wrap(text.to_owned(), font_mono(), Color32::WHITE);
    let max_w = ui.available_width().max(40.0);
    let full_w = g.size().x + 18.0;
    let clamped = full_w > max_w;
    let size = Vec2::new(full_w.min(max_w), BADGE_HEIGHT);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());

    paint_surface(
        ui.painter(),
        rect,
        theme,
        GlassSpec {
            radius: RADIUS_CAPSULE,
            elevated: false,
            recessed: false,
            crystal_fill: None,
            accent_tint: tone_color,
            hover_pos: None,
            hover_strength: 0.0,
            selected: false,
            focused: false,
            refraction: true,
        },
    );

    let fg = tone_color.unwrap_or(p.text_secondary);
    let inner = rect.shrink2(Vec2::new(9.0, 0.0));
    let pos = if clamped {
        Pos2::new(inner.min.x, rect.center().y - g.size().y * 0.5)
    } else {
        rect.center() - g.size() * 0.5
    };
    ui.painter().with_clip_rect(inner).galley(pos, g, fg);
    if clamped {
        resp.on_hover_text(text);
    }
}

/// Format seconds in clean tabular `MM:SS.cc` notation.
pub fn format_timecode(sec: f64) -> String {
    let s = sec.max(0.0);
    let mins = (s / 60.0).floor() as u64;
    let rem = s - (mins as f64) * 60.0;
    format!("{mins:02}:{rem:05.2}")
}
