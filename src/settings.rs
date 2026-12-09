use crate::canvas;
use crate::color::{ink, paper, rgba, set_scheme, surface, Scheme};
use crate::icons::{draw_icon, draw_icon_turned, Icon};
use crate::identity::Identity;
use crate::motion::{self, mix, Tween, PANEL_RESIZE};
use crate::releases::{format_date, Release};
use crate::text::{Align, Weight};
use crate::ui::{Area, Placement, Scroll, Ui, BUTTON_HEIGHT, BUTTON_TEXT, ROW_TITLE, SECONDARY, SECONDARY_TEXT, WINDOW_TITLE};
use crate::widgets::{SEGMENT_HEIGHT, SLIDER_WIDTH, SWITCH_HEIGHT, SWITCH_WIDTH};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

pub const SETTINGS_SHARE: f32 = 0.86;
pub const SETTINGS_WIDTH: f32 = 1080.0;
pub const SETTINGS_HEIGHT: f32 = 760.0;
pub const SETTINGS_SIDEBAR_LEAST: f32 = 184.0;
pub const SETTINGS_SIDEBAR: f32 = 232.0;
pub const SETTINGS_RAIL_BELOW: f32 = 600.0;
pub const SETTINGS_RAIL: f32 = 60.0;
pub const SETTINGS_ITEM: f32 = 38.0;
pub const SETTINGS_HEADER: f32 = 76.0;
pub const SETTINGS_CONTENT: f32 = 720.0;
pub const RELEASES_OPEN: usize = 3;
pub const MODES: [&str; 3] = ["Dark", "Light", "Black"];
pub const TINTS: [&str; crate::color::TINT_COUNT] = ["Neutral", "Blue", "Purple", "Rose", "Green", "Amber", "Red", "Teal", "Pink", "Slate"];
pub const ZOOM_MIN: u32 = 60;
pub const ZOOM_MAX: u32 = 200;
pub const ZOOM_STEP: u32 = 20;
pub const ZOOM_LABELS: [&str; 8] = ["60", "80", "100", "120", "140", "160", "180", "200"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomChange {
    In,
    Out,
    Reset,
}

pub fn zoom_changed(percent: u32, change: ZoomChange) -> u32 {
    let percent = percent.clamp(ZOOM_MIN, ZOOM_MAX);
    let below = percent - (percent - ZOOM_MIN) % ZOOM_STEP;
    match change {
        ZoomChange::In => (below + ZOOM_STEP).min(ZOOM_MAX),
        ZoomChange::Out if below < percent => below,
        ZoomChange::Out => percent.saturating_sub(ZOOM_STEP).max(ZOOM_MIN),
        ZoomChange::Reset => 100,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub color_mode: u8,
    pub color_tint: u8,
    pub motion_speed: u8,
    pub motion_curve: u8,
    pub zoom_percent: u32,
}

impl Default for Appearance {
    fn default() -> Appearance {
        Appearance { color_mode: 0, color_tint: 0, motion_speed: 1, motion_curve: 0, zoom_percent: 100 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AppearanceChoice {
    Mode(usize),
    Tint(usize),
    Speed(usize),
    Curve(usize),
    Zoom(usize),
    Reset,
}

impl Appearance {
    pub fn apply(&self) {
        set_scheme(Scheme { mode: self.color_mode.min(2), tint: self.color_tint.min(TINTS.len() as u8 - 1) });
        motion::set_motion(self.motion_speed, self.motion_curve);
    }

    pub fn scale(&self, display: f32) -> f32 {
        display * self.zoom_percent.clamp(ZOOM_MIN, ZOOM_MAX) as f32 / 100.0
    }

    pub fn choose(&mut self, choice: AppearanceChoice) {
        match choice {
            AppearanceChoice::Mode(index) => self.color_mode = index.min(2) as u8,
            AppearanceChoice::Tint(index) => self.color_tint = index.min(TINTS.len() - 1) as u8,
            AppearanceChoice::Speed(index) => self.motion_speed = index.min(2) as u8,
            AppearanceChoice::Curve(index) => self.motion_curve = index.min(3) as u8,
            AppearanceChoice::Zoom(index) => self.zoom_percent = (ZOOM_MIN + index as u32 * ZOOM_STEP).min(ZOOM_MAX),
            AppearanceChoice::Reset => *self = Appearance::default(),
        }
        self.apply();
    }

    pub fn zoom_by(&mut self, steps: i32) {
        let zoom = self.zoom_percent as i32 + steps * ZOOM_STEP as i32;
        self.zoom_percent = zoom.clamp(ZOOM_MIN as i32, ZOOM_MAX as i32) as u32;
    }

    pub fn zoom_change(&mut self, change: ZoomChange) -> bool {
        let before = self.zoom_percent;
        self.zoom_percent = zoom_changed(before, change);
        self.zoom_percent != before
    }

    fn zoom_index(&self) -> Option<usize> {
        let above = self.zoom_percent.clamp(ZOOM_MIN, ZOOM_MAX) - ZOOM_MIN;
        (above % ZOOM_STEP == 0).then_some((above / ZOOM_STEP) as usize)
    }
}

pub struct SettingsWindow<'a, C> {
    pub title: &'a str,
    pub sections: &'a [&'a str],
    pub icons: &'a [Icon],
    pub selected: usize,
    pub section: &'a dyn Fn(usize) -> C,
    pub close: C,
    pub background: C,
}

pub struct SettingsPane {
    pub layer: Pixmap,
    pub placement: Placement,
    pub width: f32,
    pub start: f32,
    card: Area,
}

#[derive(Default)]
pub struct ReleaseList {
    open: HashMap<String, Tween>,
}

impl ReleaseList {
    pub fn toggle(&mut self, version: &str, index: usize) {
        let now = self.open.get(version).map_or(index < RELEASES_OPEN, |open| open.to > 0.5);
        let mut tween = Tween::settled(if now { 1.0 } else { 0.0 });
        tween.toward(if now { 0.0 } else { 1.0 }, PANEL_RESIZE);
        self.open.insert(version.to_string(), tween);
    }

    pub fn running(&self) -> bool {
        self.open.values().any(Tween::running)
    }

    fn amount(&self, version: &str, index: usize) -> f32 {
        self.open.get(version).map_or(if index < RELEASES_OPEN { 1.0 } else { 0.0 }, Tween::value)
    }
}

impl<C: Copy + PartialEq> Ui<C> {
    pub fn settings_begin(&mut self, target: &mut Pixmap, window: &SettingsWindow<C>, scroll: &Scroll) -> SettingsPane {
        let s = self.scale;
        let (window_w, window_h) = (self.width as f32, self.height as f32);
        let fit = |room: f32, most: f32| (room * SETTINGS_SHARE).min(most * s).round().max(0.0);
        let (card_w, card_h) = (fit(window_w, SETTINGS_WIDTH), fit(window_h, SETTINGS_HEIGHT));
        let card = Area::new(((window_w - card_w) / 2.0).round(), ((window_h - card_h) / 2.0).round(), card_w, card_h);
        let radius = 14.0 * s;
        self.card(target, card, radius, 17, window.background);

        let hair = s.round().max(1.0);
        let rail = card.w < SETTINGS_RAIL_BELOW * s;
        let side_w = if rail { (SETTINGS_RAIL * s).round() } else { (card.w * 0.24).clamp(SETTINGS_SIDEBAR_LEAST * s, SETTINGS_SIDEBAR * s).round() };
        let panel = Area::new(card.x + hair, card.y + hair, side_w - hair, card.h - 2.0 * hair);
        crate::clip::push_clip(target, panel.x, panel.y, panel.w, panel.h);
        canvas::fill_rounded_rect(target, panel.x, panel.y, panel.w + radius, panel.h, radius - hair, surface(9, crate::color::glass()));
        crate::clip::pop_clip();
        canvas::fill_rect(target, (card.x + side_w).round(), card.y + hair, hair, card.h - 2.0 * hair, ink(0.08));
        let header = (SETTINGS_HEADER * s).round();
        let heading = card.y + (header / 2.0).round();
        let inset = (10.0 * s).round();
        if !rail {
            let top = self.text.top_for_middle(heading, ROW_TITLE * s, Weight::Bold);
            self.text.draw(target, window.title, card.x + inset + 12.0 * s, top, ROW_TITLE * s, Weight::Bold, ink(SECONDARY), side_w - inset * 2.0 - 12.0 * s, Align::Left);
        }
        let step = (SETTINGS_ITEM * s).round();
        for (index, name) in window.sections.iter().enumerate() {
            let item = Area::new(card.x + inset, card.y + header + index as f32 * (step + 2.0 * s), side_w - inset * 2.0, step);
            let control = (window.section)(index);
            let (selected, hovered) = (window.selected == index, self.hover_amount(control));
            let shade = if selected { 0.09 } else { 0.05 * hovered };
            if shade > 0.0 {
                canvas::fill_rounded_rect(target, item.x, item.y, item.w, item.h, 9.0 * s, ink(shade));
            }
            let color = ink(mix(SECONDARY, 1.0, if selected { 1.0 } else { hovered }));
            let icon = window.icons.get(index).copied();
            if rail {
                if let Some(icon) = icon {
                    draw_icon(target, icon, item.x + item.w / 2.0, item.y + item.h / 2.0, 18.0 * s, color);
                }
            } else {
                let text_x = if let Some(icon) = icon {
                    draw_icon(target, icon, item.x + 20.0 * s, item.y + item.h / 2.0, 16.0 * s, color);
                    item.x + 40.0 * s
                } else {
                    item.x + 14.0 * s
                };
                let top = self.text.top_for_middle(item.y + item.h / 2.0, BUTTON_TEXT * s, Weight::Regular);
                self.text.draw(target, name, text_x, top, BUTTON_TEXT * s, Weight::Regular, color, item.right() - 8.0 * s - text_x, Align::Left);
            }
            self.push(item, control);
        }

        let pad = if card.w - side_w < 520.0 * s { 20.0 } else { 36.0 } * s;
        let content_x = (card.x + side_w + pad).round();
        let right = (card.right() - pad).min(content_x + SETTINGS_CONTENT * s).round();
        let width = (right - content_x).max(120.0 * s).round();
        if let Some(name) = window.sections.get(window.selected) {
            let top = self.text.top_for_middle(heading, WINDOW_TITLE * s, Weight::Bold);
            self.text.draw(target, name, content_x, top, WINDOW_TITLE * s, Weight::Bold, ink(1.0), width - 48.0 * s, Align::Left);
        }
        let close = (32.0 * s).round();
        self.icon_button(target, window.close, Icon::Close, card.right() - pad + 8.0 * s - close / 2.0, heading, close, 16.0 * s);

        let content_top = (card.y + header - 18.0 * s).round();
        let view_h = (card.bottom() - content_top - 12.0 * s).round();
        let (layer_w, layer_h) = (width.max(1.0) as u32, view_h.max(1.0) as u32);
        let mut layer = match self.scratch.take() {
            Some(pixmap) if pixmap.width() == layer_w && pixmap.height() == layer_h => pixmap,
            _ => Pixmap::new(layer_w, layer_h).expect("a settings pane has a size"),
        };
        layer.fill(Color::TRANSPARENT);
        let placement = Placement { x: content_x, y: content_top, clip: Area::new(content_x, content_top, width, view_h) };
        self.layer = Some(placement);
        SettingsPane { layer, placement, width, start: -scroll.value(), card }
    }

    pub fn settings_end(&mut self, target: &mut Pixmap, pane: SettingsPane, end: f32, scroll: &mut Scroll, scrollbar: C) -> bool {
        let s = self.scale;
        self.layer = None;
        canvas::blend_pixmap(target, &pane.layer, pane.placement.x as i32, pane.placement.y as i32, 1.0);
        let view_h = pane.placement.clip.h;
        let content = end - pane.start + 16.0 * s;
        let moved = scroll.limit(content - view_h);
        self.scrollbar(target, pane.card.right() - 6.0 * s, pane.placement.y, view_h, content, scroll, scrollbar);
        self.scratch = Some(pane.layer);
        moved
    }

    pub fn settings_group(&mut self, target: &mut Pixmap, y: f32, label: &str) -> f32 {
        let s = self.scale;
        self.text.draw(target, label, 0.0, y + 18.0 * s, SECONDARY_TEXT * s, Weight::Bold, ink(SECONDARY), 300.0 * s, Align::Left);
        42.0 * s
    }

    pub fn settings_row(&mut self, target: &mut Pixmap, y: f32, width: f32, title: &str, value: Option<&str>, control_w: f32) -> f32 {
        let s = self.scale;
        let height = if value.is_some() { 66.0 * s } else { 54.0 * s };
        let text_w = width - control_w - 16.0 * s;
        let title_y = if value.is_some() { y + 12.0 * s } else { y + 15.0 * s };
        self.text.draw(target, title, 0.0, title_y, ROW_TITLE * s, Weight::Regular, ink(1.0), text_w, Align::Left);
        if let Some(value) = value {
            self.text.draw(target, value, 0.0, y + 36.0 * s, 13.5 * s, Weight::Regular, ink(SECONDARY), text_w, Align::Left);
        }
        canvas::fill_rect(target, 0.0, (y + height).round() - 1.0, width, 1.0, ink(0.08));
        height
    }

    pub fn settings_wide_row(&mut self, target: &mut Pixmap, y: f32, width: f32, title: &str, value: Option<&str>, control_w: f32, control_h: f32) -> (f32, f32) {
        let s = self.scale;
        if width - control_w - 16.0 * s >= 130.0 * s {
            let height = self.settings_row(target, y, width, title, value, control_w);
            return (height, y + (height - control_h) / 2.0);
        }
        self.text.draw(target, title, 0.0, y + 12.0 * s, ROW_TITLE * s, Weight::Regular, ink(1.0), width, Align::Left);
        let mut top = 44.0 * s;
        if let Some(value) = value {
            self.text.draw(target, value, 0.0, y + 36.0 * s, 13.5 * s, Weight::Regular, ink(SECONDARY), width, Align::Left);
            top += 22.0 * s;
        }
        let height = top + control_h + 14.0 * s;
        canvas::fill_rect(target, 0.0, (y + height).round() - 1.0, width, 1.0, ink(0.08));
        (height, y + top)
    }

    pub fn settings_toggle(&mut self, target: &mut Pixmap, y: f32, width: f32, title: &str, value: Option<&str>, on: bool, control: C) -> f32 {
        let s = self.scale;
        let height = self.settings_row(target, y, width, title, value, SWITCH_WIDTH * s);
        self.switch(target, width - SWITCH_WIDTH * s, y + (height - SWITCH_HEIGHT * s) / 2.0, on, control);
        height
    }

    pub fn settings_choice(&mut self, target: &mut Pixmap, y: f32, width: f32, title: &str, value: Option<&str>, cell_w: f32, labels: &[&str], selected: Option<usize>, control: impl Fn(usize) -> C) -> f32 {
        let s = self.scale;
        let least = labels.iter().map(|label| self.text.measure(label, BUTTON_TEXT * s, Weight::Bold)).fold(0.0, f32::max) + 14.0 * s;
        let rows = if labels.len() > 3 && least * labels.len() as f32 > width { 2 } else { 1 };
        let per_row = labels.len().div_ceil(rows).max(1);
        let cell_w = if rows > 1 { width / per_row as f32 } else { (cell_w * s).min(width / per_row as f32) };
        let control_w = cell_w * per_row as f32;
        let step = SEGMENT_HEIGHT * s + 6.0 * s;
        let (height, control_y) = self.settings_wide_row(target, y, width, title, value, control_w, rows as f32 * step - 6.0 * s);
        for (row, cells) in labels.chunks(per_row).enumerate() {
            let first = row * per_row;
            let chosen = selected.and_then(|index| index.checked_sub(first)).filter(|index| *index < cells.len());
            self.segmented(target, width - control_w, control_y + row as f32 * step, cell_w, cells, chosen, |index| control(first + index));
        }
        height
    }

    pub fn settings_slider(&mut self, target: &mut Pixmap, y: f32, width: f32, title: &str, value: &str, fraction: f32, control: C) -> f32 {
        let s = self.scale;
        let (value_w, gap) = (52.0 * s, 12.0 * s);
        let control_w = value_w + gap + SLIDER_WIDTH * s + 8.0 * s;
        let (height, control_y) = self.settings_wide_row(target, y, width, title, None, control_w, 28.0 * s);
        let stacked = control_y > y + (height - 28.0 * s) / 2.0 + 1.0;
        let slider_w = if stacked { width - value_w - gap - 16.0 * s } else { SLIDER_WIDTH * s };
        let value_x = width - 8.0 * s - slider_w - gap - value_w;
        let middle = control_y + 14.0 * s;
        let value_y = self.text.top_for_middle(middle, 15.0 * s, Weight::Regular);
        self.text.draw(target, value, value_x, value_y, 15.0 * s, Weight::Regular, ink(SECONDARY), value_w, Align::Right);
        self.slider(target, width - slider_w - 8.0 * s, middle, slider_w, fraction, control);
        height
    }

    pub fn settings_buttons(&mut self, target: &mut Pixmap, y: f32, width: f32, title: &str, value: Option<&str>, buttons: &[(&str, bool, C)]) -> f32 {
        let s = self.scale;
        let gap = 8.0 * s;
        let total: f32 = buttons.iter().map(|(label, _, _)| self.button_width(label)).sum::<f32>() + gap * buttons.len().saturating_sub(1) as f32;
        let height = self.settings_row(target, y, width, title, value, total);
        let mut x = width - total;
        for (label, filled, control) in buttons {
            let area = self.button(target, x, y + (height - BUTTON_HEIGHT * s) / 2.0, label, *filled, *control);
            x += area.w + gap;
        }
        height
    }

    pub fn appearance_rows(&mut self, target: &mut Pixmap, mut y: f32, width: f32, appearance: &Appearance, control: impl Fn(AppearanceChoice) -> C + Copy) -> f32 {
        y += self.settings_group(target, y, "COLOURS");
        let mode = Some((appearance.color_mode as usize).min(2));
        y += self.settings_choice(target, y, width, "Mode", None, 92.0, &MODES, mode, move |index| control(AppearanceChoice::Mode(index)));
        let tint = Some((appearance.color_tint as usize).min(TINTS.len() - 1));
        y += self.settings_choice(target, y, width, "Tint", None, 80.0, &TINTS, tint, move |index| control(AppearanceChoice::Tint(index)));
        y += self.settings_group(target, y, "MOTION");
        let speed = Some((appearance.motion_speed as usize).min(2));
        y += self.settings_choice(target, y, width, "Speed", None, 92.0, &motion::SPEED_NAMES, speed, move |index| control(AppearanceChoice::Speed(index)));
        let curve = Some((appearance.motion_curve as usize).min(3));
        y += self.settings_choice(target, y, width, "Curve", None, 80.0, &motion::CURVE_NAMES, curve, move |index| control(AppearanceChoice::Curve(index)));
        y += self.settings_group(target, y, "SIZE");
        y += self.settings_choice(target, y, width, "Zoom (%)", None, 52.0, &ZOOM_LABELS, appearance.zoom_index(), move |index| control(AppearanceChoice::Zoom(index)));
        y += self.settings_buttons(target, y, width, "Reset appearance", None, &[("Reset", false, control(AppearanceChoice::Reset))]);
        y
    }

    pub fn about_rows(&mut self, target: &mut Pixmap, mut y: f32, width: f32, identity: &Identity) -> f32 {
        let s = self.scale;
        y += self.settings_group(target, y, "ABOUT");
        self.text.draw(target, identity.name, 0.0, y + 6.0 * s, WINDOW_TITLE * s, Weight::Bold, ink(1.0), width, Align::Left);
        let version = format!("Version {}", identity.version);
        self.text.draw(target, &version, 0.0, y + 40.0 * s, 14.5 * s, Weight::Regular, ink(SECONDARY), width, Align::Left);
        y += 72.0 * s;
        let byline = identity.byline();
        if !byline.is_empty() {
            self.text.draw(target, &byline, 0.0, y, 15.0 * s, Weight::Regular, ink(0.85), width, Align::Left);
            y += 44.0 * s;
        }
        y
    }

    pub fn update_row(&mut self, target: &mut Pixmap, y: f32, width: f32, identity: &Identity, status: &str, ready: Option<&str>, check: C, update: C) -> f32 {
        let value = match (ready, status) {
            (Some(version), _) => format!("v{version} ready"),
            (None, "") => format!("Version {}", identity.version),
            (None, status) => format!("Version {} ({status})", identity.version),
        };
        let button = if ready.is_some() { ("Update", true, update) } else { ("Check", false, check) };
        self.settings_buttons(target, y, width, "Check for updates", Some(&value), &[button])
    }

    pub fn release_list(&mut self, target: &mut Pixmap, mut y: f32, width: f32, releases: &[Release], current: &str, list: Option<&ReleaseList>, toggle: impl Fn(usize) -> C) -> f32 {
        let s = self.scale;
        if releases.is_empty() {
            return y + self.empty_line(target, 0.0, y, width, "No releases listed");
        }
        let tag_size = 11.5 * s;
        let tag_w = ["Update", "Bug fix"].iter().map(|tag| self.text.measure(tag, tag_size, Weight::Bold)).fold(0.0, f32::max) + 16.0 * s;
        let (line_x, tag_x) = (5.0 * s, 22.0 * s);
        let text_x = tag_x + tag_w + 12.0 * s;
        let text_w = width - text_x - 4.0 * s;
        let columns = (line_x, tag_x, tag_w, text_x, text_w, tag_size);
        for (index, release) in releases.iter().enumerate() {
            let open = list.map_or(1.0, |list| list.amount(&release.version, index));
            let control = toggle(index);
            let hovered = if list.is_some() { self.hover_amount(control) } else { 0.0 };
            if list.is_some() {
                let row = Area::new(-8.0 * s, y - 6.0 * s, width + 16.0 * s, 36.0 * s);
                if hovered > 0.0 {
                    canvas::fill_rounded_rect(target, row.x, row.y, row.w, row.h, 8.0 * s, ink(0.06 * hovered));
                }
                self.push_local(row, control);
            }
            let title = format!("v{}", release.version);
            let title_w = self.text.draw(target, &title, 0.0, y, 17.0 * s, Weight::Bold, ink(1.0), width, Align::Left);
            if release.version == current {
                let pill_w = self.text.measure("Current", tag_size, Weight::Bold) + 16.0 * s;
                let pill_x = title_w + 10.0 * s;
                canvas::fill_rounded_rect(target, pill_x, y + 2.0 * s, pill_w, 20.0 * s, 10.0 * s, ink(1.0));
                self.text.draw(target, "Current", pill_x, y + 5.0 * s, tag_size, Weight::Bold, paper(1.0), pill_w, Align::Center);
            }
            let chevron = if list.is_some() { 14.0 * s } else { 0.0 };
            if list.is_some() {
                draw_icon_turned(target, Icon::ChevronDown, width - chevron * 0.75, y + 12.0 * s, chevron, ink(mix(0.7, 1.0, hovered)), 180.0 * open);
            }
            let date = format_date(release.date);
            if !date.is_empty() {
                let room = width - if list.is_some() { chevron * 1.5 + 8.0 * s } else { 0.0 };
                self.text.draw(target, &date, 0.0, y + 3.0 * s, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), room, Align::Right);
            }
            y += 30.0 * s;
            if open > 0.001 {
                let laid: Vec<(bool, Vec<String>)> = release.lines().map(|note| (note.to_lowercase().starts_with("fix"), self.wrap_lines(note, 14.5 * s, text_w, Weight::Regular))).collect();
                let full: f32 = 6.0 * s + laid.iter().map(|(_, rows)| rows.len() as f32 * 21.0 * s + 9.0 * s).sum::<f32>();
                if open >= 0.999 {
                    self.release_notes(target, y + 6.0 * s, laid, columns);
                } else if let Some(mut part) = Pixmap::new(target.width(), (full * open).ceil().max(1.0) as u32) {
                    self.release_notes(&mut part, 6.0 * s, laid, columns);
                    let paint = PixmapPaint { opacity: open, ..Default::default() };
                    target.draw_pixmap(0, y.round() as i32, part.as_ref(), &paint, Transform::identity(), None);
                }
                y += full * open;
            }
            y += 6.0 * s;
            if index + 1 < releases.len() {
                canvas::fill_rect(target, 0.0, (y + 4.0 * s).round(), width, 1.0, ink(0.07));
                y += 16.0 * s;
            }
        }
        y
    }

    fn release_notes(&mut self, target: &mut Pixmap, mut y: f32, laid: Vec<(bool, Vec<String>)>, (line_x, tag_x, tag_w, text_x, text_w, tag_size): (f32, f32, f32, f32, f32, f32)) {
        let s = self.scale;
        let mut dots = Vec::with_capacity(laid.len());
        let mut next = y;
        for (_, rows) in &laid {
            dots.push(next + 10.0 * s);
            next += rows.len() as f32 * 21.0 * s + 9.0 * s;
        }
        if let (Some(first), Some(last)) = (dots.first(), dots.last()) {
            if last > first {
                canvas::fill_rect(target, (line_x - 0.75 * s).round(), first.round(), (1.5 * s).round().max(1.0), (last - first).round(), ink(0.16));
            }
        }
        for ((fix, rows), dot) in laid.into_iter().zip(dots) {
            canvas::fill_circle(target, line_x, dot, 4.5 * s, surface(17, 1.0));
            canvas::fill_circle(target, line_x, dot, 3.0 * s, ink(if fix { 0.55 } else { 0.85 }));
            let (fill, color, label) = if fix { (rgba(255, 176, 64, 0.16), crate::color::amber(1.0), "Bug fix") } else { (ink(0.10), ink(0.92), "Update") };
            canvas::fill_rounded_rect(target, tag_x, y + s, tag_w, 19.0 * s, 9.5 * s, fill);
            self.text.draw(target, label, tag_x, y + 4.0 * s, tag_size, Weight::Bold, color, tag_w, Align::Center);
            for row in rows {
                self.text.draw(target, &row, text_x, y, 14.5 * s, Weight::Regular, ink(0.88), text_w, Align::Left);
                y += 21.0 * s;
            }
            y += 9.0 * s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_stay_in_range_and_on_the_grid() {
        assert_eq!(zoom_changed(100, ZoomChange::In), 120);
        assert_eq!(zoom_changed(100, ZoomChange::Out), 80);
        assert_eq!(zoom_changed(200, ZoomChange::In), 200);
        assert_eq!(zoom_changed(60, ZoomChange::Out), 60);
        assert_eq!(zoom_changed(110, ZoomChange::In), 120);
        assert_eq!(zoom_changed(110, ZoomChange::Out), 100);
        assert_eq!(zoom_changed(500, ZoomChange::Out), 180);
        assert_eq!(zoom_changed(140, ZoomChange::Reset), 100);
    }
}
