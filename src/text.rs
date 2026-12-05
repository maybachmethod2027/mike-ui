use crate::canvas::*;
use crate::clip::active_clip;
use crate::color::*;
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, VariableFont};
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::path::PathBuf;
use std::sync::OnceLock;
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, Rect, SpreadMode, Transform};

#[derive(Default)]
struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517C_C1B7_2722_0A95);
    }

    fn write_u16(&mut self, value: u16) {
        self.write_u64(value as u64);
    }

    fn write_u8(&mut self, value: u8) {
        self.write_u64(value as u64);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    Regular,
    Bold,
    Mono,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

struct GlyphImage {
    left: i32,
    top: i32,
    width: usize,
    height: usize,
    coverage: Vec<u8>,
}

const GLYPH_CACHE_LIMIT: usize = 4096;
const COLOUR_CACHE_LIMIT: usize = 512;

struct EmojiFont {
    index: usize,
    face: ttf_parser::Face<'static>,
    ligatures: Vec<ttf_parser::gsub::LigatureSubstitution<'static>>,
    raster: bool,
}

impl EmojiFont {
    fn new(index: usize, bytes: &'static [u8]) -> Option<EmojiFont> {
        let face = ttf_parser::Face::parse(bytes, 0).ok()?;
        let mut ligatures = Vec::new();
        if let Some(gsub) = face.tables().gsub {
            for lookup in gsub.lookups {
                for subtable in lookup.subtables.into_iter::<ttf_parser::gsub::SubstitutionSubtable>() {
                    if let ttf_parser::gsub::SubstitutionSubtable::Ligature(ligature) = subtable {
                        ligatures.push(ligature);
                    }
                }
            }
        }
        let raster = face.tables().sbix.is_some() || face.tables().cbdt.is_some();
        Some(EmojiFont { index, face, ligatures, raster })
    }

    fn colour(&self, id: GlyphId) -> bool {
        self.raster || self.face.is_color_glyph(ttf_parser::GlyphId(id.0))
    }

    fn ligature(&self, glyphs: &[(usize, usize, GlyphId)]) -> Option<(GlyphId, usize)> {
        let first = ttf_parser::GlyphId(glyphs[0].2 .0);
        let mut best: Option<(GlyphId, usize)> = None;
        for table in &self.ligatures {
            let Some(set) = table.coverage.get(first).and_then(|index| table.ligature_sets.get(index)) else { continue };
            for ligature in set {
                let count = ligature.components.len() as usize + 1;
                if count > glyphs.len() || best.is_some_and(|(_, length)| length >= count) {
                    continue;
                }
                let matches = ligature
                    .components
                    .into_iter()
                    .zip(&glyphs[1..count])
                    .all(|(component, &(_, font, id))| font == self.index && component.0 == id.0);
                if matches {
                    best = Some((GlyphId(ligature.glyph.0), count));
                }
            }
        }
        best
    }
}

fn wants_emoji(c: char, next: Option<char>, in_run: bool) -> bool {
    let code = c as u32;
    (0x1F000..=0x1FAFF).contains(&code)
        || matches!(code, 0x231A..=0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x25FD..=0x25FE | 0x2614..=0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1 | 0x26AA..=0x26AB | 0x26BD..=0x26BE | 0x26C4..=0x26C5 | 0x26CE | 0x26D4 | 0x26EA | 0x26F2..=0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A..=0x270B | 0x2728 | 0x274C | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55)
        || next == Some('\u{FE0F}')
        || next == Some('\u{20E3}')
        || (in_run && (matches!(c, '\u{200D}' | '\u{FE0F}' | '\u{20E3}') || (0xE0020..=0xE007F).contains(&code)))
}

fn stand_in(c: char) -> Option<char> {
    Some(match c {
        '\u{1F979}' => '\u{1F97A}',
        '\u{1F972}' => '\u{1F605}',
        '\u{1FAE0}' => '\u{1F643}',
        '\u{1FAE2}' => '\u{1F92D}',
        '\u{1FAE3}' => '\u{1F648}',
        '\u{1FAE4}' => '\u{1F615}',
        '\u{1FAE5}' => '\u{1F636}',
        '\u{1FA77}' => '\u{1F497}',
        '\u{1FA75}' => '\u{1F499}',
        '\u{1FA76}' => '\u{1F90D}',
        '\u{1F90C}' => '\u{1F44C}',
        '\u{1F977}' => '\u{1F575}',
        '\u{1F978}' => '\u{1F60E}',
        '\u{1F9CB}' => '\u{1F964}',
        '\u{1FA84}' => '\u{2728}',
        '\u{1FAA9}' => '\u{1F52E}',
        '\u{1FAB6}' => '\u{1F54A}',
        '\u{1FABD}' => '\u{1F54A}',
        '\u{1FAC0}' => '\u{2764}',
        '\u{1FAC2}' => '\u{1F917}',
        '\u{1FAE1}' => '\u{1F642}',
        '\u{1FAE6}' => '\u{1F62C}',
        '\u{1FAE7}' => '\u{1F4A7}',
        '\u{1FAE8}' => '\u{1F635}',
        '\u{1FAE9}' => '\u{1F62A}',
        '\u{1FAF0}' => '\u{1F91E}',
        '\u{1FAF1}' => '\u{1F91A}',
        '\u{1FAF2}' => '\u{1F91A}',
        '\u{1FAF3}' => '\u{1F91A}',
        '\u{1FAF4}' => '\u{1F932}',
        '\u{1FAF5}' => '\u{1F449}',
        '\u{1FAF6}' => '\u{1F49E}',
        '\u{1FAF7}' => '\u{270B}',
        '\u{1FAF8}' => '\u{270B}',
        '\u{1FAAB}' => '\u{1F50B}',
        '\u{1FAB4}' => '\u{1F331}',
        '\u{1FAD6}' => '\u{2615}',
        _ => return None,
    })
}

fn invisible(c: char) -> bool {
    matches!(c as u32, 0x200B..=0x200F | 0x2060..=0x2064 | 0xFE00..=0xFE0F | 0xFEFF | 0xE0000..=0xE007F)
}

struct ColourPainter<'f> {
    face: &'f ttf_parser::Face<'static>,
    width: u32,
    height: u32,
    layers: Vec<Pixmap>,
    modes: Vec<tiny_skia::BlendMode>,
    clips: Vec<tiny_skia::Mask>,
    transforms: Vec<Transform>,
    path: Option<Path>,
}

