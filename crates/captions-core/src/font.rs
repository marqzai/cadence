//! Font discovery (system + bundled OFL) and glyph outlines.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::{Path, PathBuilder};
use unicode_script::{Script, UnicodeScript};

const BUNDLED: &[(&str, &[u8])] = &[
    ("Anton-Regular", include_bytes!("../../../assets/fonts/Anton-Regular.ttf")),
    ("BebasNeue-Regular", include_bytes!("../../../assets/fonts/BebasNeue-Regular.ttf")),
    ("Caveat", include_bytes!("../../../assets/fonts/Caveat.ttf")),
    ("Oswald", include_bytes!("../../../assets/fonts/Oswald.ttf")),
    ("PlayfairDisplay", include_bytes!("../../../assets/fonts/PlayfairDisplay.ttf")),
    ("Poppins-Bold", include_bytes!("../../../assets/fonts/Poppins-Bold.ttf")),
    ("Poppins-Regular", include_bytes!("../../../assets/fonts/Poppins-Regular.ttf")),
    ("RobotoMono", include_bytes!("../../../assets/fonts/RobotoMono.ttf")),
];

pub const DEFAULT_FAMILY: &str = "Poppins";

/// Outline of one glyph in em units (1.0 = font size), y pointing down, baseline at y = 0.
pub struct GlyphShape {
    pub path: Option<Path>,
    /// Horizontal advance in em units.
    pub advance: f32,
}

pub struct Font {
    data: Arc<Vec<u8>>,
    index: u32,
    cache: Mutex<HashMap<char, Arc<GlyphShape>>>,
    shaped_cache: Mutex<HashMap<u16, Arc<GlyphShape>>>,
    runs_cache: Mutex<HashMap<Vec<(char, usize)>, Vec<ShapedGlyph>>>,
    shaping_font: Option<harfrust::Font>,
    pub ascender: f32,
    pub descender: f32,
    pub line_gap: f32,
    pub cap_height: f32,
}

/// A positioned font glyph and the original character index of its cluster.
#[derive(Clone)]
pub struct ShapedGlyph {
    pub glyph_id: u16,
    pub cluster: usize,
    pub shape: Arc<GlyphShape>,
    pub advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
}

struct Builder {
    pb: PathBuilder,
    k: f32,
}

impl ttf_parser::OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(x * self.k, -y * self.k);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(x * self.k, -y * self.k);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(x1 * self.k, -y1 * self.k, x * self.k, -y * self.k);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            x1 * self.k,
            -y1 * self.k,
            x2 * self.k,
            -y2 * self.k,
            x * self.k,
            -y * self.k,
        );
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

impl harfrust::font::glyph::outline::PathSink for Builder {
    fn move_to(&mut self, x: f32, y: f32) { self.pb.move_to(x * self.k, -y * self.k); }
    fn line_to(&mut self, x: f32, y: f32) { self.pb.line_to(x * self.k, -y * self.k); }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) { self.pb.quad_to(x1 * self.k, -y1 * self.k, x * self.k, -y * self.k); }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) { self.pb.cubic_to(x1 * self.k, -y1 * self.k, x2 * self.k, -y2 * self.k, x * self.k, -y * self.k); }
    fn close(&mut self) { self.pb.close(); }
}

