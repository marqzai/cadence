use captions_core::{render::render_frame, templates};
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or("/tmp/sheet.png".into());
    let filter = args.get(2).cloned();
    let (w, h) = (320u32, 180u32);
    let times = [0.15f32, 0.4, 0.7, 1.1, 1.6];
    let defs: Vec<_> = templates::all().iter().filter(|d| filter.as_deref().map_or(true, |f| f.split(',').any(|x| x == d.id))).collect();
    let mut sheet = Pixmap::new(w * times.len() as u32, h * defs.len() as u32).unwrap();
    sheet.fill(Color::from_rgba8(24, 26, 34, 255));
    for (r, def) in defs.iter().enumerate() {
        let st = def.default_style();
        for (c, t) in times.iter().enumerate() {
            let f = render_frame(def, def.sample_text, &st, w, h, *t, 2.6);
            sheet.draw_pixmap((c as u32 * w) as i32, (r as u32 * h) as i32, f.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }
    sheet.save_png(&out).unwrap();
    println!("{} rows -> {}", defs.len(), out);
}