struct OutlinePath(PathBuilder);

impl ttf_parser::OutlineBuilder for OutlinePath {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn colour_of(color: ttf_parser::RgbaColor) -> Color {
    Color::from_rgba8(color.red, color.green, color.blue, color.alpha)
}

fn spread_of(extend: ttf_parser::colr::GradientExtend) -> SpreadMode {
    match extend {
        ttf_parser::colr::GradientExtend::Pad => SpreadMode::Pad,
        ttf_parser::colr::GradientExtend::Repeat => SpreadMode::Repeat,
        ttf_parser::colr::GradientExtend::Reflect => SpreadMode::Reflect,
    }
}

fn stops_of(stops: impl Iterator<Item = ttf_parser::colr::ColorStop>) -> Vec<GradientStop> {
    let mut stops: Vec<_> = stops.collect();
    stops.sort_by(|a, b| a.stop_offset.total_cmp(&b.stop_offset));
    stops.iter().map(|stop| GradientStop::new(stop.stop_offset, colour_of(stop.color))).collect()
}

fn blend_of(mode: ttf_parser::colr::CompositeMode) -> tiny_skia::BlendMode {
    use tiny_skia::BlendMode as B;
    use ttf_parser::colr::CompositeMode as C;
    match mode {
        C::Clear => B::Clear,
        C::Source => B::Source,
        C::Destination => B::Destination,
        C::SourceOver => B::SourceOver,
        C::DestinationOver => B::DestinationOver,
        C::SourceIn => B::SourceIn,
        C::DestinationIn => B::DestinationIn,
        C::SourceOut => B::SourceOut,
        C::DestinationOut => B::DestinationOut,
        C::SourceAtop => B::SourceAtop,
        C::DestinationAtop => B::DestinationAtop,
        C::Xor => B::Xor,
        C::Plus => B::Plus,
        C::Screen => B::Screen,
        C::Overlay => B::Overlay,
        C::Darken => B::Darken,
        C::Lighten => B::Lighten,
        C::ColorDodge => B::ColorDodge,
        C::ColorBurn => B::ColorBurn,
        C::HardLight => B::HardLight,
        C::SoftLight => B::SoftLight,
        C::Difference => B::Difference,
        C::Exclusion => B::Exclusion,
        C::Multiply => B::Multiply,
        C::Hue => B::Hue,
        C::Saturation => B::Saturation,
        C::Color => B::Color,
        C::Luminosity => B::Luminosity,
    }
}

impl ColourPainter<'_> {
    fn transform(&self) -> Transform {
        *self.transforms.last().unwrap_or(&Transform::identity())
    }

    fn clip_to(&mut self, path: Option<Path>) {
        let transform = self.transform();
        let mask = match (path, self.clips.last()) {
            (Some(path), Some(previous)) => {
                let mut mask = previous.clone();
                mask.intersect_path(&path, FillRule::Winding, true, transform);
                Some(mask)
            }
            (Some(path), None) => tiny_skia::Mask::new(self.width, self.height).map(|mut mask| {
                mask.fill_path(&path, FillRule::Winding, true, transform);
                mask
            }),
            (None, _) => tiny_skia::Mask::new(self.width, self.height),
        };
        if let Some(mask) = mask {
            self.clips.push(mask);
        }
    }
}