impl Font {
    fn new(data: Arc<Vec<u8>>, index: u32) -> Option<Self> {
        let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = data.clone();
        let shaping_font = harfrust::Font::new(blob, index);
        let (ascender, descender, line_gap, cap_height) = if let Ok(face) = ttf_parser::Face::parse(&data, index) {
            let upem = face.units_per_em() as f32;
            (face.ascender() as f32 / upem, face.descender() as f32 / upem, face.line_gap() as f32 / upem, face.capital_height().map(|c| c as f32 / upem).unwrap_or(0.7))
        } else {
            let font = shaping_font.as_ref()?;
            let metrics = font.metrics();
            let upem = font.units_per_em() as f32;
            let line = metrics.h_line()?;
            (line.ascender.to_f32() / upem, line.descender.to_f32() / upem, line.line_gap.to_f32() / upem, metrics.cap_height.map(|c| c.to_f32() / upem).unwrap_or(0.7))
        };
        Some(Self {
            data,
            index,
            cache: Mutex::new(HashMap::new()),
            shaped_cache: Mutex::new(HashMap::new()),
            runs_cache: Mutex::new(HashMap::new()),
            shaping_font,
            ascender,
            descender,
            line_gap,
            cap_height,
        })
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Option<Arc<Font>> {
        Font::new(Arc::new(bytes), 0).map(Arc::new)
    }

    fn supports_text(&self, text: &str) -> bool {
        let face = ttf_parser::Face::parse(&self.data, self.index).ok();
        text.chars().all(|ch| {
            let selector = ('\u{fe00}'..='\u{fe0f}').contains(&ch) || ('\u{e0100}'..='\u{e01ef}').contains(&ch);
            ch.is_whitespace() || ch.is_control() || selector
                || unicode_general_category::get_general_category(ch) == unicode_general_category::GeneralCategory::Format
                || face.as_ref().and_then(|f| f.glyph_index(ch)).is_some()
                || (face.is_none() && self.shaping_font.as_ref().and_then(|f| f.charmap().map_unicode(ch as u32)).is_some())
        })
    }

    /// Shape a single left-to-right font run. Indices are supplied by the caller in source characters.
    pub fn shape(&self, input: &[(char, usize)]) -> Option<Vec<ShapedGlyph>> {
        if let Some(glyphs) = self.runs_cache.lock().unwrap().get(input).cloned() { return Some(glyphs); }
        let font = self.shaping_font.as_ref()?;
        let mut buffer = harfrust::Buffer::new();
        for &(ch, index) in input {
            buffer.push(ch as u32, u32::try_from(index).ok()?);
        }
        buffer.guess_segment_properties();
        buffer.set_direction(harfrust::Direction::LeftToRight);
        // Preserve the established letter-by-letter timing for Latin text. Other scripts need
        // their default OpenType features, including contextual substitutions and positioning.
        let features = [
            harfrust::Feature::new(harfrust::Tag::new(b"liga"), 0, ..),
            harfrust::Feature::new(harfrust::Tag::new(b"clig"), 0, ..),
            harfrust::Feature::new(harfrust::Tag::new(b"kern"), 0, ..),
        ];
        let latin_only = input.iter().all(|(ch, _)| matches!(ch.script(), Script::Latin | Script::Common | Script::Inherited | Script::Unknown));
        let options = if latin_only { harfrust::ShapeOptions::new().features(&features) } else { harfrust::ShapeOptions::new() };
        harfrust::shape(&harfrust::ShaperFont::new(font), &mut buffer, options).ok()?;
        let scale = 1.0 / font.units_per_em() as f32;
        let glyphs: Vec<ShapedGlyph> = buffer.glyph_infos().iter().zip(buffer.glyph_positions()).map(|(info, pos)| {
            let glyph_id = u16::try_from(info.glyph_id).ok()?;
            Some(ShapedGlyph {
                glyph_id,
                cluster: info.cluster as usize,
                shape: self.glyph_id(glyph_id),
                advance: pos.x_advance as f32 * scale,
                x_offset: pos.x_offset as f32 * scale,
                y_offset: -(pos.y_offset as f32) * scale,
            })
        }).collect::<Option<_>>()?;
        let mut cache = self.runs_cache.lock().unwrap();
        if cache.len() >= 256 { cache.clear(); }
        cache.insert(input.to_vec(), glyphs.clone());
        Some(glyphs)
    }

    fn glyph_id(&self, id: u16) -> Arc<GlyphShape> {
        if let Some(shape) = self.shaped_cache.lock().unwrap().get(&id) { return shape.clone(); }
        let shape = Arc::new(self.build_glyph_id(ttf_parser::GlyphId(id)));
        self.shaped_cache.lock().unwrap().insert(id, shape.clone());
        shape
    }

    /// Glyph outline for `ch` (cached). Missing glyphs become an empty shape with a space advance.
    pub fn glyph(&self, ch: char) -> Arc<GlyphShape> {
        if let Some(s) = self.cache.lock().unwrap().get(&ch) {
            return s.clone();
        }
        let shape = Arc::new(self.build_glyph(ch));
        self.cache.lock().unwrap().insert(ch, shape.clone());
        shape
    }

    fn build_glyph(&self, ch: char) -> GlyphShape {
        let id = ttf_parser::Face::parse(&self.data, self.index).ok().and_then(|face| face.glyph_index(ch).map(|id| id.0))
            .or_else(|| self.shaping_font.as_ref().and_then(|font| font.charmap().map_unicode(ch as u32)).and_then(|id| u16::try_from(id.to_u32()).ok()));
        let Some(id) = id else {
            return GlyphShape { path: None, advance: if ch == '\t' { 1.2 } else { 0.3 } };
        };
        self.build_glyph_id(ttf_parser::GlyphId(id))
    }

    fn build_glyph_id(&self, id: ttf_parser::GlyphId) -> GlyphShape {
        let Ok(face) = ttf_parser::Face::parse(&self.data, self.index) else {
            let Some(font) = self.shaping_font.as_ref() else { return GlyphShape { path: None, advance: 0.3 } };
            let gid = harfrust::GlyphId::new(id.0 as u32);
            let k = 1.0 / font.units_per_em() as f32;
            let advance = font.glyph_metrics().h_advance(gid) * k;
            let mut builder = Builder { pb: PathBuilder::new(), k };
            let has = font.outline_glyphs().get(gid).is_some_and(|outline| outline.draw(&Default::default(), Default::default(), &mut builder).is_ok());
            return GlyphShape { path: if has { builder.pb.finish() } else { None }, advance };
        };
        let k = 1.0 / face.units_per_em() as f32;
        let advance = face.glyph_hor_advance(id).map(|a| a as f32 * k).unwrap_or(0.5);
        let mut b = Builder { pb: PathBuilder::new(), k };
        let has = face.outline_glyph(id, &mut b).is_some();
        let path = if has { b.pb.finish() } else { None };
        GlyphShape { path, advance }
    }
}

/// All known faces: system fonts plus the bundled OFL pack.
pub struct FontLibrary {
    db: fontdb::Database,
    families: Vec<String>,
    bundled_families: Vec<String>,
    cache: Mutex<HashMap<(String, bool), Option<Arc<Font>>>>,
    fallback_cache: Mutex<HashMap<char, Option<Arc<GlyphShape>>>>,
    fallback_fonts: Mutex<HashMap<String, Option<Arc<Font>>>>,
}

static LIBRARY: OnceLock<FontLibrary> = OnceLock::new();

/// Global font library. The first call loads system fonts (can take a moment).
pub fn library() -> &'static FontLibrary {
    LIBRARY.get_or_init(FontLibrary::init)
}

