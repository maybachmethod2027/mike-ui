use crate::canvas;
use crate::color::{green, ink, paper, red, surface, with_alpha};
use crate::icons::{draw_icon, Icon};
use crate::motion::{mix, overshoot, smoothstep};
use crate::text::{Align, Weight};
use crate::ui::{Area, Ui};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

pub const TOAST_LIFE: Duration = Duration::from_secs(6);
pub const TOAST_BUTTON_LIFE: Duration = Duration::from_secs(15);
pub const TOAST_IN: Duration = Duration::from_millis(380);
pub const TOAST_OUT: Duration = Duration::from_millis(450);
pub const TOAST_LIMIT: usize = 5;

#[derive(Clone, Copy, PartialEq)]
pub enum ToastKind {
    Done,
    Failed,
    Notice,
}

pub struct Toast<A> {
    pub id: u64,
    pub text: String,
    pub kind: ToastKind,
    pub action: Option<(String, A)>,
    born: Instant,
    life: Duration,
    lift: f32,
    placed: bool,
}

pub struct Toasts<A> {
    items: Vec<Toast<A>>,
    next_id: u64,
    clock: Instant,
    moving: bool,
}

impl<A> Default for Toasts<A> {
    fn default() -> Toasts<A> {
        Toasts { items: Vec::new(), next_id: 0, clock: Instant::now(), moving: false }
    }
}

impl<A: Clone> Toasts<A> {
    pub fn push(&mut self, text: impl Into<String>, kind: ToastKind, action: Option<(&str, A)>) -> u64 {
        let text = text.into();
        self.items.retain(|toast| toast.text != text);
        self.next_id += 1;
        let life = if action.is_some() { TOAST_BUTTON_LIFE } else { TOAST_LIFE };
        let action = action.map(|(label, action)| (label.to_string(), action));
        self.items.push(Toast { id: self.next_id, text, kind, action, born: Instant::now(), life, lift: 0.0, placed: false });
        if self.items.len() > TOAST_LIMIT {
            self.items.remove(0);
        }
        self.next_id
    }

    pub fn done(&mut self, text: impl Into<String>) -> u64 {
        self.push(text, ToastKind::Done, None)
    }

    pub fn failed(&mut self, text: impl Into<String>) -> u64 {
        self.push(text, ToastKind::Failed, None)
    }

    pub fn dismiss(&mut self, id: u64) {
        if let Some(toast) = self.items.iter_mut().find(|toast| toast.id == id) {
            let fade_starts = toast.life.saturating_sub(TOAST_OUT);
            if toast.born.elapsed() < fade_starts {
                toast.born = Instant::now() - fade_starts;
            }
        }
    }

    pub fn take_action(&mut self, id: u64) -> Option<A> {
        let action = self.items.iter().find(|toast| toast.id == id).and_then(|toast| toast.action.clone()).map(|(_, action)| action);
        self.dismiss(id);
        action
    }

    pub fn hold(&mut self) {
        for toast in &mut self.items {
            toast.born = Instant::now() - TOAST_IN;
            toast.life = Duration::from_secs(3600);
        }
    }