impl<'a> ttf_parser::colr::Painter<'a> for ColourPainter<'_> {
    fn outline_glyph(&mut self, glyph_id: ttf_parser::GlyphId) {
        let mut builder = OutlinePath(PathBuilder::new());
        self.path = self.face.outline_glyph(glyph_id, &mut builder).and_then(|_| builder.0.finish());
    }

    fn paint(&mut self, paint: ttf_parser::colr::Paint<'a>) {
        let transform = self.transform();
        let shader = match paint {
            ttf_parser::colr::Paint::Solid(color) => Some(tiny_skia::Shader::SolidColor(colour_of(color))),
            ttf_parser::colr::Paint::LinearGradient(gradient) => LinearGradient::new(
                Point::from_xy(gradient.x0, gradient.y0),
                Point::from_xy(gradient.x1, gradient.y1),
                stops_of(gradient.stops(0, &[])),
                spread_of(gradient.extend),
                transform,
            ),
            ttf_parser::colr::Paint::RadialGradient(gradient) => tiny_skia::RadialGradient::new(
                Point::from_xy(gradient.x0, gradient.y0),
                Point::from_xy(gradient.x1, gradient.y1),
                gradient.r1,
                stops_of(gradient.stops(0, &[])),
                spread_of(gradient.extend),
                transform,
            ),
            ttf_parser::colr::Paint::SweepGradient(gradient) => {
                let stops: Vec<_> = gradient.stops(0, &[]).collect();
                stops.get(stops.len() / 2).map(|stop| tiny_skia::Shader::SolidColor(colour_of(stop.color)))
            }
        };
        let (Some(shader), Some(area)) = (shader, Rect::from_xywh(0.0, 0.0, self.width as f32, self.height as f32)) else { return };
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        let clip = self.clips.last();
        let Some(layer) = self.layers.last_mut() else { return };
        match &self.path {
            Some(path) => layer.fill_path(path, &paint, FillRule::Winding, transform, clip),
            None => layer.fill_rect(area, &paint, Transform::identity(), clip),
        }
    }

    fn push_clip(&mut self) {
        let path = self.path.take();
        self.clip_to(path);
    }

    fn push_clip_box(&mut self, clipbox: ttf_parser::colr::ClipBox) {
        let path = Rect::from_ltrb(clipbox.x_min, clipbox.y_min, clipbox.x_max, clipbox.y_max).map(PathBuilder::from_rect);
        self.clip_to(path);
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push_layer(&mut self, mode: ttf_parser::colr::CompositeMode) {
        if let Some(layer) = Pixmap::new(self.width, self.height) {
            self.layers.push(layer);
            self.modes.push(blend_of(mode));
        }
    }

    fn pop_layer(&mut self) {
        if self.layers.len() < 2 {
            return;
        }
        let (Some(layer), Some(mode)) = (self.layers.pop(), self.modes.pop()) else { return };
        if let Some(below) = self.layers.last_mut() {
            let paint = tiny_skia::PixmapPaint { blend_mode: mode, ..tiny_skia::PixmapPaint::default() };
            below.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::identity(), None);
        }
    }

    fn push_transform(&mut self, t: ttf_parser::Transform) {
        let next = self.transform().pre_concat(Transform::from_row(t.a, t.b, t.c, t.d, t.e, t.f));
        self.transforms.push(next);
    }

    fn pop_transform(&mut self) {
        if self.transforms.len() > 1 {
            self.transforms.pop();
        }
    }
}

struct ColourGlyph {
    left: i32,
    top: i32,
    image: Pixmap,
}

fn render_colour_glyph(face: &ttf_parser::Face<'static>, id: GlyphId, pixels_per_unit: f32) -> Option<ColourGlyph> {
    let glyph = ttf_parser::GlyphId(id.0);
    if !face.is_color_glyph(glyph) {
        return render_raster_glyph(face, glyph, pixels_per_unit);
    }
    let advance = face.glyph_hor_advance(glyph).unwrap_or(face.units_per_em()) as f32;
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (0.0f32, advance, face.descender() as f32, face.ascender() as f32);
    if let Some(bounds) = face.glyph_bounding_box(glyph) {
        x_min = x_min.min(bounds.x_min as f32);
        x_max = x_max.max(bounds.x_max as f32);
        y_min = y_min.min(bounds.y_min as f32);
        y_max = y_max.max(bounds.y_max as f32);
    }
    let left = (x_min * pixels_per_unit).floor() as i32 - 1;
    let top = (-y_max * pixels_per_unit).floor() as i32 - 1;
    let width = ((x_max * pixels_per_unit).ceil() as i32 + 1 - left).max(1) as u32;
    let height = ((-y_min * pixels_per_unit).ceil() as i32 + 1 - top).max(1) as u32;
    let base = Transform::from_row(pixels_per_unit, 0.0, 0.0, -pixels_per_unit, -left as f32, -top as f32);
    let mut painter = ColourPainter {
        face,
        width,
        height,
        layers: vec![Pixmap::new(width, height)?],
        modes: Vec::new(),
        clips: Vec::new(),
        transforms: vec![base],
        path: None,
    };
    face.paint_color_glyph(glyph, 0, ttf_parser::RgbaColor::new(255, 255, 255, 255), &mut painter)?;
    let image = painter.layers.into_iter().next()?;
    Some(ColourGlyph { left, top, image })
}

fn render_raster_glyph(face: &ttf_parser::Face<'static>, glyph: ttf_parser::GlyphId, pixels_per_unit: f32) -> Option<ColourGlyph> {
    let wanted = (face.units_per_em() as f32 * pixels_per_unit).clamp(1.0, u16::MAX as f32);
    let raster = face.glyph_raster_image(glyph, wanted.ceil() as u16)?;
    if raster.format != ttf_parser::RasterImageFormat::PNG || raster.pixels_per_em == 0 {
        return None;
    }
    let source = Pixmap::decode_png(raster.data).ok()?;
    let scale = wanted / raster.pixels_per_em as f32;
    let width = ((source.width() as f32 * scale).round() as u32).max(1);
    let height = ((source.height() as f32 * scale).round() as u32).max(1);
    let mut image = Pixmap::new(width, height)?;
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..tiny_skia::PixmapPaint::default() };
    let fit = Transform::from_scale(width as f32 / source.width() as f32, height as f32 / source.height() as f32);
    image.draw_pixmap(0, 0, source.as_ref(), &paint, fit, None);
    let left = (raster.x as f32 * scale).round() as i32;
    let top = (-(raster.y as f32 + source.height() as f32) * scale).round() as i32;
    Some(ColourGlyph { left, top, image })
}

struct LoadedFont {
    font: FontRef<'static>,
    em_to_line: f32,
    x_height: f32,
    cap_height: Option<f32>,
}

