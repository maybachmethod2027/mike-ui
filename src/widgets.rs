use crate::canvas;
use crate::color::{ink, paper, rgba, shade, surface};
use crate::icons::{draw_icon, Icon};
use crate::motion::mix;
use crate::text::{Align, Weight};
use crate::text_edit::TextEdit;
use crate::ui::{Area, Scroll, ScrollTrack, Ui, BAR_HEIGHT, BUTTON_HEIGHT, BUTTON_TEXT, PILL_HEIGHT, SECONDARY};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

pub const SWITCH_WIDTH: f32 = 46.0;
pub const SWITCH_HEIGHT: f32 = 26.0;
pub const SEGMENT_HEIGHT: f32 = 34.0;
pub const SLIDER_WIDTH: f32 = 200.0;
pub const FIELD_TEXT: f32 = 15.0;
pub const WINDOW_BUTTON_WIDTH: f32 = 46.0;
pub const WINDOW_BUTTON_HEIGHT: f32 = 32.0;
pub const MENU_WIDTH: f32 = 230.0;
pub const MENU_ITEM_HEIGHT: f32 = 34.0;
pub const MENU_DIVIDER: f32 = 9.0;
pub const MENU_HEADER: f32 = 32.0;
pub const CLOSE_RED: (u8, u8, u8) = (232, 17, 35);

#[derive(Clone, Copy, PartialEq)]
pub enum Pill {
    Filled,
    Outlined,
}

pub struct Menu<'a, C> {
    pub x: f32,
    pub y: f32,
    pub title: &'a str,
    pub items: &'a [Option<(&'a str, C)>],
    pub background: C,
    pub open: bool,
    pub fade: f32,
}

impl<C: Copy + PartialEq> Ui<C> {
    pub fn button_width(&self, label: &str) -> f32 {
        self.text.measure(label, BUTTON_TEXT * self.scale, Weight::Bold) + 32.0 * self.scale
    }

    pub fn button(&mut self, target: &mut Pixmap, x: f32, y: f32, label: &str, filled: bool, control: C) -> Area {
        let s = self.scale;
        let hovered = self.hover_amount(control);
        let (w, h) = (self.button_width(label), BUTTON_HEIGHT * s);
        let text_y = self.text.top_for_middle(y + h / 2.0, BUTTON_TEXT * s, Weight::Bold);
        if filled {
            canvas::fill_rounded_rect(target, x, y, w, h, h / 2.0, ink(mix(0.92, 1.0, hovered)));
            self.text.draw(target, label, x, text_y, BUTTON_TEXT * s, Weight::Bold, paper(1.0), w, Align::Center);
        } else {
            canvas::fill_rounded_rect(target, x, y, w, h, h / 2.0, ink(mix(0.06, 0.14, hovered)));
            canvas::stroke_lit_rounded_rect(target, x, y, w, h, h / 2.0, 1.0, mix(0.22, 0.40, hovered));
            self.text.draw(target, label, x, text_y, BUTTON_TEXT * s, Weight::Bold, ink(1.0), w, Align::Center);
        }
        let area = Area::new(x, y, w, h);
        self.push_local(area, control);
        area
    }

    pub fn pill_width(&self, label: &str) -> f32 {
        self.text.measure(label, BUTTON_TEXT * self.scale, Weight::Bold) + 36.0 * self.scale
    }

    pub fn pill(&mut self, target: &mut Pixmap, x: f32, y: f32, label: &str, style: Pill, enabled: bool, control: C) -> Area {
        let s = self.scale;
        let hovered = if enabled { self.hover_amount(control) } else { 0.0 };
        let (w, h) = (self.pill_width(label), PILL_HEIGHT * s);
        let text_y = self.text.top_for_middle(y + h / 2.0, BUTTON_TEXT * s, Weight::Bold);
        let color = match style {
            Pill::Filled => {
                canvas::fill_rounded_rect(target, x, y, w, h, h / 2.0, ink(if enabled { mix(0.92, 1.0, hovered) } else { 0.35 }));
                paper(1.0)
            }
            Pill::Outlined => {
                canvas::fill_rounded_rect(target, x, y, w, h, h / 2.0, shade(mix(0.30, 0.45, hovered)));
                canvas::stroke_lit_rounded_rect(target, x, y, w, h, h / 2.0, s, if enabled { mix(0.40, 0.62, hovered) } else { 0.20 });
                ink(if enabled { mix(0.92, 1.0, hovered) } else { 0.45 })
            }
        };
        self.text.draw(target, label, x, text_y, BUTTON_TEXT * s, Weight::Bold, color, w, Align::Center);
        let area = Area::new(x, y, w, h);
        if enabled {
            self.push_local(area, control);
        }
        area
    }

