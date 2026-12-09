use crate::color::{set_scheme, Scheme};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const NOW: u64 = 1_795_804_200;
pub const PREFIX: &str = "MIKE_";

#[derive(Clone, Debug, Default)]
pub struct Harness {
    pub state: String,
    pub size: Option<(u32, u32)>,
    pub scale: Option<f32>,
    pub cursor: Option<(f32, f32)>,
    pub still: bool,
    pub colors: Option<(u8, u8)>,
    pub scroll: Option<f32>,
    pub section: Option<usize>,
    pub shot: Option<PathBuf>,
    pub bench: Option<PathBuf>,
}

static HARNESS: OnceLock<Harness> = OnceLock::new();

pub fn variable(name: &str) -> Option<String> {
    std::env::var(format!("{PREFIX}{name}")).ok().map(|value| value.trim().to_string()).filter(|value| !value.is_empty())
}

pub fn number<T: std::str::FromStr>(name: &str) -> Option<T> {
    variable(name)?.parse().ok()
}

pub fn flag(name: &str) -> bool {
    variable(name).is_some_and(|value| value != "0")
}

pub fn pair<T: std::str::FromStr>(name: &str) -> Option<(T, T)> {
    let value = variable(name)?;
    let (first, second) = value.split_once(',')?;
    Some((first.trim().parse().ok()?, second.trim().parse().ok()?))
}

pub fn enable() -> &'static Harness {
    HARNESS.get_or_init(|| {
        let harness = Harness {
            state: variable("STATE").unwrap_or_default(),
            size: pair("SIZE"),
            scale: number("SCALE"),
            cursor: pair("CURSOR"),
            still: flag("STILL") || variable("SHOT").is_some(),
            colors: pair("COLORS"),
            scroll: number("SCROLL"),
            section: number("SECTION"),
            shot: variable("SHOT").map(PathBuf::from),
            bench: variable("BENCH").map(PathBuf::from),
        };
        crate::storage::seal();
        crate::motion::set_still(harness.still);
        if let Some((mode, tint)) = harness.colors {
            set_scheme(Scheme { mode: mode.min(2), tint: tint.min(crate::color::TINT_COUNT as u8 - 1) });
        }
        harness
    })
}

pub fn get() -> Option<&'static Harness> {
    HARNESS.get()
}

pub fn active() -> bool {
    HARNESS.get().is_some()
}

pub fn state() -> &'static str {
    HARNESS.get().map_or("", |harness| harness.state.as_str())
}

pub fn now() -> u64 {
    if active() {
        NOW
    } else {
        crate::storage::unix_seconds()
    }
}

pub fn gradient(seed: u64, side: u32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(side.max(1), side.max(1)).expect("a stand-in picture has a size");
    let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let channel = |shift: u32| 60 + ((mixed >> shift) & 0x7F) as u8;
    let from = tiny_skia::Color::from_rgba8(channel(0), channel(8), channel(16), 255);
    let to = tiny_skia::Color::from_rgba8(channel(24), channel(32), channel(40), 255);
    let side = side.max(1) as f32;
    crate::canvas::fill_rounded_gradient(&mut pixmap, 0.0, 0.0, side, side, 0.0, (0.0, 0.0), (side, side), &[(0.0, from), (1.0, to)]);
    pixmap
}

pub fn save_shot(path: &Path, width: u32, height: u32, pixels: &[u32]) -> bool {
    let bytes: Vec<u8> = pixels.iter().flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8, 255]).collect();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    crate::canvas::pixmap_from_rgba(width, height, bytes).is_some_and(|picture| picture.save_png(path).is_ok())
}
