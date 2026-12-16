//! Design system foundations: semantic color tokens, standardized control geometry
//! (full-radius capsules, unified heights & paddings), bundled typography (Poppins + RobotoMono),
//! and egui Visuals synchronization.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Visuals};
use std::sync::Arc;

// ---- Modular spacing scale (pt) ----
pub const SPACE_XXS: f32 = 2.0;
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;

// ---- Standardized control metrics ----
pub const CONTROL_HEIGHT_PRIMARY: f32 = 36.0;
pub const CONTROL_HEIGHT: f32 = 32.0;
pub const CONTROL_HEIGHT_SM: f32 = 26.0;
pub const BADGE_HEIGHT: f32 = 22.0;
pub const CONTROL_PAD_X: f32 = 14.0;
pub const CONTROL_PAD_Y: f32 = 6.0;

// ---- Concentric & Full-Radius geometry ----
pub const RADIUS_CONTAINER: f32 = 20.0;
pub const RADIUS_CARD: f32 = 16.0;
pub const RADIUS_CONTROL: f32 = 16.0; // Full-radius for 32px controls
pub const RADIUS_COMPACT: f32 = 12.0;
pub const RADIUS_CAPSULE: f32 = 999.0;

#[inline]
pub fn concentric_radius(outer: f32, inset: f32) -> f32 {
    (outer - inset).max(6.0)
}

#[inline]
pub fn capsule_corner_radius(rect: egui::Rect) -> CornerRadius {
    let r = (rect.height() * 0.5).min(rect.width() * 0.5).round().clamp(0.0, 255.0) as u8;
    CornerRadius::same(r)
}

