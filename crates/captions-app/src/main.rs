//! Cadence — Studio-grade kinetic captions & dynamic typography panel (egui) for FilmCraft, EffectCraft & DaVinci Resolve.

mod app;

use app::App;
use eframe::egui;

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/cadence-64.png");

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_titlebar_buttons_shown(false)
        .with_resizable(true)
        .with_inner_size([1380.0, 880.0])
        .with_min_inner_size([960.0, 640.0])
        .with_title("Cadence");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(APP_ICON_PNG) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    let opts = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native("Cadence", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