    pub fn bar_pill(&mut self, target: &mut Pixmap, edge: f32, top: f32, from_right: bool, control: C, lead: Option<Icon>, label: &str, trail: Option<Icon>, open: bool) -> Area {
        let s = self.scale;
        let label_w = self.text.measure(label, 15.0 * s, Weight::Bold);
        let lead_w = if lead.is_some() { 32.0 * s } else { 0.0 };
        let trail_gap = if label.is_empty() { 4.0 * s } else { 12.0 * s };
        let trail_w = match (trail, label.is_empty()) {
            (None, _) => 0.0,
            (Some(_), true) => 12.0 * s,
            (Some(_), false) => 22.0 * s,
        };
        let end_pad = match (trail, label.is_empty()) {
            (None, _) => 18.0 * s,
            (Some(_), true) => 8.0 * s,
            (Some(_), false) => 12.0 * s,
        };
        let w = (14.0 * s + lead_w + label_w + trail_w + end_pad).round();
        let (x, y, h) = ((if from_right { edge - w } else { edge }).round(), top.round(), (BAR_HEIGHT * s).round());
        let hovered = self.hover_amount(control);
        let fill = if open { ink(0.18) } else { shade(mix(0.34, 0.50, hovered)) };
        canvas::fill_rounded_rect(target, x, y, w, h, h / 2.0, fill);
        canvas::stroke_lit_rounded_rect(target, x, y, w, h, h / 2.0, 1.0, if open { 0.26 } else { mix(0.14, 0.26, hovered) });
        let color = if open { ink(1.0) } else { ink(mix(0.88, 1.0, hovered)) };
        let mut cursor = x + 14.0 * s;
        if let Some(icon) = lead {
            draw_icon(target, icon, cursor + 10.0 * s, y + h / 2.0, 20.0 * s, color);
            cursor += lead_w;
        }
        let text_y = self.text.top_for_middle(y + h / 2.0, 15.0 * s, Weight::Bold);
        self.text.draw(target, label, cursor, text_y, 15.0 * s, Weight::Bold, color, label_w + 2.0, Align::Left);
        if let Some(icon) = trail {
            draw_icon(target, icon, cursor + label_w + trail_gap, y + h / 2.0, 16.0 * s, color);
        }
        let area = Area::new(x, y, w, h);
        self.push_local(area, control);
        area
    }

    pub fn round_button(&mut self, target: &mut Pixmap, x: f32, y: f32, control: C, icon: Icon, open: bool) -> Area {
        let s = self.scale;
        let (x, y, d) = (x.round(), y.round(), (BAR_HEIGHT * s).round());
        let hovered = self.hover_amount(control);
        let fill = if open { ink(0.18) } else { shade(mix(0.34, 0.50, hovered)) };
        canvas::fill_circle(target, x + d / 2.0, y + d / 2.0, d / 2.0, fill);
        canvas::stroke_lit_rounded_rect(target, x, y, d, d, d / 2.0, 1.0, if open { 0.26 } else { mix(0.14, 0.26, hovered) });
        draw_icon(target, icon, x + d / 2.0, y + d / 2.0, 20.0 * s, if open { ink(1.0) } else { ink(mix(0.88, 1.0, hovered)) });
        let area = Area::new(x, y, d, d);
        self.push_local(area, control);
        area
    }

    pub fn icon_button(&mut self, target: &mut Pixmap, control: C, icon: Icon, cx: f32, cy: f32, diameter: f32, icon_size: f32) -> Area {
        let hovered = self.hover_amount(control);
        if hovered > 0.0 {
            canvas::fill_circle(target, cx, cy, diameter / 2.0, ink(0.10 * hovered));
        }
        draw_icon(target, icon, cx, cy, icon_size, ink(mix(0.72, 1.0, hovered)));
        let area = Area::new(cx - diameter / 2.0, cy - diameter / 2.0, diameter, diameter);
        self.push_local(area, control);
        area
    }

    pub fn toggle_button(&mut self, target: &mut Pixmap, control: C, icon: Icon, cx: f32, cy: f32, diameter: f32, icon_size: f32, on: bool) -> Area {
        if on {
            canvas::fill_circle(target, cx, cy, diameter / 2.0, ink(0.16));
        }
        self.icon_button(target, control, icon, cx, cy, diameter, icon_size)
    }