fn load_host_fonts(db: &mut fontdb::Database, host_root: &std::path::Path) {
    db.load_fonts_dir(host_root.join("usr/share/fonts"));
    db.load_fonts_dir(host_root.join("usr/local/share/fonts"));
}

fn load_type1_fonts(db: &mut fontdb::Database, roots: &[std::path::PathBuf]) {
    use harfrust::font::{attribute::Style as FontStyle, name::NameId};
    let mut pending = roots.to_vec();
    let mut seen = std::collections::HashSet::new();
    while let Some(path) = pending.pop() {
        let Ok(path) = std::fs::canonicalize(path) else { continue };
        if !seen.insert(path.clone()) { continue; }
        if path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&path) { pending.extend(entries.flatten().map(|e| e.path())); }
            continue;
        }
        let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(extension.as_str(), "pfb" | "pfa" | "t1") { continue; }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Some(font) = Font::new(Arc::new(bytes), 0) else { continue };
        let Some(face) = font.shaping_font.as_ref() else { continue };
        if !matches!(face.kind(), harfrust::font::Kind::Type1(_)) { continue; }
        let Some(family) = face.names().get(NameId::FAMILY_NAME).and_then(|name| name.english_or_first()).map(|name| name.name().to_string()) else { continue };
        let post_script_name = face.names().get(NameId::POSTSCRIPT_NAME).and_then(|name| name.english_or_first()).map(|name| name.name().to_string()).unwrap_or_else(|| family.clone());
        let attributes = face.default_attributes();
        let style = match attributes.style { FontStyle::Normal => fontdb::Style::Normal, FontStyle::Italic => fontdb::Style::Italic, FontStyle::Oblique(_) => fontdb::Style::Oblique };
        db.push_face_info(fontdb::FaceInfo {
            id: fontdb::ID::dummy(), source: fontdb::Source::File(path), index: 0,
            families: vec![(family, fontdb::Language::English_UnitedStates)], post_script_name,
            style, weight: fontdb::Weight(attributes.weight.value().clamp(1.0, 1000.0) as u16),
            stretch: fontdb::Stretch::Normal, monospaced: false,
        });
    }
}