    pub fn expire(&mut self) -> bool {
        let before = self.items.len();
        self.items.retain(|toast| toast.born.elapsed() < toast.life);
        before != self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn animating(&self) -> bool {
        self.moving || self.items.iter().any(|toast| toast.born.elapsed() < TOAST_IN || toast.life.saturating_sub(toast.born.elapsed()) < TOAST_OUT)
    }

    pub fn wake(&self) -> Option<Instant> {
        let now = Instant::now();
        self.items.iter().flat_map(|toast| [toast.born + toast.life.saturating_sub(TOAST_OUT), toast.born + toast.life]).filter(|&at| at > now).min()
    }
}

impl<C: Copy + PartialEq> Ui<C> {
    pub fn toasts<A: Clone>(&mut self, target: &mut Pixmap, toasts: &mut Toasts<A>, card: impl Fn(u64) -> C, button: impl Fn(u64) -> C) {
        toasts.expire();
        if toasts.items.is_empty() {
            toasts.moving = false;
            return;
        }
        let s = self.scale;
        let now = Instant::now();
        let elapsed = now.duration_since(toasts.clock).as_secs_f32().min(0.1);
        toasts.clock = now;
        let (window_w, window_h) = (self.width as f32, self.height as f32);
        let (margin, gap, pad, badge, button_h) = (22.0 * s, 8.0 * s, 8.0 * s, 26.0 * s, 28.0 * s);
        let (text_size, line_h, one_line) = (14.0 * s, 19.0 * s, 44.0 * s);
        let text_x = pad + badge + 14.0 * s;
        let max_w = (460.0 * s).min(window_w - 2.0 * margin);

        let mut laid: Vec<(Vec<String>, f32, f32, f32)> = Vec::with_capacity(toasts.items.len());
        for toast in &toasts.items {
            let button_w = toast.action.as_ref().map_or(0.0, |(label, _)| self.text.measure(label, 13.0 * s, Weight::Bold) + 28.0 * s);
            let reserved = if toast.action.is_some() { button_w + 12.0 * s + pad } else { 18.0 * s };
            let room = max_w - text_x - reserved;
            let mut lines = self.wrap_lines(&toast.text, text_size, room, Weight::Bold);
            if lines.len() > 2 {
                let rest = lines[1..].join(" ");
                lines.truncate(1);
                lines.push(rest);
            }
            let widest = lines.iter().map(|line| self.text.measure(line, text_size, Weight::Bold)).fold(0.0, f32::max).min(room);
            let width = (text_x + widest + reserved).max(140.0 * s).min(max_w).round();
            let height = if lines.len() > 1 { 16.0 * s + lines.len() as f32 * line_h } else { one_line }.round();
            laid.push((lines, width, height, button_w));
        }

        let glide = 1.0 - (-elapsed * 16.0).exp();
        let mut stacked = 0.0;
        let mut moving = false;
        for (toast, (_, _, height, _)) in toasts.items.iter_mut().zip(&laid).rev() {
            if !toast.placed {
                toast.lift = stacked;
                toast.placed = true;
            } else if (stacked - toast.lift).abs() > 0.5 {
                toast.lift += (stacked - toast.lift) * glide;
                moving = true;
            } else {
                toast.lift = stacked;
            }
            stacked += height + gap;
        }
        toasts.moving = moving;

        for (toast, (lines, width, height, button_w)) in toasts.items.iter().zip(laid) {
            let age = toast.born.elapsed();
            let entered = (age.as_secs_f32() / TOAST_IN.as_secs_f32()).min(1.0);
            let remaining = toast.life.saturating_sub(age);
            let leaving = smoothstep(remaining.as_secs_f32() / TOAST_OUT.as_secs_f32());
            let alpha = (entered * 2.5).min(1.0) * leaving;
            if alpha <= 0.002 {
                continue;
            }
            let x = ((window_w - width) / 2.0).round();
            let y = window_h - margin - toast.lift - height + (1.0 - overshoot(entered)) * 22.0 * s + (1.0 - leaving) * 16.0 * s;
            let radius = if lines.len() > 1 { 16.0 * s } else { height / 2.0 };
            canvas::draw_soft_shadow(target, x, y + 6.0 * s, width, height, radius, 24.0 * s, 0.45 * alpha);
            canvas::fill_rounded_rect(target, x, y, width, height, radius, with_alpha(surface(14, 0.92), alpha));
            canvas::stroke_lit_rounded_rect(target, x, y, width, height, radius, 1.0, 0.10 * alpha);

            let (badge_x, badge_y) = (x + pad + 4.0 * s + badge / 2.0, y + height / 2.0);
            let (tone, glyph, glyph_size) = match toast.kind {
                ToastKind::Done => (green(1.0), Icon::Check, 14.0),
                ToastKind::Failed => (red(1.0), Icon::Close, 12.0),
                ToastKind::Notice => (ink(0.94), Icon::Cached, 14.0),
            };
            canvas::fill_circle(target, badge_x, badge_y, badge / 2.0 - 2.0 * s, with_alpha(tone, alpha));
            draw_icon(target, glyph, badge_x, badge_y, glyph_size * s, paper(alpha));

            let text_w = width - text_x - if toast.action.is_some() { button_w + 8.0 * s + pad } else { pad };
            let first_middle = badge_y - (lines.len() as f32 - 1.0) * line_h / 2.0;
            let mut text_y = self.text.top_for_middle(first_middle, text_size, Weight::Bold);
            for line in &lines {
                self.text.draw(target, line, x + text_x, text_y, text_size, Weight::Bold, with_alpha(tone, alpha), text_w, Align::Left);
                text_y += line_h;
            }
            let live = remaining > TOAST_OUT;
            if live {
                self.push(Area::new(x, y, width, height), card(toast.id));
            }
            if let Some((label, _)) = &toast.action {
                let (button_x, button_y) = (x + width - pad - button_w, y + (height - button_h) / 2.0);
                let control = button(toast.id);
                let hovered = self.hover_amount(control);
                canvas::fill_rounded_rect(target, button_x, button_y, button_w, button_h, button_h / 2.0, ink(mix(0.12, 0.20, hovered) * alpha));
                canvas::stroke_lit_rounded_rect(target, button_x, button_y, button_w, button_h, button_h / 2.0, 1.0, mix(0.12, 0.20, hovered) * alpha);
                let label_y = self.text.top_for_middle(button_y + button_h / 2.0, 13.0 * s, Weight::Bold);
                self.text.draw(target, label, button_x, label_y, 13.0 * s, Weight::Bold, ink(0.96 * alpha), button_w, Align::Center);
                if live {
                    self.push(Area::new(button_x, button_y, button_w, button_h), control);
                }
            }
        }
    }
}