    pub fn switch(&mut self, target: &mut Pixmap, x: f32, y: f32, on: bool, control: C) -> Area {
        let s = self.scale;
        let hovered = self.hover_amount(control);
        let (w, h) = (SWITCH_WIDTH * s, SWITCH_HEIGHT * s);
        let fill = if on { ink(mix(0.86, 0.96, hovered)) } else { ink(mix(0.18, 0.26, hovered)) };
        canvas::fill_rounded_rect(target, x, y, w, h, h / 2.0, fill);
        let knob_x = if on { x + w - h / 2.0 } else { x + h / 2.0 };
        canvas::fill_circle(target, knob_x, y + h / 2.0, 10.0 * s, if on { paper(1.0) } else { ink(0.9) });
        let area = Area::new(x, y, w, h);
        self.push_local(area, control);
        area
    }

    pub fn segmented(&mut self, target: &mut Pixmap, x: f32, y: f32, cell_w: f32, labels: &[&str], selected: Option<usize>, control: impl Fn(usize) -> C) -> Area {
        let s = self.scale;
        let (w, h) = (cell_w * labels.len() as f32, SEGMENT_HEIGHT * s);
        canvas::stroke_rounded_rect(target, x, y, w, h, 9.0 * s, 1.0, ink(0.18));
        for (i, label) in labels.iter().enumerate() {
            let is_selected = selected == Some(i);
            let hovered = self.hover_amount(control(i));
            let cell_x = x + i as f32 * cell_w;
            if is_selected || hovered > 0.0 {
                let fill = if is_selected { 0.18 } else { 0.07 * hovered };
                canvas::fill_rounded_rect(target, cell_x + 3.0 * s, y + 3.0 * s, cell_w - 6.0 * s, h - 6.0 * s, 7.0 * s, ink(fill));
            }
            let (weight, color) = if is_selected { (Weight::Bold, ink(1.0)) } else { (Weight::Regular, ink(0.75)) };
            let text_y = self.text.top_for_middle(y + h / 2.0, BUTTON_TEXT * s, weight);
            self.text.draw(target, label, cell_x, text_y, BUTTON_TEXT * s, weight, color, cell_w, Align::Center);
            self.push_local(Area::new(cell_x, y, cell_w, h), control(i));
        }
        Area::new(x, y, w, h)
    }

    pub fn slider(&mut self, target: &mut Pixmap, x: f32, cy: f32, w: f32, fraction: f32, control: C) -> Area {
        let s = self.scale;
        let fraction = fraction.clamp(0.0, 1.0);
        let active = self.active_amount(control);
        canvas::fill_rounded_rect(target, x, cy - 2.0 * s, w, 4.0 * s, 2.0 * s, ink(0.18));
        canvas::fill_rounded_rect(target, x, cy - 2.0 * s, w * fraction, 4.0 * s, 2.0 * s, ink(0.85));
        canvas::fill_circle(target, x + w * fraction, cy, mix(7.0, 8.0, active) * s, ink(1.0));
        let area = Area::new(x - 8.0 * s, cy - 14.0 * s, w + 16.0 * s, 28.0 * s);
        self.push_local(area, control);
        area
    }

    pub fn slider_fraction(&self, control: C) -> Option<f32> {
        let area = self.area_of(control)?;
        let inset = 8.0 * self.scale;
        Some(((self.cursor.0 - area.x - inset) / (area.w - 2.0 * inset).max(1.0)).clamp(0.0, 1.0))
    }

    pub fn progress(&mut self, target: &mut Pixmap, x: f32, cy: f32, w: f32, fraction: f32) {
        let s = self.scale;
        canvas::fill_rounded_rect(target, x, cy - 2.0 * s, w, 4.0 * s, 2.0 * s, ink(0.18));
        canvas::fill_rounded_rect(target, x, cy - 2.0 * s, w * fraction.clamp(0.0, 1.0), 4.0 * s, 2.0 * s, ink(0.85));
    }