impl LoadedFont {
    fn from_font(font: FontRef<'static>) -> LoadedFont {
        let em_to_line = font.height_unscaled() / font.units_per_em().unwrap_or(1000.0);
        let x_id = font.glyph_id('x');
        let x_height = font.outline(x_id).map_or(0.0, |o| (o.bounds.max.y - o.bounds.min.y).abs() / font.height_unscaled());
        let h_id = font.glyph_id('H');
        let cap_height = font.outline(h_id).map(|o| (o.bounds.max.y - o.bounds.min.y).abs() / font.height_unscaled());
        LoadedFont { font, em_to_line, x_height, cap_height }
    }
}

enum FontSlot {
    Primary(Option<LoadedFont>),
    Lazy { folder: PathBuf, names: &'static [&'static str], loaded: OnceLock<Option<LoadedFont>> },
    Emoji { loaded: OnceLock<Option<LoadedFont>> },
}

pub struct TextRenderer {
    folder: PathBuf,
    slots: Vec<FontSlot>,
    regular_chain: Vec<usize>,
    bold_chain: Vec<usize>,
    mono_chain: Vec<usize>,
    ascii: [[Option<(usize, GlyphId)>; 95]; 3],
    cache: HashMap<(u8, u16, u16, u8), Option<GlyphImage>, BuildHasherDefault<FastHasher>>,
    emoji_index: usize,
    emoji_bytes: OnceLock<Option<&'static [u8]>>,
    emoji: OnceLock<Option<EmojiFont>>,
    colour_cache: HashMap<(u16, u16), Option<ColourGlyph>, BuildHasherDefault<FastHasher>>,
}

fn map_bytes(path: &std::path::Path) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    let map = unsafe { memmap2::Mmap::map(&file).ok()? };
    Some(&**Box::leak(Box::new(map)))
}

fn map_font(path: &std::path::Path, index: u32) -> Option<FontRef<'static>> {
    FontRef::try_from_slice_and_index(map_bytes(path)?, index).ok()
}

fn load_named(folder: &std::path::Path, names: &[&str]) -> Option<LoadedFont> {
    names.iter().find_map(|name| map_font(&folder.join(name), 0)).map(LoadedFont::from_font)
}

fn load_primary(folder: &std::path::Path, (names, weight): (&[&str], Option<f32>)) -> Option<LoadedFont> {
    let mut font = names.iter().find_map(|name| map_font(&folder.join(name), 0))?;
    if let Some(weight) = weight {
        font.set_variation(b"wght", weight);
    }
    Some(LoadedFont::from_font(font))
}

enum Glyphs<'r, 't> {
    Plain { renderer: &'r TextRenderer, chars: std::str::CharIndices<'t>, weight: Weight },
    Shaped(std::vec::IntoIter<(usize, usize, GlyphId)>),
}

impl Iterator for Glyphs<'_, '_> {
    type Item = (usize, usize, GlyphId);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Glyphs::Plain { renderer, chars, weight } => loop {
                let (i, c) = chars.next()?;
                if let Some((font, id)) = renderer.glyph_for(c, *weight) {
                    return Some((i + c.len_utf8(), font, id));
                }
            },
            Glyphs::Shaped(glyphs) => glyphs.next(),
        }
    }
}

#[cfg(not(target_os = "macos"))]
const PRIMARY_NAMES: [(&[&str], Option<f32>); 3] = [
    (&["SegUIVar.ttf", "segoeui.ttf", "arial.ttf"], None),
    (&["segoeuib.ttf", "seguisb.ttf", "arialbd.ttf"], None),
    (&["CascadiaMono.ttf", "consola.ttf", "cour.ttf"], None),
];

#[cfg(not(target_os = "macos"))]
const FALLBACK_NAMES: [&[&str]; 5] = [
    &["seguisym.ttf"],
    &["msyh.ttc", "msyh.ttf"],
    &["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"],
    &["malgun.ttf"],
    &["Nirmala.ttf", "Nirmala.ttc"],
];

#[cfg(not(target_os = "macos"))]
const EMOJI_NAME: &str = "seguiemj.ttf";

#[cfg(not(target_os = "macos"))]
fn font_folder() -> PathBuf {
    std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts")
}

#[cfg(target_os = "macos")]
const PRIMARY_NAMES: [(&[&str], Option<f32>); 3] = [
    (&["SFNS.ttf", "HelveticaNeue.ttc", "Supplemental/Arial.ttf"], Some(400.0)),
    (&["SFNS.ttf", "Supplemental/Arial Bold.ttf"], Some(700.0)),
    (&["SFNSMono.ttf", "Menlo.ttc", "Courier.ttc"], Some(400.0)),
];

#[cfg(target_os = "macos")]
const FALLBACK_NAMES: [&[&str]; 5] = [
    &["Apple Symbols.ttf"],
    &["Hiragino Sans GB.ttc", "STHeiti Medium.ttc"],
    &["ヒラギノ角ゴシック W3.ttc", "AquaKana.ttc"],
    &["AppleSDGothicNeo.ttc"],
    &["Kohinoor.ttc"],
];

#[cfg(target_os = "macos")]
const EMOJI_NAME: &str = "Apple Color Emoji.ttc";

#[cfg(target_os = "macos")]
fn font_folder() -> PathBuf {
    PathBuf::from("/System/Library/Fonts")
}