impl FontLibrary {
    fn init() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        if std::path::Path::new("/.flatpak-info").exists() {
            load_host_fonts(&mut db, std::path::Path::new("/run/host"));
            if let Some(home) = std::env::var_os("HOME") {
                db.load_fonts_dir(std::path::PathBuf::from(home).join(".local/share/fonts"));
            }
        }
        let mut type1_roots = if std::path::Path::new("/.flatpak-info").exists() {
            vec!["/run/host/usr/share/fonts".into(), "/run/host/usr/local/share/fonts".into()]
        } else {
            vec!["/usr/share/fonts".into(), "/usr/local/share/fonts".into()]
        };
        if let Some(home) = std::env::var_os("HOME") {
            let home = std::path::PathBuf::from(home);
            type1_roots.extend([home.join(".fonts"), home.join(".local/share/fonts")]);
        }
        load_type1_fonts(&mut db, &type1_roots);
        let mut bundled_families = Vec::new();
        for (_, bytes) in BUNDLED {
            let before: Vec<_> = db.faces().map(|f| f.id).collect();
            db.load_font_data(bytes.to_vec());
            for f in db.faces() {
                if !before.contains(&f.id) {
                    if let Some((name, _)) = f.families.first() {
                        if !bundled_families.contains(name) {
                            bundled_families.push(name.clone());
                        }
                    }
                }
            }
        }
        bundled_families.sort();
        let mut families: Vec<String> = db
            .faces()
            .filter_map(|f| f.families.first().map(|(n, _)| n.clone()))
            .collect();
        families.sort_by_key(|s| s.to_lowercase());
        families.dedup();
        Self { db, families, bundled_families, cache: Mutex::new(HashMap::new()), fallback_cache: Mutex::new(HashMap::new()), fallback_fonts: Mutex::new(HashMap::new()) }
    }

    /// Every family name available, sorted case-insensitively.
    pub fn families(&self) -> &[String] {
        &self.families
    }

    pub fn bundled_families(&self) -> &[String] {
        &self.bundled_families
    }

    /// Families whose name contains `query` (case-insensitive). Empty query returns all.
    pub fn search(&self, query: &str) -> Vec<&String> {
        let q = query.trim().to_lowercase();
        self.families.iter().filter(|f| q.is_empty() || f.to_lowercase().contains(&q)).collect()
    }

    /// Resolve a family (falling back to the default, then to any face).
    pub fn font(&self, family: &str, bold: bool) -> Arc<Font> {
        let key = (family.to_string(), bold);
        if let Some(f) = self.cache.lock().unwrap().get(&key).cloned().flatten() {
            return f;
        }
        let found = self
            .load(family, bold)
            .or_else(|| self.load(DEFAULT_FAMILY, bold))
            .or_else(|| {
                let id = self.db.faces().next()?.id;
                self.load_id(id)
            })
            .expect("no fonts available");
        self.cache.lock().unwrap().insert(key, Some(found.clone()));
        found
    }

    /// Prefer the selected face, then a system or bundled face with an outline for the character.
    pub fn glyph(&self, font: &Font, ch: char) -> Arc<GlyphShape> {
        let primary = font.glyph(ch);
        if primary.path.is_some() || ch.is_whitespace() || ch.is_control() {
            return primary;
        }
        if let Some(cached) = self.fallback_cache.lock().unwrap().get(&ch) {
            return cached.clone().unwrap_or(primary);
        }
        let mut fallback = None;
        for face in self.db.faces() {
            let supports = self.db.with_face_data(face.id, |bytes, index| {
                match ttf_parser::Face::parse(bytes, index) {
                    Ok(f) => f.glyph_index(ch).is_some(),
                    Err(_) => Font::new(Arc::new(bytes.to_vec()), index).is_some_and(|font| font.supports_text(&ch.to_string())),
                }
            }).unwrap_or(false);
            if supports {
                if let Some(shape) = self.load_id(face.id).map(|f| f.glyph(ch)).filter(|shape| shape.path.is_some()) {
                    fallback = Some(shape);
                    break;
                }
            }
        }
        self.fallback_cache.lock().unwrap().insert(ch, fallback.clone());
        fallback.unwrap_or(primary)
    }

    /// Choose one face for a complete text run, keeping combining sequences in the same font.
    pub fn font_for_text(&self, preferred: &Arc<Font>, text: &str) -> Option<Arc<Font>> {
        if preferred.supports_text(text) { return Some(preferred.clone()); }
        if let Some(cached) = self.fallback_fonts.lock().unwrap().get(text) { return cached.clone(); }
        let found = self.db.faces().find_map(|face| {
            let supports = self.db.with_face_data(face.id, |bytes, index| {
                match ttf_parser::Face::parse(bytes, index) {
                Ok(f) => {
                    text.chars().all(|ch| {
                        let selector = ('\u{fe00}'..='\u{fe0f}').contains(&ch) || ('\u{e0100}'..='\u{e01ef}').contains(&ch);
                        ch.is_whitespace() || ch.is_control() || selector
                            || unicode_general_category::get_general_category(ch) == unicode_general_category::GeneralCategory::Format
                            || f.glyph_index(ch).is_some()
                    })
                }
                Err(_) => Font::new(Arc::new(bytes.to_vec()), index).is_some_and(|font| font.supports_text(text)),
                }
            }).unwrap_or(false);
            supports.then(|| self.load_id(face.id)).flatten()
        });
        let mut cache = self.fallback_fonts.lock().unwrap();
        if cache.len() >= 256 { cache.clear(); }
        cache.insert(text.to_string(), found.clone());
        found
    }

    fn load(&self, family: &str, bold: bool) -> Option<Arc<Font>> {
        let q = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight: if bold { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL },
            ..Default::default()
        };
        let id = self.db.query(&q)?;
        self.load_id(id)
    }

    fn load_id(&self, id: fontdb::ID) -> Option<Arc<Font>> {
        let mut out = None;
        self.db.with_face_data(id, |data, index| {
            out = Font::new(Arc::new(data.to_vec()), index).map(Arc::new);
        });
        out
    }
}

