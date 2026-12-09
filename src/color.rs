use tiny_skia::Color;

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Scheme {
    pub mode: u8,
    pub tint: u8,
}

pub const TINT_COUNT: usize = 10;

const TINTS: [[f32; 3]; TINT_COUNT] = [
    [0.0, 0.0, 0.0],
    [-0.35, -0.05, 0.6],
    [0.2, -0.35, 0.6],
    [0.55, -0.25, 0.05],
    [-0.3, 0.35, -0.05],
    [0.5, 0.15, -0.45],
    [0.6, -0.3, -0.3],
    [-0.4, 0.3, 0.25],
    [0.5, -0.25, 0.35],
    [-0.15, -0.03, 0.2],
];

thread_local! {
    static ACCENT: std::cell::Cell<[u8; 3]> = const { std::cell::Cell::new([88, 101, 242]) };
    static DARK_LIFT: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    static GLASS: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    static SCHEME: std::cell::Cell<Scheme> = const { std::cell::Cell::new(Scheme { mode: 0, tint: 0 }) };
}

pub fn set_scheme(scheme: Scheme) {
    SCHEME.with(|s| s.set(scheme));
}

pub fn scheme() -> Scheme {
    SCHEME.with(|s| s.get())
}

pub fn light() -> bool {
    scheme().mode == 1
}

pub fn ink(alpha: f32) -> Color {
    if light() {
        let t = TINTS[scheme().tint as usize % TINTS.len()];
        let lean = |c: usize| (22.0 + t[c] * 10.0).round() as u8;
        rgba(lean(0), lean(1), lean(2), alpha)
    } else {
        rgba(255, 255, 255, alpha)
    }
}

pub fn pure_white(alpha: f32) -> Color {
    rgba(255, 255, 255, alpha)
}

pub fn red(alpha: f32) -> Color {
    if light() {
        rgba(214, 28, 48, alpha)
    } else {
        rgba(255, 64, 82, alpha)
    }
}

pub fn gold(alpha: f32) -> Color {
    if light() {
        rgba(168, 118, 0, alpha)
    } else {
        rgba(255, 196, 44, alpha)
    }
}

pub fn green(alpha: f32) -> Color {
    if light() {
        rgba(22, 128, 60, alpha)
    } else {
        rgba(72, 200, 116, alpha)
    }
}

pub fn paper(alpha: f32) -> Color {
    if light() {
        rgba(255, 255, 255, alpha)
    } else {
        rgba(17, 17, 17, alpha)
    }
}

pub fn surface(level: u8, alpha: f32) -> Color {
    let Scheme { mode, tint } = scheme();
    let t = TINTS[tint as usize % TINTS.len()];
    let level = level as f32;
    let lift = DARK_LIFT.with(|l| l.get());
    let channel = |c: usize| match mode {
        1 => 255.0 - (level - 6.0).max(0.0) * 0.55 + (t[c] - 0.6).min(0.0) * 14.0,
        2 => level * 0.45 + t[c] * level * 0.3,
        _ => level + lift + t[c] * (level + lift) * 0.45,
    };
    let byte = |c: usize| channel(c).round().clamp(0.0, 255.0) as u8;
    rgba(byte(0), byte(1), byte(2), alpha)
}

pub fn shade(alpha: f32) -> Color {
    if light() {
        rgba(255, 255, 255, (alpha * 1.6).min(0.9))
    } else {
        rgba(0, 0, 0, alpha)
    }
}

pub fn set_accent(colour: [u8; 3]) {
    ACCENT.with(|a| a.set(colour));
}

pub fn accent(alpha: f32) -> Color {
    let [r, g, b] = ACCENT.with(|a| a.get());
    rgba(r, g, b, alpha)
}

pub fn on_accent(alpha: f32) -> Color {
    let [r, g, b] = ACCENT.with(|a| a.get());
    let luminance = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
    if luminance > 150.0 {
        rgba(17, 17, 17, alpha)
    } else {
        rgba(255, 255, 255, alpha)
    }
}

pub fn set_glass(alpha: f32) {
    GLASS.with(|g| g.set(alpha.clamp(0.0, 1.0)));
}

pub fn glass() -> f32 {
    GLASS.with(|g| g.get())
}

pub fn set_dark_lift(levels: f32) {
    DARK_LIFT.with(|l| l.set(levels));
}

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    let mut faded = color;
    faded.set_alpha(color.alpha() * alpha.clamp(0.0, 1.0));
    faded
}

pub fn amber(alpha: f32) -> Color {
    if light() {
        rgba(154, 98, 0, alpha)
    } else {
        rgba(255, 190, 92, alpha)
    }
}
