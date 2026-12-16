//! Generates the list-card GIFs into assets/previews/<id>.gif.
use captions_core::{encode::render_preview_gif, templates};

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "assets/previews".into()));
    std::fs::create_dir_all(&out).unwrap();
    for def in templates::all() {
        let gif = render_preview_gif(def, 256, 144, 20).expect("gif");
        std::fs::write(out.join(format!("{}.gif", def.id)), &gif).unwrap();
        println!("{} {} KB", def.id, gif.len() / 1024);
    }
}