/// True once the (slow) system font scan has finished.
pub fn library_ready() -> bool {
    LIBRARY.get().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_fonts_in_host_local_directory() {
        let root = std::env::temp_dir().join(format!("cadence-host-fonts-{}", std::process::id()));
        let fonts = root.join("usr/local/share/fonts");
        std::fs::create_dir_all(&fonts).unwrap();
        std::fs::write(fonts.join("Anton.ttf"), BUNDLED[0].1).unwrap();
        let mut db = fontdb::Database::new();
        load_host_fonts(&mut db, &root);
        assert!(db.faces().any(|face| face.families.iter().any(|(name, _)| name == "Anton")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn discovers_and_renders_type1_when_available() {
        let source = std::path::Path::new("/usr/share/fonts/X11/Type1/c0632bt_.pfb");
        let Ok(bytes) = std::fs::read(source) else { return };
        let root = std::env::temp_dir().join(format!("cadence-type1-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("fixture.pfb"), &bytes).unwrap();
        let mut db = fontdb::Database::new();
        load_type1_fonts(&mut db, &[root.clone()]);
        let id = db.query(&fontdb::Query { families: &[fontdb::Family::Name("Bitstream Charter")], ..Default::default() }).expect("Type 1 family must be discoverable");
        let font = db.with_face_data(id, |data, index| Font::new(Arc::new(data.to_vec()), index).unwrap()).unwrap();
        assert!(font.glyph('A').path.is_some());
        assert!(font.glyph('A').advance > 0.0);
        let shaped = font.shape(&[('A', 0), ('b', 1)]).unwrap();
        assert_eq!(shaped.len(), 2);
        assert!(shaped.iter().all(|g| g.glyph_id != 0 && g.shape.path.is_some()));
        let selected = library().font("Bitstream Charter", false);
        assert!(matches!(selected.shaping_font.as_ref().unwrap().kind(), harfrust::font::Kind::Type1(_)));
        let style = crate::style::Style { font_family: "Bitstream Charter".into(), ..Default::default() };
        let layout = crate::layout::Layout::build("Ab", &style, 640, 360);
        assert!(layout.glyphs.iter().all(|glyph| !glyph.missing && glyph.shape.path.is_some()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_character_uses_an_available_fallback_outline() {
        let font = Font::from_bytes(BUNDLED.iter().find(|(name, _)| *name == "BebasNeue-Regular").unwrap().1.to_vec()).unwrap();
        let character = 'Ж';
        assert!(font.glyph(character).path.is_none());
        let shape = library().glyph(&font, character);
        assert!(shape.path.is_some());
        assert!(shape.advance > 0.0);
    }

    #[test]
    fn shapes_devanagari_with_original_cluster_indices() {
        let font = Font::from_bytes(BUNDLED.iter().find(|(name, _)| *name == "Poppins-Regular").unwrap().1.to_vec()).unwrap();
        let face = ttf_parser::Face::parse(&font.data, font.index).unwrap();
        let consonant = face.glyph_index('क').expect("bundled font must contain Devanagari").0;
        let glyphs = font.shape(&[('क', 4), ('ि', 5)]).unwrap();
        assert!(!glyphs.is_empty());
        assert_ne!(glyphs[0].glyph_id, consonant, "the pre-base vowel must be shaped before the consonant");
        assert!(glyphs.iter().all(|glyph| glyph.cluster == 4));
        assert!(glyphs.iter().all(|glyph| glyph.glyph_id != 0));
    }

    #[test]
    fn complex_script_keeps_default_shaping_features() {
        let font = Font::from_bytes(BUNDLED.iter().find(|(name, _)| *name == "Poppins-Regular").unwrap().1.to_vec()).unwrap();
        let input: Vec<_> = "क्षि".chars().enumerate().map(|(i, c)| (c, i)).collect();
        let shaped = font.shape(&input).unwrap();
        let mut reference = harfrust::Buffer::new();
        for &(ch, index) in &input { reference.push(ch as u32, index as u32); }
        reference.guess_segment_properties();
        reference.set_direction(harfrust::Direction::LeftToRight);
        let face = font.shaping_font.as_ref().unwrap();
        harfrust::shape(&harfrust::ShaperFont::new(face), &mut reference, harfrust::ShapeOptions::new()).unwrap();
        assert_eq!(shaped.iter().map(|g| g.glyph_id as u32).collect::<Vec<_>>(), reference.glyph_infos().iter().map(|g| g.glyph_id).collect::<Vec<_>>());
        assert!(shaped.iter().all(|g| g.glyph_id != 0));
    }

    #[test]
    fn fallback_selects_a_single_face_for_a_complex_run() {
        let font = Font::from_bytes(BUNDLED.iter().find(|(name, _)| *name == "BebasNeue-Regular").unwrap().1.to_vec()).unwrap();
        assert!(!font.supports_text("कि"));
        let fallback = library().font_for_text(&font, "कि").unwrap();
        assert!(fallback.supports_text("कि"));
        assert!(fallback.shape(&[('क', 0), ('ि', 1)]).unwrap().iter().all(|g| g.glyph_id != 0));
    }
}
