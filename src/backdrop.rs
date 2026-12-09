use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

const BLOBS: usize = 4;
const BUBBLES: usize = 8;
const CELL: u32 = 20;
const FINE_CELL: u32 = 8;
const PALETTE_CHANGE: Duration = Duration::from_millis(1500);
const MOTION_EASE: Duration = Duration::from_millis(1500);
const PATHS: [(f32, f32, f32); BLOBS] = [(0.21, 0.17, 0.0), (0.16, 0.23, 1.9), (0.25, 0.14, 3.7), (0.13, 0.19, 5.1)];
const BUBBLE_PATHS: [(f32, f32, f32, f32, f32); BUBBLES] = [
    (0.12, 0.020, 0.00, 0.31, 1.00),
    (0.30, 0.014, 0.55, 0.23, 0.70),
    (0.47, 0.024, 0.25, 0.27, 1.20),
    (0.63, 0.017, 0.80, 0.19, 0.85),
    (0.81, 0.022, 0.40, 0.35, 1.05),
    (0.93, 0.012, 0.10, 0.21, 0.60),
    (0.22, 0.026, 0.68, 0.29, 0.55),
    (0.72, 0.016, 0.92, 0.25, 0.75),
];
const DITHER: [[u32; 4]; 4] = [[8, 136, 40, 168], [200, 72, 232, 104], [56, 184, 24, 152], [248, 120, 216, 88]];
const WAVE_ROWS: usize = 5;

pub const STYLE_GRADIENT: u8 = 0;
pub const STYLE_BUBBLES: u8 = 1;
pub const STYLE_COVER: u8 = 2;
pub const STYLE_AURORA: u8 = 4;
pub const STYLE_DAYLIGHT: u8 = 5;
pub const STYLE_SILK: u8 = 6;
pub const STYLE_MIST: u8 = 8;
pub const STYLE_TIDE: u8 = 9;
pub const STYLE_RAYS: u8 = 10;

pub const STYLES: [(u8, &str); 9] = [
    (STYLE_GRADIENT, "Gradient"),
    (STYLE_AURORA, "Aurora"),
    (STYLE_SILK, "Silk"),
    (STYLE_MIST, "Mist"),
    (STYLE_TIDE, "Tide"),
    (STYLE_RAYS, "Rays"),
    (STYLE_BUBBLES, "Bubbles"),
    (STYLE_DAYLIGHT, "Daylight"),
    (STYLE_COVER, "Cover"),
];

pub const MODE_LIGHT: u8 = 1;
pub const MODE_BLACK: u8 = 2;

pub const DAY_STARTS: f32 = 8.0;
pub const DAY_ENDS: f32 = 20.0;

pub fn daytime(hour: f32) -> bool {
    (DAY_STARTS..DAY_ENDS).contains(&hour)
}

static FIXED_HOUR: std::sync::OnceLock<f32> = std::sync::OnceLock::new();

pub fn fix_hour(hour: f32) {
    let _ = FIXED_HOUR.set(hour);
}

pub fn local_hour() -> f32 {
    if let Some(&hour) = FIXED_HOUR.get() {
        return hour;
    }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(time: *mut [u16; 8]);
        }
        let mut time = [0u16; 8];
        unsafe { GetLocalTime(&mut time) };
        time[4] as f32 + time[5] as f32 / 60.0
    }
    #[cfg(not(windows))]
    12.0
}

fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0x27D4_EB2F;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

fn noise(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - left), ease(y - top));
    let at = |dx: i32, dy: i32| hash((left as i32 + dx) as u32, (top as i32 + dy) as u32);
    let (upper, lower) = (at(0, 0) + (at(1, 0) - at(0, 0)) * tx, at(0, 1) + (at(1, 1) - at(0, 1)) * tx);
    upper + (lower - upper) * ty
}

fn smooth_step(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    pub style: u8,
    pub speed: f32,
    pub intensity: f32,
    pub brightness: f32,
    pub scale: f32,
    pub mode: u8,
}

impl Default for Theme {
    fn default() -> Theme {
        Theme { style: STYLE_GRADIENT, speed: 1.0, intensity: 1.0, brightness: 1.0, scale: 1.0, mode: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Palette {
    base: [f32; 3],
    blobs: [[f32; 3]; BLOBS],
}

impl Palette {
    pub fn neutral() -> Palette {
        Palette { base: [10.0, 10.0, 14.0], blobs: [[46.0, 52.0, 92.0], [70.0, 44.0, 90.0], [30.0, 60.0, 84.0], [56.0, 40.0, 70.0]] }
    }

    pub fn new(base: [u8; 3], blobs: [[u8; 3]; 4]) -> Palette {
        let wide = |c: [u8; 3]| c.map(|v| v as f32);
        Palette { base: wide(base), blobs: blobs.map(wide) }
    }

    pub fn from_grid(grid: &Pixmap) -> Palette {
        let (w, h) = (grid.width(), grid.height());
        let data = grid.data();
        let average = |x0: u32, y0: u32, x1: u32, y1: u32| {
            let mut sum = [0.0f32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += data[i + c] as f32;
                    }
                }
            }
            let count = ((x1 - x0) * (y1 - y0)).max(1) as f32;
            sum.map(|v| v / count)
        };
        let (mx, my) = (w / 2, h / 2);
        let quadrants = [average(0, 0, mx, my), average(mx, 0, w, my), average(0, my, mx, h), average(mx, my, w, h)];
        let all = average(0, 0, w, h);
        Palette { base: all.map(|v| v * 0.22), blobs: quadrants.map(|c| saturate(c, 1.3)) }
    }

    fn mix(&self, other: &Palette, t: f32) -> Palette {
        Palette { base: lerp(self.base, other.base, t), blobs: [0, 1, 2, 3].map(|i| lerp(self.blobs[i], other.blobs[i], t)) }
    }

    fn average(&self) -> [f32; 3] {
        let mut sum = [0.0f32; 3];
        for blob in &self.blobs {
            for c in 0..3 {
                sum[c] += blob[c] / BLOBS as f32;
            }
        }
        sum
    }
}

fn saturate(color: [f32; 3], amount: f32) -> [f32; 3] {
    let gray = 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2];
    color.map(|c| (gray + (c - gray) * amount).clamp(0.0, 255.0))
}

struct CoverGrid {
    size: usize,
    colors: Vec<[f32; 3]>,
}