// ---- Semantic color tokens ----
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    // Surfaces
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_glass: Color32,
    pub bg_glass_strong: Color32,
    pub bg_glass_recessed: Color32,
    pub bg_control: Color32,
    pub bg_control_hover: Color32,
    pub bg_control_active: Color32,
    // Content
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub text_on_accent: Color32,
    // Brand & Actions
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub accent_subtle: Color32,
    pub accent_rose: Color32,
    pub accent_rose_subtle: Color32,
    // Semantic States
    pub success: Color32,
    pub success_subtle: Color32,
    pub warning: Color32,
    pub warning_subtle: Color32,
    pub danger: Color32,
    pub danger_subtle: Color32,
    // Borders & Optical Glass (Fresnel + Chromatic Dispersion)
    pub hairline: Color32,
    pub border_subtle: Color32,
    pub specular_top: Color32,
    pub specular_bottom: Color32,
    pub fresnel_rim: Color32,
    pub dispersion_cool: Color32,
    pub dispersion_warm: Color32,
    pub hover_glow: Color32,
    pub shadow_color: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg_canvas: Color32::from_rgb(10, 11, 16),
            bg_surface: Color32::from_rgb(16, 18, 25),
            bg_elevated: Color32::from_rgb(24, 28, 38),
            bg_glass: Color32::from_rgba_unmultiplied(28, 32, 44, 186),
            bg_glass_strong: Color32::from_rgba_unmultiplied(32, 37, 52, 224),
            bg_glass_recessed: Color32::from_rgba_unmultiplied(12, 14, 20, 212),
            bg_control: Color32::from_rgba_unmultiplied(34, 39, 54, 210),
            bg_control_hover: Color32::from_rgba_unmultiplied(46, 53, 72, 228),
            bg_control_active: Color32::from_rgba_unmultiplied(56, 64, 88, 240),
            text_primary: Color32::from_rgb(245, 247, 252),
            text_secondary: Color32::from_rgb(164, 172, 192),
            text_tertiary: Color32::from_rgb(115, 123, 145),
            text_on_accent: Color32::from_rgb(255, 255, 255),
            accent: Color32::from_rgb(10, 132, 255),
            accent_hover: Color32::from_rgb(54, 158, 255),
            accent_pressed: Color32::from_rgb(0, 110, 224),
            accent_subtle: Color32::from_rgba_unmultiplied(10, 132, 255, 42),
            accent_rose: Color32::from_rgb(255, 55, 95),
            accent_rose_subtle: Color32::from_rgba_unmultiplied(255, 55, 95, 38),
            success: Color32::from_rgb(48, 209, 88),
            success_subtle: Color32::from_rgba_unmultiplied(48, 209, 88, 36),
            warning: Color32::from_rgb(255, 214, 10),
            warning_subtle: Color32::from_rgba_unmultiplied(255, 214, 10, 36),
            danger: Color32::from_rgb(255, 69, 58),
            danger_subtle: Color32::from_rgba_unmultiplied(255, 69, 58, 38),
            hairline: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            border_subtle: Color32::from_rgba_unmultiplied(255, 255, 255, 38),
            specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 86),
            specular_bottom: Color32::from_rgba_unmultiplied(210, 228, 255, 36),
            fresnel_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 54),
            dispersion_cool: Color32::from_rgba_unmultiplied(92, 208, 255, 58),
            dispersion_warm: Color32::from_rgba_unmultiplied(255, 138, 210, 44),
            hover_glow: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
            shadow_color: Color32::from_rgba_unmultiplied(0, 0, 0, 135),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg_canvas: Color32::from_rgb(238, 240, 246),
            bg_surface: Color32::from_rgb(248, 249, 252),
            bg_elevated: Color32::from_rgb(255, 255, 255),
            bg_glass: Color32::from_rgba_unmultiplied(255, 255, 255, 198),
            bg_glass_strong: Color32::from_rgba_unmultiplied(255, 255, 255, 232),
            bg_glass_recessed: Color32::from_rgba_unmultiplied(226, 230, 240, 200),
            bg_control: Color32::from_rgba_unmultiplied(236, 240, 248, 220),
            bg_control_hover: Color32::from_rgba_unmultiplied(226, 232, 244, 238),
            bg_control_active: Color32::from_rgba_unmultiplied(214, 222, 238, 248),
            text_primary: Color32::from_rgb(16, 19, 28),
            text_secondary: Color32::from_rgb(76, 84, 102),
            text_tertiary: Color32::from_rgb(112, 120, 140),
            text_on_accent: Color32::from_rgb(255, 255, 255),
            accent: Color32::from_rgb(0, 122, 255),
            accent_hover: Color32::from_rgb(0, 106, 230),
            accent_pressed: Color32::from_rgb(0, 90, 204),
            accent_subtle: Color32::from_rgba_unmultiplied(0, 122, 255, 32),
            accent_rose: Color32::from_rgb(235, 38, 82),
            accent_rose_subtle: Color32::from_rgba_unmultiplied(235, 38, 82, 26),
            success: Color32::from_rgb(24, 160, 62),
            success_subtle: Color32::from_rgba_unmultiplied(24, 160, 62, 28),
            warning: Color32::from_rgb(198, 122, 0),
            warning_subtle: Color32::from_rgba_unmultiplied(198, 122, 0, 30),
            danger: Color32::from_rgb(224, 46, 38),
            danger_subtle: Color32::from_rgba_unmultiplied(224, 46, 38, 26),
            hairline: Color32::from_rgba_unmultiplied(15, 23, 42, 24),
            border_subtle: Color32::from_rgba_unmultiplied(15, 23, 42, 38),
            specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
            specular_bottom: Color32::from_rgba_unmultiplied(180, 210, 255, 110),
            fresnel_rim: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
            dispersion_cool: Color32::from_rgba_unmultiplied(36, 168, 255, 64),
            dispersion_warm: Color32::from_rgba_unmultiplied(240, 104, 180, 48),
            hover_glow: Color32::from_rgba_unmultiplied(0, 122, 255, 18),
            shadow_color: Color32::from_rgba_unmultiplied(15, 23, 42, 36),
        }
    }

    pub fn for_mode(light_mode: bool) -> Self {
        if light_mode {
            Self::light()
        } else {
            Self::dark()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub palette: Palette,
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
}

impl Theme {
    pub fn new(light_mode: bool, reduce_motion: bool, reduce_transparency: bool) -> Self {
        Self {
            palette: Palette::for_mode(light_mode),
            reduce_motion,
            reduce_transparency,
        }
    }
}

/// Embed bundled OFL fonts (Poppins Regular/Bold + RobotoMono) into egui.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "poppins".to_owned(),
        Arc::new(FontData::from_static(include_bytes!("../../../assets/fonts/Poppins-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "poppins_bold".to_owned(),
        Arc::new(FontData::from_static(include_bytes!("../../../assets/fonts/Poppins-Bold.ttf"))),
    );
    fonts.font_data.insert(
        "roboto_mono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!("../../../assets/fonts/RobotoMono.ttf"))),
    );

    if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
        fam.insert(0, "poppins".to_owned());
    }
    if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
        fam.insert(0, "roboto_mono".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        vec!["poppins_bold".to_owned(), "poppins".to_owned()],
    );

    ctx.set_fonts(fonts);
}

/// Apply semantic design tokens & full-radius standardized control metrics to egui globally.
pub fn apply_egui_theme(ctx: &egui::Context, theme: &Theme) {
    let p = theme.palette;
    let mut visuals = if p.is_dark { Visuals::dark() } else { Visuals::light() };

    visuals.panel_fill = p.bg_surface;
    visuals.window_fill = if theme.reduce_transparency { p.bg_elevated } else { p.bg_glass_strong };
    visuals.extreme_bg_color = p.bg_glass_recessed;
    visuals.faint_bg_color = p.bg_elevated;
    visuals.override_text_color = None;
    visuals.hyperlink_color = p.accent;
    visuals.warn_fg_color = p.warning;
    visuals.error_fg_color = p.danger;

    visuals.window_corner_radius = CornerRadius::same(RADIUS_CONTAINER as u8);
    visuals.window_stroke = Stroke::new(1.0, p.fresnel_rim);
    visuals.window_shadow = Shadow {
        offset: [0, 12],
        blur: 28,
        spread: 0,
        color: p.shadow_color,
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: p.shadow_color,
    };

    visuals.selection.bg_fill = p.accent_subtle;
    visuals.selection.stroke = Stroke::new(1.5, p.accent);

    // Full-radius pill geometry across all native egui controls (ComboBox, DragValue, TextEdit, Sliders)
    let r_full = CornerRadius::same(16);
    visuals.widgets.noninteractive.bg_fill = p.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = p.bg_elevated;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.hairline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.corner_radius = r_full;

    visuals.widgets.inactive.bg_fill = p.bg_control;
    visuals.widgets.inactive.weak_bg_fill = p.bg_control;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.fresnel_rim.gamma_multiply(0.75));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = r_full;

    visuals.widgets.hovered.bg_fill = p.bg_control_hover;
    visuals.widgets.hovered.weak_bg_fill = p.bg_control_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.specular_top.gamma_multiply(0.85));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = r_full;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = p.bg_control_active;
    visuals.widgets.active.weak_bg_fill = p.bg_control_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.active.corner_radius = r_full;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = p.bg_control_hover;
    visuals.widgets.open.weak_bg_fill = p.bg_control_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.25, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.open.corner_radius = r_full;

    visuals.slider_trailing_fill = true;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(SPACE_SM, SPACE_SM);
    style.spacing.button_padding = egui::vec2(CONTROL_PAD_X, CONTROL_PAD_Y);
    style.spacing.window_margin = Margin::same(SPACE_MD as i8);
    style.spacing.indent = SPACE_MD;
    style.spacing.slider_width = 140.0;
    style.spacing.combo_width = 140.0;
    style.spacing.interact_size = egui::vec2(36.0, CONTROL_HEIGHT);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;

    style.text_styles.insert(TextStyle::Heading, FontId::new(18.0, FontFamily::Name("bold".into())));
    style.text_styles.insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace));

    ctx.set_global_style(style);
}

pub fn font_title() -> FontId {
    FontId::new(17.0, FontFamily::Name("bold".into()))
}

pub fn font_section() -> FontId {
    FontId::new(12.0, FontFamily::Name("bold".into()))
}

pub fn font_body() -> FontId {
    FontId::new(13.0, FontFamily::Proportional)
}

pub fn font_body_bold() -> FontId {
    FontId::new(13.0, FontFamily::Name("bold".into()))
}

pub fn font_caption() -> FontId {
    FontId::new(11.5, FontFamily::Proportional)
}

pub fn font_mono() -> FontId {
    FontId::new(11.5, FontFamily::Monospace)
}
