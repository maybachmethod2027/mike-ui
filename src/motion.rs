use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::time::{Duration, Instant};

pub const HOVER_IN: Duration = Duration::from_millis(120);
pub const HOVER_OUT: Duration = Duration::from_millis(200);
pub const OVERLAY_IN: Duration = Duration::from_millis(180);
pub const OVERLAY_OUT: Duration = Duration::from_millis(130);
pub const MENU_IN: Duration = Duration::from_millis(150);
pub const MENU_OUT: Duration = Duration::from_millis(110);
pub const SCROLL: Duration = Duration::from_millis(180);
pub const VIEW_FADE: Duration = Duration::from_millis(240);
pub const PANEL_RESIZE: Duration = Duration::from_millis(220);
pub const ROW_ARRIVE: Duration = Duration::from_millis(260);
pub const ROW_STAGGER: Duration = Duration::from_millis(35);
pub const IMAGE_FADE: Duration = Duration::from_millis(350);

pub const SPEED_NAMES: [&str; 3] = ["Relaxed", "Quick", "Snappy"];
pub const CURVE_NAMES: [&str; 4] = ["Smooth", "Fast", "Slow", "Even"];

const PACES: [u32; 3] = [1000, 700, 450];

static PACE: AtomicU32 = AtomicU32::new(700);
static CURVE: AtomicU8 = AtomicU8::new(0);
static STILL: AtomicBool = AtomicBool::new(false);

pub fn set_still(still: bool) {
    STILL.store(still, Ordering::Relaxed);
}

pub fn still() -> bool {
    STILL.load(Ordering::Relaxed)
}

pub fn set_motion(speed: u8, curve: u8) {
    PACE.store(PACES[(speed as usize).min(2)], Ordering::Relaxed);
    CURVE.store(curve.min(3), Ordering::Relaxed);
}

pub fn pace() -> f32 {
    PACE.load(Ordering::Relaxed) as f32 / 1000.0
}

pub fn ease(t: f32) -> f32 {
    match CURVE.load(Ordering::Relaxed) {
        1 => 1.0 - (1.0 - t).powi(5),
        2 => 0.5 - 0.5 * (std::f32::consts::PI * t).cos(),
        3 => t,
        _ => 1.0 - (1.0 - t).powi(3),
    }
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn overshoot(t: f32) -> f32 {
    let back = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * back.powi(3) + 1.4 * back * back
}

#[derive(Clone, Copy)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    start: Instant,
    duration: Duration,
}

impl Default for Tween {
    fn default() -> Tween {
        Tween::settled(0.0)
    }
}

impl Tween {
    pub fn settled(value: f32) -> Tween {
        Tween { from: value, to: value, start: Instant::now() - Duration::from_secs(1), duration: Duration::from_millis(1) }
    }

    pub fn toward(&mut self, target: f32, duration: Duration) {
        *self = Tween { from: self.value(), to: target, start: Instant::now(), duration: duration.mul_f32(pace()) };
    }

    pub fn toward_after(&mut self, target: f32, duration: Duration, delay: Duration) {
        let pace = pace();
        *self = Tween { from: self.value(), to: target, start: Instant::now() + delay.mul_f32(pace), duration: duration.mul_f32(pace) };
    }

    pub fn aim(&mut self, target: f32, duration: Duration) -> bool {
        if self.to == target {
            return false;
        }
        self.toward(target, duration);
        true
    }

    pub fn value(&self) -> f32 {
        if still() {
            return self.to;
        }
        let t = (self.start.elapsed().as_secs_f32() / self.duration.as_secs_f32().max(0.000_001)).min(1.0);
        self.from + (self.to - self.from) * ease(t)
    }

    pub fn running(&self) -> bool {
        !still() && (Instant::now() < self.start || self.start.elapsed() < self.duration)
    }
}

#[derive(Clone, Copy)]
pub struct Glide {
    pub to: f32,
    offset: f32,
    drift: f32,
    start: Instant,
    lasts: f32,
    pull: f32,
}

impl Glide {
    const PULL: f32 = 14.0;
    const REST: f32 = 0.0015;

    pub fn settled(value: f32) -> Glide {
        Glide { to: value, offset: 0.0, drift: 0.0, start: Instant::now(), lasts: 0.0, pull: Glide::PULL }
    }

    pub fn held(value: f32) -> Glide {
        Glide { lasts: 3600.0, ..Glide::settled(value) }
    }

    pub fn toward(&mut self, target: f32) {
        let (value, speed) = (self.value(), self.speed());
        let pull = Glide::PULL / pace();
        let offset = value - target;
        let drift = speed + pull * offset;
        let mut lasts = 3.0_f32;
        while lasts > 0.0 && (offset.abs() + drift.abs() * lasts) * (-pull * lasts).exp() < Glide::REST {
            lasts -= 1.0 / 120.0;
        }
        *self = Glide { to: target, offset, drift, start: Instant::now(), lasts: lasts.max(0.0), pull };
    }

    pub fn value(&self) -> f32 {
        let t = self.start.elapsed().as_secs_f32();
        if t >= self.lasts || (still() && self.lasts < 3600.0) {
            return self.to;
        }
        self.to + (self.offset + self.drift * t) * (-self.pull * t).exp()
    }

    pub fn speed(&self) -> f32 {
        let t = self.start.elapsed().as_secs_f32();
        if t >= self.lasts {
            return 0.0;
        }
        (self.drift - self.pull * (self.offset + self.drift * t)) * (-self.pull * t).exp()
    }

    pub fn running(&self) -> bool {
        !still() && self.start.elapsed().as_secs_f32() < self.lasts
    }
}