impl TextRenderer {
    pub fn new() -> TextRenderer {
        let folder = font_folder();
        let [regular, bold, mono] = PRIMARY_NAMES.map(|names| load_primary(&folder, names));
        let has_regular = regular.is_some();
        let has_bold = bold.is_some();
        let has_mono = mono.is_some();
        let mut slots = vec![FontSlot::Primary(regular), FontSlot::Primary(bold), FontSlot::Primary(mono)];
        let mut fallbacks = Vec::with_capacity(FALLBACK_NAMES.len() + 1);
        for names in FALLBACK_NAMES {
            let index = slots.len();
            slots.push(FontSlot::Lazy { folder: folder.clone(), names, loaded: OnceLock::new() });
            fallbacks.push(index);
        }
        let emoji_index = slots.len();
        slots.push(FontSlot::Emoji { loaded: OnceLock::new() });
        fallbacks.push(emoji_index);

        let chain = |primary: Option<usize>| primary.into_iter().chain(fallbacks.iter().copied()).collect::<Vec<_>>();
        let regular_primary = has_regular.then_some(0);
        let bold_primary = has_bold.then_some(1).or(regular_primary);
        let mono_primary = has_mono.then_some(2).or(regular_primary);
        let regular_chain = chain(regular_primary);
        let bold_chain = chain(bold_primary);
        let mono_chain = chain(mono_primary);

        let mut ascii = [[None; 95]; 3];
        for (weight_index, primary) in [regular_primary, bold_primary, mono_primary].into_iter().enumerate() {
            if let Some(index) = primary {
                if let FontSlot::Primary(Some(loaded)) = &slots[index] {
                    for code in 32u8..127 {
                        let id = loaded.font.glyph_id(code as char);
                        if id.0 != 0 {
                            ascii[weight_index][(code - 32) as usize] = Some((index, id));
                        }
                    }
                }
            }
        }

        TextRenderer {
            folder,
            slots,
            regular_chain,
            bold_chain,
            mono_chain,
            ascii,
            cache: HashMap::default(),
            emoji_index,
            emoji_bytes: OnceLock::new(),
            emoji: OnceLock::new(),
            colour_cache: HashMap::default(),
        }
    }

    pub fn trim_cache(&mut self) {
        self.colour_cache.clear();
        self.colour_cache.shrink_to_fit();
        if self.cache.len() > 1024 {
            self.cache.clear();
            self.cache.shrink_to_fit();
        }
    }