impl CoverGrid {
    fn from_pixmap(grid: &Pixmap) -> CoverGrid {
        let size = grid.width().min(grid.height()).max(1) as usize;
        let data = grid.data();
        let w = grid.width() as usize;
        let colors = (0..size * size)
            .map(|i| {
                let p = ((i / size) * w + i % size) * 4;
                [data[p] as f32, data[p + 1] as f32, data[p + 2] as f32]
            })
            .collect();
        CoverGrid { size, colors }
    }

    fn sample(&self, u: f32, v: f32) -> [f32; 3] {
        let n = self.size;
        let fx = (u.clamp(0.0, 1.0) * (n - 1) as f32).min((n - 1) as f32);
        let fy = (v.clamp(0.0, 1.0) * (n - 1) as f32).min((n - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(n - 1), (y0 + 1).min(n - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: usize, y: usize| self.colors[y * n + x];
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        [0, 1, 2].map(|k| {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bottom = c[k] + (d[k] - c[k]) * tx;
            top + (bottom - top) * ty
        })
    }
}

struct Scene {
    palette: Palette,
    blend: f32,
    time: f32,
    theme: Theme,
    aspect: f32,
    centers: [(f32, f32); BLOBS],
    inverse: f32,
    bubbles: [(f32, f32, f32); BUBBLES],
    cover_inverse_zoom: f32,
    cover_pan: (f32, f32),
    cover_fallback: [f32; 3],
    day_is_day: bool,
    day_top: [f32; 3],
    day_horizon: [f32; 3],
    day_glow: [f32; 3],
    day_center: (f32, f32),
    day_inverse_radius: f32,
    rays_zoom: f32,
    rays_lamp: (f32, f32),
}

pub struct Backdrop {
    from: Palette,
    to: Palette,
    cover_from: Option<CoverGrid>,
    cover_to: Option<CoverGrid>,
    changed_at: Instant,
    theme: Theme,
    clock: f32,
    last_tick: Instant,
    motion: f32,
    motion_goal: f32,
    width: usize,
    height: usize,
    grid_width: usize,
    grid_height: usize,
    cell: u32,
    columns: Vec<(u32, u32)>,
    rows: Vec<(u32, u32)>,
    widened: Vec<[u16; 4]>,
    grid: Vec<[u32; 3]>,
    vignette: Vec<f32>,
    revision: u64,
    hour: f32,
}

impl Default for Backdrop {
    fn default() -> Backdrop {
        Backdrop::new()
    }
}

impl Backdrop {
    pub fn new() -> Backdrop {
        let now = Instant::now();
        Backdrop {
            from: Palette::neutral(),
            to: Palette::neutral(),
            cover_from: None,
            cover_to: None,
            changed_at: now - PALETTE_CHANGE,
            theme: Theme::default(),
            clock: 0.0,
            last_tick: now,
            motion: 0.0,
            motion_goal: 0.0,
            width: 0,
            height: 0,
            grid_width: 0,
            grid_height: 0,
            cell: CELL,
            columns: Vec::new(),
            rows: Vec::new(),
            widened: Vec::new(),
            grid: Vec::new(),
            vignette: Vec::new(),
            revision: 0,
            hour: 12.0,
        }
    }

    pub fn release_buffers(&mut self) {
        self.width = 0;
        self.height = 0;
        self.grid_width = 0;
        self.grid_height = 0;
        self.columns = Vec::new();
        self.rows = Vec::new();
        self.widened = Vec::new();
        self.grid = Vec::new();
        self.vignette = Vec::new();
    }

    pub fn set_palette(&mut self, palette: Palette) {
        if palette == self.to {
            return;
        }
        let now = Instant::now();
        self.from = self.palette_at(now);
        self.to = palette;
        self.changed_at = now;
        self.revision += 1;
    }

    pub fn set_palette_now(&mut self, palette: Palette) {
        self.from = palette;
        self.to = palette;
        self.changed_at = Instant::now() - PALETTE_CHANGE;
        self.revision += 1;
    }

    pub fn set_cover(&mut self, grid: Option<&Pixmap>) {
        self.cover_from = self.cover_to.take();
        self.cover_to = grid.map(CoverGrid::from_pixmap);
        self.revision += 1;
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn theme(&self) -> Theme {
        self.theme
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.advance(Instant::now());
        self.revision += (theme != self.theme) as u64;
        self.theme = theme;
    }

    pub fn set_hour(&mut self, hour: f32) {
        let hour = hour.rem_euclid(24.0);
        self.revision += (daytime(hour) != daytime(self.hour)) as u64;
        self.hour = hour;
    }

    pub fn set_clock(&mut self, seconds: f32) {
        self.clock = seconds;
        self.last_tick = Instant::now();
    }

    pub fn set_moving(&mut self, moving: bool) {
        let goal = if moving { 1.0 } else { 0.0 };
        if goal == self.motion_goal {
            return;
        }
        self.advance(Instant::now());
        self.motion_goal = goal;
    }

    pub fn set_moving_now(&mut self, moving: bool) {
        self.advance(Instant::now());
        self.motion_goal = if moving { 1.0 } else { 0.0 };
        self.motion = self.motion_goal;
    }

    pub fn moving(&self) -> bool {
        self.motion_goal > 0.0
    }

    pub fn easing(&self) -> bool {
        self.motion != self.motion_goal
    }

    pub fn changing(&self) -> bool {
        self.changed_at.elapsed() < PALETTE_CHANGE
    }

    pub fn active(&self) -> bool {
        self.moving() || self.easing() || self.changing()
    }

    fn advance(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.last_tick).as_secs_f32();
        let before = self.motion;
        let step = elapsed / MOTION_EASE.as_secs_f32();
        self.motion = if self.motion_goal > before { (before + step).min(self.motion_goal) } else { (before - step).max(self.motion_goal) };
        let rate = (smooth_step(before) + smooth_step(self.motion)) / 2.0;
        if rate > 0.0 {
            self.clock += elapsed * self.theme.speed.max(0.0) * rate;
        }
        self.last_tick = now;
    }

    fn blend_at(&self, now: Instant) -> f32 {
        smooth_step(now.saturating_duration_since(self.changed_at).as_secs_f32() / PALETTE_CHANGE.as_secs_f32())
    }

    fn palette_at(&self, now: Instant) -> Palette {
        self.from.mix(&self.to, self.blend_at(now))
    }

    fn resize(&mut self, width: usize, height: usize) {
        let cell = if self.theme.style == STYLE_BUBBLES { FINE_CELL } else { CELL };
        if width == self.width && height == self.height && cell == self.cell {
            return;
        }
        self.width = width;
        self.height = height;
        self.cell = cell;
        self.grid_width = (width as u32 / cell).max(4) as usize + 1;
        self.grid_height = (height as u32 / cell).max(4) as usize + 1;
        let mapping = |count: usize, cells: usize| -> Vec<(u32, u32)> {
            (0..count)
                .map(|i| {
                    let position = ((i as f32 + 0.5) / count as f32 * (cells - 1) as f32).clamp(0.0, (cells - 1) as f32);
                    let first = (position as u32).min(cells as u32 - 2);
                    (first, ((position - first as f32) * 256.0) as u32)
                })
                .collect()
        };
        self.columns = mapping(width, self.grid_width);
        self.rows = mapping(height, self.grid_height);
        self.widened = vec![[0; 4]; self.grid_height * width];
        let mut vignette = Vec::with_capacity(self.grid_width * self.grid_height);
        for gy in 0..self.grid_height {
            let v = gy as f32 / (self.grid_height - 1) as f32;
            let dv = (v - 0.4) * (v - 0.4);
            let v_term = 1.0 - 0.40 * v * v;
            for gx in 0..self.grid_width {
                let u = gx as f32 / (self.grid_width - 1) as f32;
                let edge = ((u - 0.45) * (u - 0.45) + dv).sqrt();
                vignette.push(v_term * (1.0 - 0.25 * (edge * 1.3).min(1.0)));
            }
        }
        self.vignette = vignette;
    }

    fn gradient_color(&self, palette: &Palette, centers: &[(f32, f32); BLOBS], inverse: f32, px: f32, py: f32) -> [f32; 3] {
        let mut color = palette.base.map(|c| c * 0.3);
        let mut total = 0.3;
        for (blob, &(cx, cy)) in centers.iter().enumerate() {
            let d = (px - cx) * (px - cx) + (py - cy) * (py - cy);
            let weight = (-d * inverse * 1.4).exp() * 1.3;
            for c in 0..3 {
                color[c] += palette.blobs[blob][c] * weight;
            }
            total += weight;
        }
        color.map(|c| c / total)
    }

    fn bubbles_color(&self, palette: &Palette, bubbles: &[(f32, f32, f32); BUBBLES], px: f32, py: f32) -> [f32; 3] {
        let top = palette.blobs[0];
        let bottom = palette.blobs[3];
        let mut color = [0, 1, 2].map(|c| palette.base[c] * 0.6 + (top[c] + (bottom[c] - top[c]) * py) * 0.22);
        for (i, &(cx, cy, radius)) in bubbles.iter().enumerate() {
            let d = ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt() / radius;
            if d >= 1.0 {
                continue;
            }
            let edge = ((1.0 - d) / 0.35).min(1.0);
            let alpha = edge * edge * (3.0 - 2.0 * edge) * 0.85;
            let tint = palette.blobs[i % BLOBS];
            for c in 0..3 {
                color[c] += (tint[c] - color[c]) * alpha;
            }
        }
        color
    }

    fn cover_color(&self, scene: &Scene, u: f32, v: f32) -> [f32; 3] {
        let su = 0.5 + (u - 0.5) * scene.cover_inverse_zoom + scene.cover_pan.0;
        let sv = 0.5 + (v - 0.5) * scene.cover_inverse_zoom + scene.cover_pan.1;
        let fallback = scene.cover_fallback;
        let sample = |grid: &Option<CoverGrid>| grid.as_ref().map_or(fallback, |g| g.sample(su, sv));
        let (a, b) = (sample(&self.cover_from), sample(&self.cover_to));
        [0, 1, 2].map(|c| (a[c] + (b[c] - a[c]) * scene.blend) * 0.62)
    }

    fn aurora_color(&self, palette: &Palette, theme: &Theme, time: f32, u: f32, v: f32) -> [f32; 3] {
        let mut color = palette.base.map(|c| c * 0.8);
        let width = 0.075 * theme.scale.max(0.2);
        for (band, blob) in palette.blobs.iter().enumerate() {
            let b = band as f32;
            let centre = 0.22 + 0.17 * b + 0.06 * (u * (3.0 + b) + time * (0.21 + 0.05 * b) + b * 1.9).sin() + 0.03 * (u * 7.0 - time * 0.13 + b).sin();
            let d = (v - centre) / width;
            let glow = (-d * d).exp() * (0.55 + 0.45 * (u * 5.0 + time * 0.17 + b * 2.3).sin().abs());
            for c in 0..3 {
                color[c] += blob[c] * glow * 1.1;
            }
        }
        color
    }

    fn silk_color(&self, palette: &Palette, theme: &Theme, time: f32, px: f32, py: f32) -> [f32; 3] {
        let zoom = 1.0 / theme.scale.max(0.2);
        let (x, y) = (px * zoom, py * zoom);
        let across = x * 0.55 + y + 0.20 * (x * 2.1 + time * 0.10).sin() + 0.11 * (y * 3.3 - x * 1.4 - time * 0.07 + 1.3).sin();
        let phase = across * 8.6 + 0.9 * (x * 1.3 - y * 0.9 + time * 0.06).sin();
        let fold = (0.5 + 0.37 * phase.sin() + 0.13 * (phase * 2.3 + 1.1).sin()).clamp(0.0, 1.0);
        let along = 0.5 + 0.5 * (x * 1.1 - y * 1.6 + time * 0.05).sin();
        let side = fold * fold * (3.0 - 2.0 * fold);
        let shade = 0.44 + 0.40 * side;
        let sheen = side.powi(3) * 0.10;
        [0, 1, 2].map(|c| {
            let first = palette.blobs[0][c] + (palette.blobs[1][c] - palette.blobs[0][c]) * along;
            let second = palette.blobs[2][c] + (palette.blobs[3][c] - palette.blobs[2][c]) * along;
            let cloth = (first + (second - first) * side) * shade;
            cloth + (255.0 - cloth) * sheen
        })
    }

    fn daylight_color(&self, scene: &Scene, px: f32, py: f32) -> [f32; 3] {
        let day = scene.day_is_day;
        let palette = &scene.palette;
        let mut color = lerp(scene.day_top, scene.day_horizon, py * py * (1.6 - 0.6 * py));
        let wisp = 0.5 + 0.5 * (px * 2.6 + scene.time * 0.05 + 1.4 * (py * 3.7 - scene.time * 0.03).sin()).sin();
        let wisp = wisp * wisp * (0.35 + 0.65 * py);
        let tint = lerp(palette.blobs[0], palette.blobs[3], px / scene.aspect);
        color = if day { lerp(color, lerp(tint, [255.0; 3], 0.55), 0.30 * wisp) } else { lerp(color, tint, 0.22 * wisp) };
        let (cx, cy) = scene.day_center;
        let d = ((px - cx) * (px - cx) + (py - cy) * (py - cy)) * scene.day_inverse_radius;
        let light = (-d).exp() * if day { 0.78 } else { 0.34 } + (-d * 9.0).exp() * if day { 0.2 } else { 0.4 };
        lerp(color, scene.day_glow, light.min(1.0))
    }

    fn mist_color(&self, palette: &Palette, theme: &Theme, time: f32, px: f32, py: f32) -> [f32; 3] {
        let zoom = 1.0 / theme.scale.max(0.2);
        let (x, y) = (px * zoom, py * zoom);
        let far = noise(x * 0.8 + time * 0.021, y * 1.5 + 7.0 + time * 0.004);
        let near = noise(x * 1.3 - time * 0.034 + far * 0.7, y * 2.3 + 40.0 - time * 0.007);
        let wisps = noise(x * 2.6 + time * 0.05 + near * 0.6, y * 4.4 + 90.0);
        let density = smooth_step((far * 0.55 + near * 0.50 + wisps * 0.16 - 0.30) / 0.62);
        let tint = lerp(lerp(palette.blobs[0], palette.blobs[1], smooth_step(px / 1.6)), palette.blobs[2], 0.45 * py);
        let ground = [0, 1, 2].map(|c| palette.base[c] * 0.75 + tint[c] * 0.20);
        let lit = 0.74 + 0.26 * (1.0 - py);
        [0, 1, 2].map(|c| {
            let fog = (tint[c] * 0.80 + 30.0) * lit;
            ground[c] + (fog - ground[c]) * density * 0.80
        })
    }

    fn rays_color(&self, scene: &Scene, px: f32, py: f32) -> [f32; 3] {
        let palette = &scene.palette;
        let zoom = scene.rays_zoom;
        let (lamp_x, lamp_y) = scene.rays_lamp;
        let (dx, dy) = (px - lamp_x, py - lamp_y);
        let (angle, distance) = (dx.atan2(dy), (dx * dx + dy * dy).sqrt());
        let wide = noise(angle * 4.2 * zoom + scene.time * 0.012 + 20.0, 3.0);
        let narrow = noise(angle * 9.0 * zoom - scene.time * 0.019 + 50.0, 11.0);
        let shaft = smooth_step((wide * 0.68 + narrow * 0.32 - 0.30) / 0.50);
        let reach = (-(distance - 0.45).max(0.0) * 1.05).exp() * (-angle * angle * 0.55).exp();
        let glow = (-distance * distance * 2.4).exp();
        let tint = lerp(palette.blobs[0], palette.blobs[1], smooth_step(0.5 + angle * 0.55));
        let haze = lerp(palette.blobs[2], palette.blobs[3], py);
        [0, 1, 2].map(|c| {
            let ground = palette.base[c] * 0.78 + haze[c] * 0.16;
            let light = tint[c] * 0.82 + 38.0;
            ground + light * (shaft * reach * 0.62 + glow * 0.50)
        })
    }

    fn scene(&self, palette: Palette, blend: f32, theme: Theme, aspect: f32) -> Scene {
        let time = self.clock;
        let centers: [(f32, f32); BLOBS] = PATHS.map(|(sx, sy, phase)| (aspect * (0.5 + 0.42 * (time * sx + phase).sin()), 0.5 + 0.40 * (time * sy + phase * 1.7).cos()));
        let radius = 0.55f32.max(aspect * 0.32) * theme.scale.max(0.2);
        let bubbles: [(f32, f32, f32); BUBBLES] = BUBBLE_PATHS.map(|(home, rise, offset, sway, size)| {
            let r = 0.15 * size * theme.scale.max(0.2);
            let travel = 1.0 + 4.0 * r;
            let progress = (offset + time * rise).fract();
            let cy = 1.0 + 2.0 * r - progress * travel;
            let cx = aspect * home + 0.06 * (time * sway + offset * 6.0).sin();
            (cx, cy, r)
        });
        let cover_zoom = 1.15 * theme.scale.max(0.3) + 0.06 * (time * 0.05).sin();
        let cover_pan = (0.08 * (time * 0.031).sin(), 0.08 * (time * 0.023).cos());
        let day_is_day = daytime(self.hour);
        let through = if day_is_day { (self.hour - DAY_STARTS) / (DAY_ENDS - DAY_STARTS) } else { (self.hour - DAY_ENDS).rem_euclid(24.0) / (24.0 - DAY_ENDS + DAY_STARTS) };
        let high = (through * std::f32::consts::PI).sin();
        let (day_top, day_horizon, day_glow) = if day_is_day {
            let low_horizon = lerp([255.0, 214.0, 178.0], [255.0, 186.0, 158.0], through);
            (lerp([150.0, 170.0, 226.0], [92.0, 158.0, 240.0], high), lerp(low_horizon, [206.0, 230.0, 255.0], high), lerp([255.0, 226.0, 180.0], [255.0, 250.0, 232.0], high))
        } else {
            let low_horizon = lerp([104.0, 58.0, 82.0], [84.0, 66.0, 98.0], through);
            (lerp([36.0, 38.0, 82.0], [9.0, 13.0, 32.0], high), lerp(low_horizon, [24.0, 36.0, 74.0], high), [150.0, 172.0, 226.0])
        };
        let day_radius = (if day_is_day { 0.34 } else { 0.20 }) * theme.scale.max(0.2);
        Scene {
            palette,
            blend,
            time,
            theme,
            aspect,
            centers,
            inverse: 1.0 / (radius * radius),
            bubbles,
            cover_inverse_zoom: 1.0 / cover_zoom,
            cover_pan,
            cover_fallback: palette.average(),
            day_is_day,
            day_top,
            day_horizon,
            day_glow,
            day_center: (aspect * (0.14 + 0.72 * through), 0.74 - 0.56 * high),
            day_inverse_radius: 1.0 / (day_radius * day_radius),
            rays_zoom: 1.0 / theme.scale.max(0.2),
            rays_lamp: (aspect * (0.34 + 0.05 * (time * 0.023).sin()), -0.45),
        }
    }

    fn finish_cell(color: [f32; 3], theme: &Theme, vignette: f32) -> [f32; 3] {
        let color = saturate(color, theme.intensity.max(0.0));
        let brightness = theme.brightness.max(0.0);
        let color = match theme.mode {
            MODE_LIGHT if theme.style == STYLE_DAYLIGHT => color.map(|c| c * brightness * (0.95 + 0.05 * vignette)),
            MODE_LIGHT => color.map(|c| {
                let lit = (c * 1.5 * brightness).min(255.0);
                (255.0 - (255.0 - lit) * 0.24) * (0.94 + 0.06 * vignette)
            }),
            MODE_BLACK => color.map(|c| c * vignette * brightness * 0.5),
            _ => color.map(|c| c * vignette * brightness),
        };
        color.map(|c| c.clamp(0.0, 255.0))
    }

    fn cell_color(&self, scene: &Scene, u: f32, v: f32, vignette: f32) -> [f32; 3] {
        let Scene { palette, theme, .. } = scene;
        let (time, aspect) = (scene.time, scene.aspect);
        let (px, py) = (u * aspect, v);
        let color = match theme.style {
            STYLE_BUBBLES => self.bubbles_color(palette, &scene.bubbles, px, py),
            STYLE_COVER => self.cover_color(scene, u, v),
            STYLE_AURORA => self.aurora_color(palette, theme, time, u, v),
            STYLE_SILK => self.silk_color(palette, theme, time, px, py),
            STYLE_DAYLIGHT => self.daylight_color(scene, px, py),
            STYLE_MIST => self.mist_color(palette, theme, time, px, py),
            STYLE_TIDE => self.tide_color(palette, theme, time, px, py),
            STYLE_RAYS => self.rays_color(scene, px, py),
            _ => self.gradient_color(palette, &scene.centers, scene.inverse, px, py),
        };
        Self::finish_cell(color, theme, vignette)
    }

    fn tide_color(&self, palette: &Palette, theme: &Theme, time: f32, px: f32, py: f32) -> [f32; 3] {
        let scale = theme.scale.max(0.2);
        let glow = (-(py - 0.24) * (py - 0.24) * 22.0).exp();
        let sky = lerp(palette.blobs[1], palette.blobs[0], 0.5 + 0.5 * (px * 1.3 + time * 0.03).sin());
        let mut color = [0, 1, 2].map(|c| palette.base[c] * 0.9 + sky[c] * (0.10 + 0.56 * glow));
        let far_water = lerp(palette.blobs[1], palette.blobs[2], 0.6);
        for row in 0..WAVE_ROWS {
            let r = row as f32;
            let near = r / (WAVE_ROWS - 1) as f32;
            let length = (0.55 + 0.60 * near) * scale;
            let swell = 0.012 + 0.022 * near;
            let pace = 0.16 + 0.20 * near;
            let along = px / length;
            let line = 0.27 + 0.15 * r + swell * (along * 6.3 + time * pace + r * 1.7).sin() + swell * 0.4 * (along * 11.9 - time * pace * 0.7 + r * 4.1).sin() + 0.008 * (time * 0.21 + r * 2.3).sin();
            let under = py - line;
            if under <= 0.0 {
                continue;
            }
            let tint = lerp(far_water, palette.blobs[3], near * (0.75 + 0.25 * (along * 1.3 + r).sin())).map(|c| c + 22.0);
            let face = 0.96 - 0.22 * near - 0.58 * smooth_step(under / 0.15);
            let foam = (-under / (0.05 + 0.02 * near)).exp() * (0.30 - 0.08 * near);
            let cover = smooth_step(under / (0.06 + 0.02 * near));
            for c in 0..3 {
                let water = tint[c] * face;
                color[c] += (water + (255.0 - water) * foam - color[c]) * cover;
            }
        }
        color
    }

    pub fn preview(&self, style: u8, width: usize, height: usize) -> Vec<u8> {
        let theme = Theme { style, ..self.theme };
        let mut pixels = Vec::with_capacity(width * height * 4);
        let scene = self.scene(self.to, 1.0, theme, width as f32 / height.max(1) as f32);
        for y in 0..height {
            for x in 0..width {
                let (u, v) = ((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
                let edge = ((u - 0.45) * (u - 0.45) + (v - 0.4) * (v - 0.4)).sqrt();
                let vignette = (1.0 - 0.40 * v * v) * (1.0 - 0.25 * (edge * 1.3).min(1.0));
                pixels.extend(self.cell_color(&scene, u, v, vignette).map(|c| c as u8));
                pixels.push(255);
            }
        }
        pixels
    }

    fn prepare(&mut self, now: Instant) {
        self.advance(now);
        let palette = self.palette_at(now);
        let blend = self.blend_at(now);
        let theme = self.theme;
        let scene = self.scene(palette, blend, theme, self.width as f32 / self.height.max(1) as f32);
        let mut grid = std::mem::take(&mut self.grid);
        grid.resize(self.grid_width * self.grid_height, [0; 3]);
        match theme.style {
            STYLE_AURORA => self.prepare_aurora(&scene, &mut grid),
            STYLE_TIDE => self.prepare_tide(&scene, &mut grid),
            _ => {
                for gy in 0..self.grid_height {
                    let v = gy as f32 / (self.grid_height - 1) as f32;
                    let row_start = gy * self.grid_width;
                    for gx in 0..self.grid_width {
                        let u = gx as f32 / (self.grid_width - 1) as f32;
                        grid[row_start + gx] = self.cell_color(&scene, u, v, self.vignette[row_start + gx]).map(|c| (c * 256.0) as u32);
                    }
                }
            }
        }
        for gy in 0..self.grid_height {
            let source = &grid[gy * self.grid_width..(gy + 1) * self.grid_width];
            let target = &mut self.widened[gy * self.width..(gy + 1) * self.width];
            for (out, &(first, weight)) in target.iter_mut().zip(&self.columns) {
                let (a, b) = (source[first as usize], source[first as usize + 1]);
                let mix = |c: usize| ((a[c] * (256 - weight) + b[c] * weight) >> 8) as u16;
                *out = [mix(2), mix(1), mix(0), 0];
            }
        }
        self.grid = grid;
    }

    fn prepare_aurora(&self, scene: &Scene, grid: &mut [[u32; 3]]) {
        let theme = scene.theme;
        let palette = &scene.palette;
        let base = palette.base.map(|c| c * 0.8);
        let inverse_width = 1.0 / (0.075 * theme.scale.max(0.2));
        let time = scene.time;
        let columns: Vec<[(f32, f32); BLOBS]> = (0..self.grid_width)
            .map(|gx| {
                let u = gx as f32 / (self.grid_width - 1) as f32;
                [0, 1, 2, 3].map(|band| {
                    let b = band as f32;
                    let centre = 0.22 + 0.17 * b + 0.06 * (u * (3.0 + b) + time * (0.21 + 0.05 * b) + b * 1.9).sin() + 0.03 * (u * 7.0 - time * 0.13 + b).sin();
                    let fold = (0.55 + 0.45 * (u * 5.0 + time * 0.17 + b * 2.3).sin().abs()) * 1.1;
                    (centre, fold)
                })
            })
            .collect();
        for gy in 0..self.grid_height {
            let v = gy as f32 / (self.grid_height - 1) as f32;
            let row_start = gy * self.grid_width;
            for gx in 0..self.grid_width {
                let mut color = base;
                for (band, &(centre, fold)) in columns[gx].iter().enumerate() {
                    let d = (v - centre) * inverse_width;
                    let glow = (-d * d).exp() * fold;
                    let blob = palette.blobs[band];
                    color[0] += blob[0] * glow;
                    color[1] += blob[1] * glow;
                    color[2] += blob[2] * glow;
                }
                grid[row_start + gx] = Self::finish_cell(color, &theme, self.vignette[row_start + gx]).map(|c| (c * 256.0) as u32);
            }
        }
    }

    fn prepare_tide(&self, scene: &Scene, grid: &mut [[u32; 3]]) {
        let theme = scene.theme;
        let palette = &scene.palette;
        let scale = theme.scale.max(0.2);
        let time = scene.time;
        let far_water = lerp(palette.blobs[1], palette.blobs[2], 0.6);
        let row_shapes: [(f32, f32, f32, f32, f32, f32); WAVE_ROWS] = std::array::from_fn(|row| {
            let r = row as f32;
            let near = r / (WAVE_ROWS - 1) as f32;
            let inverse_length = 1.0 / ((0.55 + 0.60 * near) * scale);
            let swell = 0.012 + 0.022 * near;
            let pace = 0.16 + 0.20 * near;
            let drift = 0.27 + 0.15 * r + 0.008 * (time * 0.21 + r * 2.3).sin();
            (r, near, inverse_length, swell, pace, drift)
        });
        let columns: Vec<([f32; 3], [f32; WAVE_ROWS], [[f32; 3]; WAVE_ROWS])> = (0..self.grid_width)
            .map(|gx| {
                let px = (gx as f32 / (self.grid_width - 1) as f32) * scene.aspect;
                let sky = lerp(palette.blobs[1], palette.blobs[0], 0.5 + 0.5 * (px * 1.3 + time * 0.03).sin());
                let mut lines = [0.0f32; WAVE_ROWS];
                let mut tints = [[0.0f32; 3]; WAVE_ROWS];
                for (row, &(r, near, inverse_length, swell, pace, drift)) in row_shapes.iter().enumerate() {
                    let along = px * inverse_length;
                    lines[row] = drift + swell * (along * 6.3 + time * pace + r * 1.7).sin() + swell * 0.4 * (along * 11.9 - time * pace * 0.7 + r * 4.1).sin();
                    tints[row] = lerp(far_water, palette.blobs[3], near * (0.75 + 0.25 * (along * 1.3 + r).sin())).map(|c| c + 22.0);
                }
                (sky, lines, tints)
            })
            .collect();
        let base = palette.base.map(|c| c * 0.9);
        for gy in 0..self.grid_height {
            let py = gy as f32 / (self.grid_height - 1) as f32;
            let glow = (-(py - 0.24) * (py - 0.24) * 22.0).exp();
            let sky_gain = 0.10 + 0.56 * glow;
            let row_start = gy * self.grid_width;
            for gx in 0..self.grid_width {
                let (sky, lines, tints) = &columns[gx];
                let mut color = [base[0] + sky[0] * sky_gain, base[1] + sky[1] * sky_gain, base[2] + sky[2] * sky_gain];
                for row in 0..WAVE_ROWS {
                    let under = py - lines[row];
                    if under <= 0.0 {
                        continue;
                    }
                    let near = row_shapes[row].1;
                    let face = 0.96 - 0.22 * near - 0.58 * smooth_step(under / 0.15);
                    let foam = (-under / (0.05 + 0.02 * near)).exp() * (0.30 - 0.08 * near);
                    let cover = smooth_step(under / (0.06 + 0.02 * near));
                    let tint = tints[row];
                    for c in 0..3 {
                        let water = tint[c] * face;
                        color[c] += (water + (255.0 - water) * foam - color[c]) * cover;
                    }
                }
                grid[row_start + gx] = Self::finish_cell(color, &theme, self.vignette[row_start + gx]).map(|c| (c * 256.0) as u32);
            }
        }
    }

    pub fn compose(&mut self, foreground: &[u8], width: usize, height: usize, out: &mut [u32]) {
        if width == 0 || height == 0 || out.len() < width * height || foreground.len() < width * height * 4 {
            return;
        }
        self.resize(width, height);
        self.prepare(Instant::now());
        compose_area(&self.widened, &self.rows, foreground, width, 0..width, 0..height, out);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compose_part(&self, foreground: &[u8], width: usize, height: usize, left: usize, right: usize, top: usize, bottom: usize, out: &mut [u32]) -> bool {
        let fits = width == self.width && height == self.height && self.rows.len() == height && out.len() == width * height && foreground.len() == width * height * 4;
        if !fits || left >= right || right > width || top >= bottom || bottom > height {
            return false;
        }
        compose_area(&self.widened, &self.rows, foreground, width, left & !3..right, top..bottom, out);
        true
    }
}

fn compose_area(widened: &[[u16; 4]], rows: &[(u32, u32)], foreground: &[u8], width: usize, columns: std::ops::Range<usize>, lines: std::ops::Range<usize>, out: &mut [u32]) {
    for y in lines {
        let (first, weight) = rows[y];
        let first = first as usize;
        let mut upper = &widened[first * width + columns.start..first * width + columns.end];
        let mut lower = &widened[(first + 1) * width + columns.start..(first + 1) * width + columns.end];
        let (upper_weight, lower_weight) = match weight {
            0 => {
                lower = upper;
                (0x8000, 0x8000)
            }
            256.. => {
                upper = lower;
                (0x8000, 0x8000)
            }
            _ => (((256 - weight) << 8) as u16, (weight << 8) as u16),
        };
        let dither = DITHER[y & 3].map(|d| d as u16);
        let row_out = &mut out[y * width + columns.start..y * width + columns.end];
        let row_in = &foreground[(y * width + columns.start) * 4..(y * width + columns.end) * 4];
        #[cfg(target_arch = "x86_64")]
        let done = unsafe {
            if crate::canvas::wide_lanes() {
                compose_row_avx2(upper, lower, upper_weight, lower_weight, dither, row_in, row_out)
            } else {
                compose_row_sse2(upper, lower, upper_weight, lower_weight, dither, row_in, row_out)
            }
        };
        #[cfg(not(target_arch = "x86_64"))]
        let done = 0;
        for x in done..columns.len() {
            row_out[x] = compose_pixel(upper[x], lower[x], upper_weight, lower_weight, dither[x & 3], &row_in[x * 4..x * 4 + 4]);
        }
    }
}

fn compose_pixel(upper: [u16; 4], lower: [u16; 4], upper_weight: u16, lower_weight: u16, dither: u16, pixel: &[u8]) -> u32 {
    let high = |value: u16, factor: u16| ((value as u32 * factor as u32) >> 16) as u16;
    let keep = 255 - pixel[3] as u16;
    let channel = |c: usize, p: u8| {
        let field = (high(upper[c], upper_weight) + high(lower[c], lower_weight)).saturating_add(dither) >> 8;
        (p as u32 + high(field * keep + 128, 257) as u32).min(255)
    };
    channel(2, pixel[0]) << 16 | channel(1, pixel[1]) << 8 | channel(0, pixel[2])
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn compose_row_sse2(upper: &[[u16; 4]], lower: &[[u16; 4]], upper_weight: u16, lower_weight: u16, dither: [u16; 4], row_in: &[u8], row_out: &mut [u32]) -> usize {
    use std::arch::x86_64::*;
    let width = row_out.len();
    let steps = width / 4;
    let zero = _mm_setzero_si128();
    let upper_factor = _mm_set1_epi16(upper_weight as i16);
    let lower_factor = _mm_set1_epi16(lower_weight as i16);
    let full = _mm_set1_epi16(255);
    let rounding = _mm_set1_epi16(128);
    let spread = _mm_set1_epi16(257);
    let color_only = _mm_set1_epi32(0x00FF_FFFF);
    let d = dither.map(|v| v as i16);
    let dither_first = _mm_set_epi16(0, d[1], d[1], d[1], 0, d[0], d[0], d[0]);
    let dither_second = _mm_set_epi16(0, d[3], d[3], d[3], 0, d[2], d[2], d[2]);
    let blend = |upper: __m128i, lower: __m128i, dither: __m128i, pixels: __m128i| {
        let field = _mm_add_epi16(_mm_mulhi_epu16(upper, upper_factor), _mm_mulhi_epu16(lower, lower_factor));
        let field = _mm_srli_epi16(_mm_adds_epu16(field, dither), 8);
        let alpha = _mm_shufflehi_epi16(_mm_shufflelo_epi16(pixels, 0xFF), 0xFF);
        let keep = _mm_sub_epi16(full, alpha);
        let ordered = _mm_shufflehi_epi16(_mm_shufflelo_epi16(pixels, 0xC6), 0xC6);
        let under = _mm_mulhi_epu16(_mm_add_epi16(_mm_mullo_epi16(field, keep), rounding), spread);
        _mm_add_epi16(ordered, under)
    };
    for step in 0..steps {
        let x = step * 4;
        let pixels = _mm_loadu_si128(row_in.as_ptr().add(x * 4) as *const __m128i);
        let upper_first = _mm_loadu_si128(upper.as_ptr().add(x) as *const __m128i);
        let upper_second = _mm_loadu_si128(upper.as_ptr().add(x + 2) as *const __m128i);
        let lower_first = _mm_loadu_si128(lower.as_ptr().add(x) as *const __m128i);
        let lower_second = _mm_loadu_si128(lower.as_ptr().add(x + 2) as *const __m128i);
        let first = blend(upper_first, lower_first, dither_first, _mm_unpacklo_epi8(pixels, zero));
        let second = blend(upper_second, lower_second, dither_second, _mm_unpackhi_epi8(pixels, zero));
        let packed = _mm_and_si128(_mm_packus_epi16(first, second), color_only);
        _mm_storeu_si128(row_out.as_mut_ptr().add(x) as *mut __m128i, packed);
    }
    steps * 4
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn compose_row_avx2(upper: &[[u16; 4]], lower: &[[u16; 4]], upper_weight: u16, lower_weight: u16, dither: [u16; 4], row_in: &[u8], row_out: &mut [u32]) -> usize {
    use std::arch::x86_64::*;
    let width = row_out.len();
    let steps = width / 8;
    let upper_factor = _mm256_set1_epi16(upper_weight as i16);
    let lower_factor = _mm256_set1_epi16(lower_weight as i16);
    let full = _mm256_set1_epi16(255);
    let rounding = _mm256_set1_epi16(128);
    let spread = _mm256_set1_epi16(257);
    let color_only = _mm256_set1_epi32(0x00FF_FFFF);
    let d = dither.map(|v| v as i16);
    let dither = _mm256_set_epi16(0, d[3], d[3], d[3], 0, d[2], d[2], d[2], 0, d[1], d[1], d[1], 0, d[0], d[0], d[0]);
    let blend = |upper: __m256i, lower: __m256i, pixels: __m256i| {
        let field = _mm256_add_epi16(_mm256_mulhi_epu16(upper, upper_factor), _mm256_mulhi_epu16(lower, lower_factor));
        let field = _mm256_srli_epi16(_mm256_adds_epu16(field, dither), 8);
        let alpha = _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(pixels, 0xFF), 0xFF);
        let keep = _mm256_sub_epi16(full, alpha);
        let ordered = _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(pixels, 0xC6), 0xC6);
        let under = _mm256_mulhi_epu16(_mm256_add_epi16(_mm256_mullo_epi16(field, keep), rounding), spread);
        _mm256_add_epi16(ordered, under)
    };
    let load = |row: &[[u16; 4]], x: usize| _mm256_loadu_si256(row.as_ptr().add(x) as *const __m256i);
    for step in 0..steps {
        let x = step * 8;
        let first_pixels = _mm256_cvtepu8_epi16(_mm_loadu_si128(row_in.as_ptr().add(x * 4) as *const __m128i));
        let second_pixels = _mm256_cvtepu8_epi16(_mm_loadu_si128(row_in.as_ptr().add(x * 4 + 16) as *const __m128i));
        let first = blend(load(upper, x), load(lower, x), first_pixels);
        let second = blend(load(upper, x + 4), load(lower, x + 4), second_pixels);
        let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(first, second), 0b11_01_10_00);
        _mm256_storeu_si256(row_out.as_mut_ptr().add(x) as *mut __m256i, _mm256_and_si256(packed, color_only));
    }
    steps * 8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn random_source(mut seed: u64) -> impl FnMut() -> u64 {
        move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        }
    }

    fn reference(widened: &[[u32; 3]], rows: &[(u32, u32)], foreground: &[u8], width: usize, height: usize, out: &mut [u32]) {
        for y in 0..height {
            let (first, weight) = rows[y];
            let first = first as usize;
            let upper = &widened[first * width..(first + 1) * width];
            let lower = &widened[(first + 1) * width..(first + 2) * width];
            let dither = &DITHER[y & 3];
            let row_out = &mut out[y * width..(y + 1) * width];
            let row_in = &foreground[y * width * 4..(y + 1) * width * 4];
            let inverse = 256 - weight;
            for (x, (((target, pixel), a), b)) in row_out.iter_mut().zip(row_in.chunks_exact(4)).zip(upper).zip(lower).enumerate() {
                let alpha = pixel[3] as u32;
                let d = dither[x & 3];
                let field = |c: usize| ((((a[c] * inverse + b[c] * weight) >> 8) + d) >> 8).min(255);
                let keep = 255 - alpha;
                let over = |f: u32, p: u8| (p as u32 + ((f * keep + 128) * 257 >> 16)).min(255);
                *target = over(field(0), pixel[0]) << 16 | over(field(1), pixel[1]) << 8 | over(field(2), pixel[2]);
            }
        }
    }

    #[test]
    fn compose_matches_reference() {
        let mut random = random_source(0x2545_F491_4F6C_DD1D);
        let (width, grid_rows) = (37usize, 3usize);
        let wide: Vec<[u32; 3]> = (0..width * grid_rows).map(|_| [0; 3].map(|_: u32| (random() % 65_281) as u32)).collect();
        let narrow: Vec<[u16; 4]> = wide.iter().map(|c| [c[2] as u16, c[1] as u16, c[0] as u16, 0]).collect();
        let rows: Vec<(u32, u32)> = (0..=256u32).map(|weight| (weight % 2, weight)).collect();
        let height = rows.len();
        let mut foreground = vec![0u8; width * height * 4];
        for pixel in foreground.chunks_exact_mut(4) {
            let alpha = match random() % 4 {
                0 => 0,
                1 => 255,
                _ => (random() % 256) as u8,
            };
            for channel in &mut pixel[..3] {
                *channel = (random() % (alpha as u64 + 1)) as u8;
            }
            pixel[3] = alpha;
        }
        let (mut expected, mut got) = (vec![0u32; width * height], vec![0u32; width * height]);
        reference(&wide, &rows, &foreground, width, height, &mut expected);
        compose_area(&narrow, &rows, &foreground, width, 0..width, 0..height, &mut got);
        let mut largest = 0;
        for (e, g) in expected.iter().zip(&got) {
            assert_eq!(g >> 24, 0);
            for shift in [0, 8, 16] {
                largest = largest.max((((e >> shift) & 255) as i32 - ((g >> shift) & 255) as i32).abs());
            }
        }
        assert!(largest <= 1, "largest channel difference {largest}");
        let mut part = vec![0u32; width * height];
        compose_area(&narrow, &rows, &foreground, width, 8..31, 5..40, &mut part);
        for y in 5..40 {
            assert_eq!(part[y * width + 8..y * width + 31], got[y * width + 8..y * width + 31]);
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn wide_compose_matches_narrow() {
        if !std::arch::is_x86_feature_detected!("avx2") {
            return;
        }
        let mut random = random_source(0x9E37_79B9_7F4A_7C15);
        let width = 203usize;
        let mut row = || -> Vec<[u16; 4]> { (0..width).map(|_| [0; 4].map(|_: u16| (random() % 65_281) as u16)).map(|c| [c[0], c[1], c[2], 0]).collect() };
        let (upper, lower) = (row(), row());
        let mut random = random_source(0x1234_5678_9ABC_DEF1);
        let mut row_in = vec![0u8; width * 4];
        for pixel in row_in.chunks_exact_mut(4) {
            let alpha = (random() % 256) as u8;
            for channel in &mut pixel[..3] {
                *channel = (random() % (alpha as u64 + 1)) as u8;
            }
            pixel[3] = alpha;
        }
        for weight in [0u32, 1, 77, 128, 200, 255] {
            for dither in DITHER {
                let dither = dither.map(|d| d as u16);
                let (upper_weight, lower_weight) = if weight == 0 { (0x8000, 0x8000) } else { (((256 - weight) << 8) as u16, (weight << 8) as u16) };
                let (mut narrow, mut wide) = (vec![0u32; width], vec![0u32; width]);
                let narrow_done = unsafe { compose_row_sse2(&upper, &lower, upper_weight, lower_weight, dither, &row_in, &mut narrow) };
                let wide_done = unsafe { compose_row_avx2(&upper, &lower, upper_weight, lower_weight, dither, &row_in, &mut wide) };
                let done = narrow_done.min(wide_done);
                assert_eq!(narrow[..done], wide[..done], "weight {weight}");
            }
        }
    }

    #[test]
    fn previews_have_the_asked_size() {
        let backdrop = Backdrop::new();
        for (style, _) in STYLES {
            let pixels = backdrop.preview(style, 24, 14);
            assert_eq!(pixels.len(), 24 * 14 * 4);
            assert!(pixels.chunks_exact(4).all(|pixel| pixel[3] == 255));
        }
    }

    #[test]
    #[ignore]
    fn frame_cost() {
        for (width, height) in [(1180usize, 780usize), (1920, 1080)] {
            let foreground = vec![0u8; width * height * 4];
            let mut out = vec![0u32; width * height];
            for (style, name) in STYLES {
                let mut backdrop = Backdrop::new();
                backdrop.set_theme(Theme { style, ..Theme::default() });
                backdrop.set_moving_now(true);
                backdrop.compose(&foreground, width, height, &mut out);
                let started = Instant::now();
                for _ in 0..60 {
                    backdrop.compose(&foreground, width, height, &mut out);
                }
                println!("{width}x{height} {name}: {:.2} ms per frame", started.elapsed().as_secs_f64() * 1000.0 / 60.0);
            }
        }
    }
}