    pub fn scrollbar(&mut self, target: &mut Pixmap, right: f32, top: f32, height: f32, content: f32, scroll: &Scroll, control: C) {
        let max = (content - height).max(0.0);
        if max <= 0.0 {
            return;
        }
        let s = self.scale;
        let thumb_h = (height * height / content).max(28.0 * s).min(height);
        let thumb_y = top + scroll.value() / max * (height - thumb_h);
        let active = self.active_amount(control);
        let w = mix(6.0, 9.0, active) * s;
        let x = right - w;
        canvas::fill_rounded_rect(target, x, thumb_y, w, thumb_h, w / 2.0, ink(mix(0.42, 0.85, active)));
        let hit_w = 20.0 * s;
        self.push(Area::new(right + 4.0 * s - hit_w, top, hit_w, height), control);
        self.scroll_tracks.push(ScrollTrack { control, top, height, thumb_y, thumb_h, max });
    }

    pub fn field(&mut self, target: &mut Pixmap, area: Area, edit: &TextEdit, shift: &mut f32, control: C, focused: bool, icon: Option<Icon>, placeholder: &str) {
        let s = self.scale;
        let hovered = self.hover_amount(control);
        canvas::fill_rounded_rect(target, area.x, area.y, area.w, area.h, 10.0 * s, ink(if focused { 0.12 } else { mix(0.08, 0.10, hovered) }));
        let border = if focused { ink(0.55) } else { ink(mix(0.16, 0.24, hovered)) };
        canvas::stroke_rounded_rect(target, area.x, area.y, area.w, area.h, 10.0 * s, 1.0, border);
        if let Some(icon) = icon {
            draw_icon(target, icon, area.x + 22.0 * s, area.y + area.h / 2.0, 18.0 * s, ink(SECONDARY));
        }
        self.push_local(area, control);

        let size = FIELD_TEXT * s;
        let inset = if icon.is_some() { 40.0 } else { 14.0 } * s;
        let (text_x, text_w, line_h) = (area.x + inset, area.w - inset - 12.0 * s, 24.0 * s);
        let text_y = area.y + (area.h - line_h) / 2.0;
        let caret_x = self.text.measure(&edit.text[..edit.caret], size, Weight::Regular);
        let total = self.text.measure(&edit.text, size, Weight::Regular);
        if caret_x - *shift > text_w - 2.0 * s {
            *shift = caret_x - text_w + 2.0 * s;
        }
        if caret_x < *shift {
            *shift = caret_x;
        }
        *shift = shift.min((total - text_w + 2.0 * s).max(0.0)).max(0.0);

        if edit.text.is_empty() {
            self.text.draw(target, placeholder, text_x, text_y + 2.0 * s, size, Weight::Regular, ink(SECONDARY), text_w, Align::Left);
            if !focused {
                return;
            }
        }
        crate::clip::push_clip(target, text_x, text_y, text_w, line_h);
        let (start, end) = edit.selection();
        if focused && edit.has_selection() {
            let from = self.text.measure(&edit.text[..start], size, Weight::Regular) - *shift;
            let to = self.text.measure(&edit.text[..end], size, Weight::Regular) - *shift;
            let left = (text_x + from).round();
            let top = (text_y + s).round();
            let width = ((text_x + to).round() - left).max(1.0);
            let height = (line_h - 2.0 * s).round().max(1.0);
            canvas::fill_rect(target, left, top, width, height, ink(0.26));
        }
        self.text.draw(target, &edit.text, text_x - *shift, text_y + 2.0 * s, size, Weight::Regular, ink(1.0), f32::MAX, Align::Left);
        if focused && !edit.has_selection() && self.caret_visible {
            let caret_left = (text_x + (caret_x - *shift).max(0.0)).round();
            let caret_top = (text_y + 2.0 * s).round();
            let caret_width = (1.5 * s).round().max(1.0);
            let caret_height = (line_h - 4.0 * s).round().max(1.0);
            canvas::fill_rect(target, caret_left, caret_top, caret_width, caret_height, ink(0.95));
        }
        crate::clip::pop_clip();
    }

    pub fn field_index(&self, area: Area, edit: &TextEdit, shift: f32, icon: bool) -> usize {
        let inset = if icon { 40.0 } else { 14.0 } * self.scale;
        self.text.index_at(&edit.text, FIELD_TEXT * self.scale, Weight::Regular, self.cursor.0 - area.x - inset + shift)
    }