    fn emoji_raw_bytes_from(folder: &std::path::Path, cell: &OnceLock<Option<&'static [u8]>>) -> Option<&'static [u8]> {
        *cell.get_or_init(|| map_bytes(&folder.join(EMOJI_NAME)))
    }

    fn emoji_font(&self) -> Option<&EmojiFont> {
        Self::emoji_font_from(&self.folder, self.emoji_index, &self.emoji_bytes, &self.emoji)
    }

    fn emoji_font_from<'a>(
        folder: &std::path::Path,
        emoji_index: usize,
        emoji_bytes: &OnceLock<Option<&'static [u8]>>,
        emoji: &'a OnceLock<Option<EmojiFont>>,
    ) -> Option<&'a EmojiFont> {
        emoji
            .get_or_init(|| Self::emoji_raw_bytes_from(folder, emoji_bytes).and_then(|bytes| EmojiFont::new(emoji_index, bytes)))
            .as_ref()
    }

    fn slot(&self, index: usize) -> Option<&LoadedFont> {
        Self::slot_from(&self.slots, &self.folder, &self.emoji_bytes, index)
    }

    fn slot_from<'a>(
        slots: &'a [FontSlot],
        folder: &std::path::Path,
        emoji_bytes: &OnceLock<Option<&'static [u8]>>,
        index: usize,
    ) -> Option<&'a LoadedFont> {
        match slots.get(index)? {
            FontSlot::Primary(loaded) => loaded.as_ref(),
            FontSlot::Lazy { folder, names, loaded } => loaded.get_or_init(|| load_named(folder, names)).as_ref(),
            FontSlot::Emoji { loaded } => loaded
                .get_or_init(|| Self::emoji_raw_bytes_from(folder, emoji_bytes).and_then(|bytes| FontRef::try_from_slice(bytes).ok()).map(LoadedFont::from_font))
                .as_ref(),
        }
    }

    fn scale_loaded(loaded: &LoadedFont, size: f32) -> PxScale {
        PxScale::from(size * loaded.em_to_line)
    }

    fn draw_scale_loaded(loaded: &LoadedFont, size: f32) -> PxScale {
        let scale = Self::scale_loaded(loaded, size);
        let x_height = loaded.x_height * scale.y;
        if x_height < 3.0 || x_height > 40.0 {
            return scale;
        }
        let snapped = x_height.round().max(1.0);
        PxScale { x: scale.x, y: scale.y * snapped / x_height }
    }

    fn chain(&self, weight: Weight) -> &[usize] {
        match weight {
            Weight::Regular => &self.regular_chain,
            Weight::Bold => &self.bold_chain,
            Weight::Mono => &self.mono_chain,
        }
    }

    fn glyph_for(&self, c: char, weight: Weight) -> Option<(usize, GlyphId)> {
        let code = c as u32;
        if (32..127).contains(&code) {
            if let Some(entry) = self.ascii[weight as usize][(code - 32) as usize] {
                return Some(entry);
            }
        }
        if invisible(c) {
            return None;
        }
        let chain = self.chain(weight);
        for &index in chain {
            if let Some(loaded) = self.slot(index) {
                let id = loaded.font.glyph_id(c);
                if id.0 != 0 {
                    return Some((index, id));
                }
            }
        }
        if (0x1F000..=0x1FAFF).contains(&code) {
            return None;
        }
        chain.iter().find_map(|&index| self.slot(index).map(|loaded| (index, loaded.font.glyph_id(c))))
    }

    pub fn ascent(&self, size: f32, weight: Weight) -> f32 {
        self.chain(weight)
            .iter()
            .find_map(|&index| self.slot(index).map(|loaded| loaded.font.as_scaled(Self::scale_loaded(loaded, size)).ascent()))
            .unwrap_or(size)
    }

    pub fn top_for_middle(&self, middle: f32, size: f32, weight: Weight) -> f32 {
        let cap = self
            .glyph_for('H', weight)
            .and_then(|(font, _)| self.slot(font).and_then(|loaded| loaded.cap_height.map(|ratio| ratio * size * loaded.em_to_line)))
            .unwrap_or(size * 0.7);
        middle + cap / 2.0 - self.ascent(size, weight)
    }

    pub fn emoji_top_for_middle(&mut self, text: &str, middle: f32, size: f32) -> f32 {
        let Some(index) = self.emoji_font().map(|e| e.index) else { return middle - size * 0.62 };
        let Some((_, font, id)) = self.glyphs(text, Weight::Regular).find(|(_, font, _)| *font == index) else { return middle - size * 0.62 };
        let ascent = self.ascent(size, Weight::Regular);
        let Some(emoji) = Self::emoji_font_from(&self.folder, self.emoji_index, &self.emoji_bytes, &self.emoji) else { return middle - size * 0.62 };
        if !emoji.colour(id) {
            return middle - size * 0.62;
        }
        let Some(loaded) = Self::slot_from(&self.slots, &self.folder, &self.emoji_bytes, font) else { return middle - size * 0.62 };
        let scale = Self::scale_loaded(loaded, size);
        let size_key = (size * 4.0).round() as u16;
        let key = (id.0, size_key);
        let pixels_per_unit = scale.y / loaded.font.height_unscaled();
        let face = &emoji.face;
        if self.colour_cache.len() >= COLOUR_CACHE_LIMIT && !self.colour_cache.contains_key(&key) {
            self.colour_cache.clear();
        }
        let entry = self.colour_cache.entry(key).or_insert_with(|| render_colour_glyph(face, id, pixels_per_unit));
        match entry {
            Some(glyph) => middle - glyph.top as f32 - glyph.image.height() as f32 / 2.0 - ascent,
            None => middle - size * 0.62,
        }
    }

    fn glyphs<'r, 't>(&'r self, text: &'t str, weight: Weight) -> Glyphs<'r, 't> {
        if text.is_ascii() || !text.chars().any(|c| c as u32 >= 0x2000) {
            return Glyphs::Plain { renderer: self, chars: text.char_indices(), weight };
        }
        let Some(emoji) = self.emoji_font() else {
            return Glyphs::Plain { renderer: self, chars: text.char_indices(), weight };
        };
        let mut glyphs = Vec::new();
        let mut chars = text.char_indices().peekable();
        let mut in_run = false;
        while let Some((i, c)) = chars.next() {
            let end = i + c.len_utf8();
            let next = chars.peek().map(|&(_, next)| next);
            if wants_emoji(c, next, in_run) {
                if let Some(id) = emoji.face.glyph_index(c).or_else(|| stand_in(c).and_then(|near| emoji.face.glyph_index(near))) {
                    glyphs.push((end, emoji.index, GlyphId(id.0)));
                    in_run = true;
                    continue;
                }
            }
            in_run = false;
            if let Some((font, id)) = self.glyph_for(c, weight) {
                glyphs.push((end, font, id));
            }
        }
        let mut at = 0;
        let mut joins = 0;
        while at < glyphs.len() {
            if glyphs[at].1 == emoji.index && joins < 8 {
                if let Some((id, count)) = emoji.ligature(&glyphs[at..]) {
                    let end = glyphs[at + count - 1].0;
                    glyphs.splice(at..at + count, [(end, emoji.index, id)]);
                    joins += 1;
                    continue;
                }
            }
            at += 1;
            joins = 0;
        }
        if let Some(selector) = emoji.face.glyph_index('\u{FE0F}') {
            glyphs.retain(|&(_, font, id)| font != emoji.index || id.0 != selector.0);
        }
        Glyphs::Shaped(glyphs.into_iter())
    }

    pub fn measure(&self, text: &str, size: f32, weight: Weight) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut total = 0.0f32;
        let mut previous: Option<(usize, GlyphId)> = None;
        for (_, font, id) in self.glyphs(text, weight) {
            let Some(loaded) = self.slot(font) else { continue };
            let scaled = loaded.font.as_scaled(Self::scale_loaded(loaded, size));
            if let Some((_, before)) = previous.filter(|(f, _)| *f == font) {
                total += scaled.kern(before, id);
            }
            previous = Some((font, id));
            total += scaled.h_advance(id);
        }
        total
    }

    fn truncate(&self, text: &str, size: f32, weight: Weight, max_width: f32) -> String {
        let ellipsis = self.measure("\u{2026}", size, weight);
        let mut width = 0.0;
        let mut end = 0;
        for (after, font, id) in self.glyphs(text, weight) {
            let Some(loaded) = self.slot(font) else { continue };
            let advance = loaded.font.as_scaled(Self::scale_loaded(loaded, size)).h_advance(id);
            if width + advance + ellipsis > max_width {
                break;
            }
            width += advance;
            end = after;
        }
        format!("{}\u{2026}", text[..end].trim_end())
    }

    pub fn fit<'t>(&self, text: &'t str, size: f32, weight: Weight, max_width: f32) -> Cow<'t, str> {
        if self.measure(text, size, weight) <= max_width {
            return Cow::Borrowed(text);
        }
        Cow::Owned(self.truncate(text, size, weight, max_width))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn index_at(&self, text: &str, size: f32, weight: Weight, x: f32) -> usize {
        let mut pen = 0.0;
        let mut start = 0;
        for (after, font, id) in self.glyphs(text, weight) {
            let Some(loaded) = self.slot(font) else { continue };
            let advance = loaded.font.as_scaled(Self::scale_loaded(loaded, size)).h_advance(id);
            if x < pen + advance / 2.0 {
                return start;
            }
            pen += advance;
            start = after;
        }
        text.len()
    }

    pub fn draw_plain(&mut self, pixmap: &mut Pixmap, text: &str, x: f32, y: f32, size: f32, weight: Weight, color: Color) -> f32 {
        self.draw(pixmap, text, x, y, size, weight, color, f32::INFINITY, Align::Left)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        pixmap: &mut Pixmap,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        color: Color,
        max_width: f32,
        align: Align,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let unbounded_left = align == Align::Left && max_width >= 1_000_000.0;
        let mut owned: Option<String> = None;
        let measured = if unbounded_left {
            0.0
        } else {
            let raw = self.measure(text, size, weight);
            if raw <= max_width {
                raw
            } else {
                let truncated = self.truncate(text, size, weight, max_width);
                let width = self.measure(&truncated, size, weight);
                owned = Some(truncated);
                width
            }
        };
        let drawn = owned.as_deref().unwrap_or(text);
        let start = match align {
            Align::Left => x,
            Align::Center => x + (max_width - measured) / 2.0,
            Align::Right => x + max_width - measured,
        };
        let baseline = (y + self.ascent(size, weight)).round() as i32;
        let size_key = (size * 4.0).round() as u16;
        let mut pen = start;
        let mut previous: Option<(usize, GlyphId)> = None;
        let premultiplied = color.premultiply().to_color_u8();
        let (pw, ph) = (pixmap.width() as i32, pixmap.height() as i32);
        let bounds = match active_clip(pixmap) {
            Some(clip) => (clip.x0, clip.y0, clip.x1, clip.y1, clip.fade),
            None => (0, 0, pw, ph, 0),
        };
        let tables = gamma_tables();
        let source = [premultiplied.red() as u32, premultiplied.green() as u32, premultiplied.blue() as u32, premultiplied.alpha() as u32];
        let straight = |c: u32| if source[3] == 0 { 0 } else { tables.to_light[(c * 255 / source[3]).min(255) as usize] as u32 };
        let light_rgb = [straight(source[0]), straight(source[1]), straight(source[2])];
        let dark_ink = self::light() && source[0] + source[1] + source[2] < 3 * source[3] / 2;
        let style = CoverageStyle { source, light_rgb, dark_ink, bounds, tables };

        let mut shaped = match self.glyphs(drawn, weight) {
            Glyphs::Shaped(glyphs) => Some(glyphs),
            Glyphs::Plain { .. } => None,
        };
        let mut chars = drawn.chars();
        let slots = &self.slots;
        let folder = &self.folder;
        let emoji_bytes = &self.emoji_bytes;
        let emoji_slot = &self.emoji;
        let emoji_index = self.emoji_index;
        let ascii = &self.ascii;
        let chain = match weight {
            Weight::Regular => &self.regular_chain,
            Weight::Bold => &self.bold_chain,
            Weight::Mono => &self.mono_chain,
        };
        let cache = &mut self.cache;
        let colour_cache = &mut self.colour_cache;
        let mut current_font: Option<(usize, &LoadedFont, PxScale)> = None;
        loop {
            let (font, id) = match shaped.as_mut() {
                Some(glyphs) => match glyphs.next() {
                    Some((_, font, id)) => (font, id),
                    None => break,
                },
                None => {
                    let Some(c) = chars.next() else { break };
                    let code = c as u32;
                    let glyph = if (32..127).contains(&code) {
                        ascii[weight as usize][(code - 32) as usize]
                    } else {
                        None
                    };
                    let glyph = glyph.or_else(|| {
                        if invisible(c) {
                            return None;
                        }
                        for &index in chain {
                            if let Some(loaded) = Self::slot_from(slots, folder, emoji_bytes, index) {
                                let id = loaded.font.glyph_id(c);
                                if id.0 != 0 {
                                    return Some((index, id));
                                }
                            }
                        }
                        if (0x1F000..=0x1FAFF).contains(&code) {
                            return None;
                        }
                        chain.iter().find_map(|&index| Self::slot_from(slots, folder, emoji_bytes, index).map(|loaded| (index, loaded.font.glyph_id(c))))
                    });
                    let Some(glyph) = glyph else { continue };
                    glyph
                }
            };
            let (loaded, scale) = match current_font {
                Some((cached_font, loaded, scale)) if cached_font == font => (loaded, scale),
                _ => {
                    let Some(loaded) = Self::slot_from(slots, folder, emoji_bytes, font) else { continue };
                    let scale = Self::scale_loaded(loaded, size);
                    current_font = Some((font, loaded, scale));
                    (loaded, scale)
                }
            };
            let scaled = loaded.font.as_scaled(scale);
            let advance = scaled.h_advance(id);
            if let Some((_, previous_id)) = previous.filter(|(f, _)| *f == font) {
                pen += scaled.kern(previous_id, id);
            }
            previous = Some((font, id));
            if font == emoji_index {
                if let Some(emoji) = Self::emoji_font_from(folder, emoji_index, emoji_bytes, emoji_slot).filter(|e| e.colour(id)) {
                    let key = (id.0, size_key);
                    let pixels_per_unit = scale.y / loaded.font.height_unscaled();
                    let face = &emoji.face;
                    if colour_cache.len() >= COLOUR_CACHE_LIMIT && !colour_cache.contains_key(&key) {
                        colour_cache.clear();
                    }
                    let entry = colour_cache.entry(key).or_insert_with(|| render_colour_glyph(face, id, pixels_per_unit));
                    if let Some(glyph) = entry {
                        blend_pixmap(pixmap, &glyph.image, pen.round() as i32 + glyph.left, baseline + glyph.top, color.alpha());
                    }
                    pen += advance;
                    continue;
                }
            }
            let quarters = (pen * 4.0).round();
            let whole = (quarters / 4.0).floor();
            let quarter = (quarters - whole * 4.0) as u8;
            let key = (font as u8, id.0, size_key, quarter);
            if cache.len() >= GLYPH_CACHE_LIMIT && !cache.contains_key(&key) {
                cache.clear();
            }
            let entry = cache.entry(key).or_insert_with(|| {
                let glyph = id.with_scale_and_position(Self::draw_scale_loaded(loaded, size), ab_glyph::point(quarter as f32 / 4.0, 0.0));
                loaded.font.outline_glyph(glyph).map(|outlined| {
                    let bounds = outlined.px_bounds();
                    let (w, h) = (bounds.width() as usize, bounds.height() as usize);
                    let mut coverage = vec![0u8; w * h];
                    outlined.draw(|gx, gy, value| {
                        let index = gy as usize * w + gx as usize;
                        if index < coverage.len() {
                            coverage[index] = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    });
                    GlyphImage { left: bounds.min.x as i32, top: bounds.min.y as i32, width: w, height: h, coverage }
                })
            });
            if let Some(image) = entry {
                blend_coverage(pixmap, image, whole as i32 + image.left, baseline + image.top, &style);
            }
            pen += advance;
        }
        if unbounded_left { pen - start } else { measured }
    }
}

