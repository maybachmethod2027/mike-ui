use crate::motion::{Tween, HOVER_IN, HOVER_OUT};
use crate::text::TextRenderer;

pub const SECONDARY: f32 = 0.62;
pub const PAGE_TITLE: f32 = 30.0;
pub const WINDOW_TITLE: f32 = 22.0;
pub const ROW_TITLE: f32 = 16.0;
pub const BUTTON_TEXT: f32 = 14.0;
pub const SECONDARY_TEXT: f32 = 13.0;
pub const BUTTON_HEIGHT: f32 = 34.0;
pub const PILL_HEIGHT: f32 = 32.0;
pub const BAR_HEIGHT: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn inset(&self, by: f32) -> Area {
        Area { x: self.x + by, y: self.y + by, w: (self.w - 2.0 * by).max(0.0), h: (self.h - 2.0 * by).max(0.0) }
    }

    pub fn moved(&self, dx: f32, dy: f32) -> Area {
        Area { x: self.x + dx, y: self.y + dy, ..*self }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub clip: Area,
}

impl Placement {
    pub fn whole(width: f32, height: f32) -> Placement {
        Placement { x: 0.0, y: 0.0, clip: Area::new(0.0, 0.0, width, height) }
    }
}

#[derive(Clone, Copy)]
pub struct ScrollTrack<C> {
    pub control: C,
    pub top: f32,
    pub height: f32,
    pub thumb_y: f32,
    pub thumb_h: f32,
    pub max: f32,
}

pub struct Ui<C> {
    pub text: TextRenderer,
    pub scale: f32,
    pub width: u32,
    pub height: u32,
    pub cursor: (f32, f32),
    pub controls: Vec<(Area, C)>,
    pub hover: Option<C>,
    pub dragging: Option<C>,
    pub scroll_tracks: Vec<ScrollTrack<C>>,
    pub caret_visible: bool,
    pub layer: Option<Placement>,
    pub scratch: Option<tiny_skia::Pixmap>,
    hover_fades: Vec<(C, Tween)>,
}

impl<C: Copy + PartialEq> Default for Ui<C> {
    fn default() -> Ui<C> {
        Ui::new()
    }
}

impl<C: Copy + PartialEq> Ui<C> {
    pub fn new() -> Ui<C> {
        Ui {
            text: TextRenderer::new(),
            scale: 1.0,
            width: 0,
            height: 0,
            cursor: (-1.0, -1.0),
            controls: Vec::new(),
            hover: None,
            dragging: None,
            scroll_tracks: Vec::new(),
            caret_visible: true,
            layer: None,
            scratch: None,
            hover_fades: Vec::new(),
        }
    }

    pub fn begin_frame(&mut self) {
        self.controls.clear();
        self.scroll_tracks.clear();
        self.layer = None;
    }

    pub fn window(&self) -> Area {
        Area::new(0.0, 0.0, self.width as f32, self.height as f32)
    }

    pub fn push(&mut self, area: Area, control: C) {
        self.controls.push((area, control));
    }

    pub fn push_in(&mut self, placement: &Placement, local: Area, control: C) {
        let area = local.moved(placement.x, placement.y);
        let top = area.y.max(placement.clip.y);
        let bottom = area.bottom().min(placement.clip.bottom());
        let left = area.x.max(placement.clip.x);
        let right = area.right().min(placement.clip.right());
        if bottom > top && right > left {
            self.controls.push((Area::new(left, top, right - left, bottom - top), control));
        }
    }

    pub fn push_local(&mut self, area: Area, control: C) {
        match self.layer {
            Some(placement) => self.push_in(&placement, area, control),
            None => self.push(area, control),
        }
    }

    pub fn control_at(&self, x: f32, y: f32) -> Option<C> {
        self.controls.iter().rev().find(|(area, _)| area.contains(x, y)).map(|(_, control)| *control)
    }