    pub fn window_buttons(&mut self, target: &mut Pixmap, maximized: bool, minimize: C, maximize: C, close: C) -> f32 {
        let s = self.scale;
        let (w, h) = (WINDOW_BUTTON_WIDTH * s, WINDOW_BUTTON_HEIGHT * s);
        let buttons = [(minimize, Icon::WindowMinimize), (maximize, if maximized { Icon::WindowRestore } else { Icon::WindowMaximize }), (close, Icon::Close)];
        let left = self.width as f32 - 3.0 * w;
        let mut x = left;
        for (control, icon) in buttons {
            let hovered = self.hover_amount(control);
            if hovered > 0.0 {
                let fill = if control == close { rgba(CLOSE_RED.0, CLOSE_RED.1, CLOSE_RED.2, hovered) } else { ink(0.10 * hovered) };
                canvas::fill_rect(target, x, 0.0, w, h, fill);
            }
            let color = if control == close && hovered > 0.5 { crate::color::pure_white(1.0) } else { ink(mix(0.80, 1.0, hovered)) };
            draw_icon(target, icon, x + w / 2.0, h / 2.0, 16.0 * s, color);
            self.push(Area::new(x, 0.0, w, h), control);
            x += w;
        }
        left
    }

    pub fn veil(&mut self, target: &mut Pixmap, alpha: f32, control: C) {
        canvas::darken(target, alpha);
        self.push(self.window(), control);
    }

    pub fn card(&mut self, target: &mut Pixmap, area: Area, radius: f32, level: u8, control: C) {
        let s = self.scale;
        canvas::draw_soft_shadow(target, area.x, area.y + 14.0 * s, area.w, area.h, radius, 48.0 * s, 0.5);
        let glass = crate::color::glass();
        if glass < 1.0 {
            canvas::clear_rounded_rect(target, area.x, area.y, area.w, area.h, radius);
        }
        canvas::fill_rounded_rect(target, area.x, area.y, area.w, area.h, radius, surface(level, glass));
        canvas::stroke_rounded_rect(target, area.x, area.y, area.w, area.h, radius, 1.0, ink(0.10));
        self.push(area, control);
    }

    pub fn centered_card(&self, width: f32, height: f32) -> Area {
        let s = self.scale;
        let (window_w, window_h) = (self.width as f32, self.height as f32);
        let w = (width * s).min(window_w - 32.0 * s);
        let h = (height * s).min(window_h - 32.0 * s);
        Area::new(((window_w - w) / 2.0).round(), ((window_h - h) / 2.0).round(), w.round(), h.round())
    }

    pub fn close_button(&mut self, target: &mut Pixmap, cx: f32, cy: f32, control: C) -> Area {
        let s = self.scale;
        self.icon_button(target, control, Icon::Close, cx, cy, 40.0 * s, 22.0 * s)
    }

    pub fn menu_size(&self, title: &str, items: &[Option<(&str, C)>]) -> (f32, f32) {
        let body: f32 = items.iter().map(|item| if item.is_some() { MENU_ITEM_HEIGHT } else { MENU_DIVIDER }).sum();
        let header = if title.is_empty() { 6.0 } else { MENU_HEADER };
        (MENU_WIDTH * self.scale, (header + body + 6.0) * self.scale)
    }