const TEXT_GAMMA: f32 = 1.8;

struct GammaTables {
    to_light: [u16; 256],
    to_value: [u8; 4096],
}

fn gamma_tables() -> &'static GammaTables {
    static TABLES: OnceLock<GammaTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut to_light = [0u16; 256];
        for (v, light) in to_light.iter_mut().enumerate() {
            *light = ((v as f32 / 255.0).powf(TEXT_GAMMA) * 4095.0).round() as u16;
        }
        let mut to_value = [0u8; 4096];
        for (l, value) in to_value.iter_mut().enumerate() {
            *value = ((l as f32 / 4095.0).powf(1.0 / TEXT_GAMMA) * 255.0).round() as u8;
        }
        GammaTables { to_light, to_value }
    })
}

struct CoverageStyle<'a> {
    source: [u32; 4],
    light_rgb: [u32; 3],
    dark_ink: bool,
    bounds: (i32, i32, i32, i32, i32),
    tables: &'a GammaTables,
}

fn blend_coverage(pixmap: &mut Pixmap, glyph: &GlyphImage, x: i32, y: i32, style: &CoverageStyle) {
    let (left, top, right, bottom, fade) = style.bounds;
    let gy0 = (top - y).max(0);
    let gy1 = (bottom - y).min(glyph.height as i32);
    let gx0 = (left - x).max(0);
    let gx1 = (right - x).min(glyph.width as i32);
    if gx0 >= gx1 || gy0 >= gy1 {
        return;
    }
    let pw = pixmap.width() as usize;
    let data = pixmap.data_mut();
    let source = style.source;
    let light = style.light_rgb;
    let dark_ink = style.dark_ink;
    let tables = style.tables;
    if fade == 0 {
        for gy in gy0..gy1 {
            let py = (y + gy) as usize;
            let row_cov = gy as usize * glyph.width;
            let row_dst = py * pw;
            for gx in gx0..gx1 {
                let coverage = glyph.coverage[row_cov + gx as usize] as u32;
                if coverage == 0 {
                    continue;
                }
                let i = (row_dst + (x + gx) as usize) * 4;
                let alpha = source[3] * coverage / 255;
                let keep = 255 - alpha;
                if data[i + 3] == 255 && !dark_ink {
                    for channel in 0..3 {
                        let under = tables.to_light[data[i + channel] as usize] as u32;
                        let mixed = (light[channel] * alpha + under * keep) / 255;
                        data[i + channel] = tables.to_value[mixed.min(4095) as usize];
                    }
                    continue;
                }
                for channel in 0..4 {
                    let src = source[channel] * coverage / 255;
                    data[i + channel] = (src + data[i + channel] as u32 * keep / 255).min(255) as u8;
                }
            }
        }
    } else {
        let fade_start = right - fade;
        let fade_u32 = fade as u32;
        for gy in gy0..gy1 {
            let py = (y + gy) as usize;
            let row_cov = gy as usize * glyph.width;
            let row_dst = py * pw;
            for gx in gx0..gx1 {
                let px = x + gx;
                let mut coverage = glyph.coverage[row_cov + gx as usize] as u32;
                if px >= fade_start {
                    coverage = coverage * (right - px) as u32 / fade_u32;
                }
                if coverage == 0 {
                    continue;
                }
                let i = (row_dst + px as usize) * 4;
                let alpha = source[3] * coverage / 255;
                let keep = 255 - alpha;
                if data[i + 3] == 255 && !dark_ink {
                    for channel in 0..3 {
                        let under = tables.to_light[data[i + channel] as usize] as u32;
                        let mixed = (light[channel] * alpha + under * keep) / 255;
                        data[i + channel] = tables.to_value[mixed.min(4095) as usize];
                    }
                    continue;
                }
                for channel in 0..4 {
                    let src = source[channel] * coverage / 255;
                    data[i + channel] = (src + data[i + channel] as u32 * keep / 255).min(255) as u8;
                }
            }
        }
    }
}