    pub fn area_of(&self, control: C) -> Option<Area> {
        self.controls.iter().rev().find(|(_, c)| *c == control).map(|(area, _)| *area)
    }

    pub fn update_hover(&mut self) -> bool {
        let hover = self.control_at(self.cursor.0, self.cursor.1);
        if hover == self.hover {
            return false;
        }
        for (control, fade) in &mut self.hover_fades {
            let goal = if Some(*control) == hover { 1.0 } else { 0.0 };
            if fade.to != goal {
                fade.toward(goal, if goal > 0.0 { HOVER_IN } else { HOVER_OUT });
            }
        }
        if let Some(control) = hover {
            if !self.hover_fades.iter().any(|(c, _)| *c == control) {
                let mut fade = Tween::settled(0.0);
                fade.toward(1.0, HOVER_IN);
                self.hover_fades.push((control, fade));
            }
        }
        self.hover_fades.retain(|(_, fade)| fade.to > 0.0 || fade.running());
        self.hover = hover;
        true
    }

    pub fn hover_amount(&self, control: C) -> f32 {
        self.hover_fades.iter().find(|(c, _)| *c == control).map_or(0.0, |(_, fade)| fade.value())
    }

    pub fn active_amount(&self, control: C) -> f32 {
        if self.dragging == Some(control) {
            1.0
        } else {
            self.hover_amount(control)
        }
    }

    pub fn hover_running(&self) -> bool {
        self.hover_fades.iter().any(|(_, fade)| fade.running())
    }

    pub fn settle_hover(&mut self) {
        self.update_hover();
        for (control, fade) in &mut self.hover_fades {
            *fade = Tween::settled(if Some(*control) == self.hover { 1.0 } else { 0.0 });
        }
    }

    pub fn scroll_track(&self, control: C) -> Option<ScrollTrack<C>> {
        self.scroll_tracks.iter().rev().find(|track| track.control == control).copied()
    }

    pub fn wrap_lines(&self, text: &str, size: f32, width: f32, weight: crate::text::Weight) -> Vec<String> {
        let mut rows: Vec<String> = Vec::new();
        let space = self.text.measure(" ", size, weight);
        let mut row_width = 0.0f32;
        for word in text.split_whitespace() {
            let word_width = self.text.measure(word, size, weight);
            match rows.last_mut() {
                Some(row) if row_width + space + word_width <= width => {
                    row.push(' ');
                    row.push_str(word);
                    row_width += space + word_width;
                }
                _ => {
                    rows.push(word.to_string());
                    row_width = word_width;
                }
            }
        }
        if rows.is_empty() {
            rows.push(String::new());
        }
        rows
    }
}

#[derive(Clone, Copy)]
pub struct Scroll {
    position: Tween,
    pub max: f32,
}

impl Default for Scroll {
    fn default() -> Scroll {
        Scroll { position: Tween::settled(0.0), max: 0.0 }
    }
}

impl Scroll {
    pub fn value(&self) -> f32 {
        self.position.value()
    }

    pub fn goal(&self) -> f32 {
        self.position.to
    }

    pub fn running(&self) -> bool {
        self.position.running()
    }

    pub fn reset(&mut self) {
        self.position = Tween::settled(0.0);
    }

    pub fn jump(&mut self, to: f32) {
        self.position = Tween::settled(to.clamp(0.0, self.max));
    }

    pub fn wheel(&mut self, pixels: f32) {
        let goal = (self.position.to - pixels).clamp(0.0, self.max);
        self.position.toward(goal, crate::motion::SCROLL);
    }

    pub fn limit(&mut self, max: f32) -> bool {
        self.max = max.max(0.0);
        if self.position.to > self.max {
            self.position = Tween::settled(self.max);
            return true;
        }
        false
    }

    pub fn drag<C>(&mut self, track: &ScrollTrack<C>, cursor_y: f32, grab: f32) {
        let room = (track.height - track.thumb_h).max(1.0);
        self.jump((cursor_y - grab - track.top) / room * track.max);
    }
}