    pub fn menu(&mut self, target: &mut Pixmap, menu: &Menu<C>) {
        if menu.fade <= 0.001 {
            return;
        }
        let s = self.scale;
        let (w, h) = self.menu_size(menu.title, menu.items);
        let header = if menu.title.is_empty() { 6.0 } else { MENU_HEADER };
        let margin = 8.0 * s;
        let x = if menu.x + w > self.width as f32 - margin { menu.x - w } else { menu.x }.max(margin);
        let y = if menu.y + h > self.height as f32 - margin { menu.y - h } else { menu.y }.max(margin);
        let draw_body = |ui: &mut Self, destination: &mut Pixmap, origin_x: f32, origin_y: f32, areas: &mut Vec<(Area, C)>| {
            canvas::draw_soft_shadow(destination, origin_x, origin_y + 8.0 * s, w, h, 12.0 * s, 28.0 * s, 0.45);
            canvas::fill_rounded_rect(destination, origin_x, origin_y, w, h, 12.0 * s, surface(22, 0.97));
            canvas::stroke_rounded_rect(destination, origin_x, origin_y, w, h, 12.0 * s, 1.0, ink(0.10));
            if !menu.title.is_empty() {
                ui.text.draw(destination, menu.title, origin_x + 14.0 * s, origin_y + 9.0 * s, 13.0 * s, Weight::Regular, ink(SECONDARY), w - 28.0 * s, Align::Left);
            }
            let mut item_y = header * s;
            for item in menu.items {
                let Some((label, control)) = item else {
                    canvas::fill_rect(destination, origin_x + 8.0 * s, origin_y + item_y + MENU_DIVIDER * s / 2.0, w - 16.0 * s, 1.0, ink(0.08));
                    item_y += MENU_DIVIDER * s;
                    continue;
                };
                let hovered = if menu.open { ui.hover_amount(*control) } else { 0.0 };
                let (row_x, row_w, row_h) = (6.0 * s, w - 12.0 * s, MENU_ITEM_HEIGHT * s);
                if hovered > 0.0 {
                    canvas::fill_rounded_rect(destination, origin_x + row_x, origin_y + item_y, row_w, row_h, 8.0 * s, ink(0.09 * hovered));
                }
                let text_y = ui.text.top_for_middle(origin_y + item_y + row_h / 2.0, 15.0 * s, Weight::Regular);
                ui.text.draw(destination, label, origin_x + 16.0 * s, text_y, 15.0 * s, Weight::Regular, ink(mix(0.90, 1.0, hovered)), w - 32.0 * s, Align::Left);
                areas.push((Area::new(x + row_x, y + item_y, row_w, row_h), *control));
                item_y += row_h;
            }
        };
        let mut areas = Vec::new();
        if menu.fade >= 0.999 {
            draw_body(self, target, x, y, &mut areas);
        } else {
            let pad = 52.0 * s;
            let Some(mut layer) = Pixmap::new((w + 2.0 * pad).ceil() as u32, (h + 2.0 * pad).ceil() as u32) else { return };
            draw_body(self, &mut layer, pad, pad, &mut areas);
            let grow = 0.90 + 0.10 * menu.fade;
            let transform = Transform::from_row(grow, 0.0, 0.0, grow, menu.x * (1.0 - grow), menu.y * (1.0 - grow));
            let paint = PixmapPaint { opacity: menu.fade, ..Default::default() };
            target.draw_pixmap((x - pad).round() as i32, (y - pad).round() as i32, layer.as_ref(), &paint, transform, None);
        }
        if menu.open {
            self.push(Area::new(x, y, w, h), menu.background);
            self.controls.extend(areas);
        }
    }

    pub fn skeleton_rows(&mut self, target: &mut Pixmap, x: f32, y: f32, width: f32, rows: usize, seconds: f32) -> f32 {
        let s = self.scale;
        let row_h = 56.0 * s;
        for row in 0..rows.min(4) {
            let phase = (seconds * 1.6 - row as f32 * 0.35).sin() * 0.5 + 0.5;
            let alpha = mix(0.05, 0.11, phase);
            let top = y + row as f32 * row_h;
            canvas::fill_rounded_rect(target, x, top + 6.0 * s, 44.0 * s, 44.0 * s, 6.0 * s, ink(alpha));
            canvas::fill_rounded_rect(target, x + 58.0 * s, top + 12.0 * s, (width * 0.42).min(320.0 * s), 12.0 * s, 6.0 * s, ink(alpha));
            canvas::fill_rounded_rect(target, x + 58.0 * s, top + 32.0 * s, (width * 0.26).min(200.0 * s), 10.0 * s, 5.0 * s, ink(alpha * 0.8));
        }
        rows.min(4) as f32 * row_h
    }

    pub fn empty_line(&mut self, target: &mut Pixmap, x: f32, y: f32, width: f32, text: &str) -> f32 {
        let s = self.scale;
        self.text.draw(target, text, x, y, 15.0 * s, Weight::Regular, ink(SECONDARY), width, Align::Left);
        30.0 * s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_draws_caret_and_selection_without_hairline_panic() {
        for scale in [1.0f32, 1.25, 1.5, 2.0] {
            let mut ui = Ui::<u8>::new();
            ui.scale = scale;
            let mut frame = Pixmap::new(400, 120).unwrap();
            let mut edit = TextEdit::new(String::new());
            let mut shift = 0.0f32;
            let area = Area::new(20.0 * scale, 20.0 * scale, 240.0 * scale, 38.0 * scale);
            for digit in ["4", "8", "2", "9", "1", "7"] {
                edit.insert(digit);
                ui.begin_frame();
                ui.field(&mut frame, area, &edit, &mut shift, 1, true, None, "code");
            }
            edit.select_all();
            ui.begin_frame();
            ui.field(&mut frame, area, &edit, &mut shift, 1, true, None, "code");
        }
    }
}
