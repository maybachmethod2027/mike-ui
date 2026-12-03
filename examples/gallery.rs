use mike_ui::canvas;
use mike_ui::clip;
use mike_ui::color::ink;
use mike_ui::harness::{self, Harness};
use mike_ui::icons::Icon;
use mike_ui::identity::Identity;
use mike_ui::motion::{Tween, MENU_IN, MENU_OUT, OVERLAY_IN, OVERLAY_OUT};
use mike_ui::releases::Release;
use mike_ui::settings::{Appearance, AppearanceChoice, ReleaseList, SettingsWindow, ZoomChange};
use mike_ui::shell::{self, App, Shell, WindowOptions};
use mike_ui::storage;
use mike_ui::text::{Align, Weight};
use mike_ui::text_edit::TextEdit;
use mike_ui::toasts::{ToastKind, Toasts};
use mike_ui::ui::{Area, Placement, Scroll, Ui, PAGE_TITLE, ROW_TITLE, SECONDARY, SECONDARY_TEXT};
use mike_ui::widgets::{Menu, Pill, SWITCH_WIDTH, WINDOW_BUTTON_HEIGHT};
use std::time::Instant;
use tiny_skia::Pixmap;
use winit::event::{KeyEvent, MouseButton};
use winit::event_loop::EventLoopProxy;
use winit::keyboard::{Key, NamedKey};

const SECTIONS: [&str; 3] = ["General", "Appearance", "About"];
const SECTION_ICONS: [Icon; 3] = [Icon::Settings, Icon::Picture, Icon::Program];
const MODES: [&str; 3] = ["Queue", "Shuffle", "Repeat"];
const FIRST_WORDS: [&str; 8] = ["Quiet", "Amber", "Paper", "Northern", "Glass", "Slow", "Copper", "Velvet"];
const SECOND_WORDS: [&str; 5] = ["Harbour", "Signal", "Orchard", "Meridian", "Lantern"];
const MENU_ITEMS: [Option<(&str, Control)>; 5] =
    [Some(("Play next", Control::MenuItem(0))), Some(("Add to queue", Control::MenuItem(1))), None, Some(("Copy link", Control::MenuItem(2))), Some(("Remove", Control::MenuItem(3)))];

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Minimize,
    Maximize,
    Close,
    Settings,
    Search,
    Play,
    Shuffle,
    Notify,
    Mode(usize),
    Volume,
    Row(usize),
    ListScroll,
    Veil,
    Card,
    CloseSettings,
    Section(usize),
    SettingsScroll,
    Appearance(AppearanceChoice),
    Compact,
    Check,
    Update,
    Release(usize),
    MenuCard,
    MenuItem(usize),
    ToastCard(u64),
    ToastButton(u64),
}

struct Row {
    title: String,
    detail: String,
    length: String,
    picture: Pixmap,
}

struct Gallery {
    ui: Ui<Control>,
    identity: Identity,
    appearance: Appearance,
    maximized: bool,
    started: Instant,
    search: TextEdit,
    search_shift: f32,
    searching: bool,
    compact: bool,
    mode: usize,
    volume: f32,
    rows: Vec<Row>,
    loading: bool,
    list: Scroll,
    grab: f32,
    settings_open: bool,
    overlay: Tween,
    section: usize,
    settings_scroll: Scroll,
    update_status: &'static str,
    releases: Vec<Release>,
    release_list: ReleaseList,
    menu_open: bool,
    menu_fade: Tween,
    menu_at: (f32, f32),
    menu_row: usize,
    toasts: Toasts<()>,
}

fn rows() -> Vec<Row> {
    (0..40usize)
        .map(|index| Row {
            title: format!("{} {}", FIRST_WORDS[index % FIRST_WORDS.len()], SECOND_WORDS[index * 3 % SECOND_WORDS.len()]),
            detail: format!("{} plays", 1200 + index * 317),
            length: format!("{}:{:02}", 2 + index % 4, index * 7 % 60),
            picture: harness::gradient(index as u64 + 1, 88),
        })
        .collect()
}

fn releases() -> Vec<Release> {
    let day = 86_400;
    let release = |version: &str, notes: &str, days: u64| Release { version: version.to_string(), notes: notes.to_string(), date: harness::NOW - days * day };
    vec![
        release("0.1.0", "Settings window with appearance, about and changelog\nToasts stack and slide\nFix menu flip at the window edge", 0),
        release("0.0.3", "Text fields select by word\nFix hover fade after a drag", 6),
        release("0.0.2", "Scroll bars drag by the thumb", 19),
        release("0.0.1", "First drawing code", 40),
    ]
}

impl Gallery {
    fn new(identity: Identity) -> Gallery {
        let appearance: Appearance = storage::load(&identity.data_folder().join("appearance.json"));
        let mut gallery = Gallery {
            ui: Ui::new(),
            identity,
            appearance,
            maximized: false,
            started: Instant::now(),
            search: TextEdit::new(String::new()),
            search_shift: 0.0,
            searching: false,
            compact: false,
            mode: 1,
            volume: 0.6,
            rows: rows(),
            loading: false,
            list: Scroll::default(),
            grab: 0.0,
            settings_open: false,
            overlay: Tween::settled(0.0),
            section: 0,
            settings_scroll: Scroll::default(),
            update_status: "",
            releases: releases(),
            release_list: ReleaseList::default(),
            menu_open: false,
            menu_fade: Tween::settled(0.0),
            menu_at: (0.0, 0.0),
            menu_row: 0,
            toasts: Toasts::default(),
        };
        if let Some(harness) = harness::get() {
            gallery.stage(harness);
        }
        gallery.appearance.apply();
        gallery
    }

    fn stage(&mut self, harness: &Harness) {
        if let Some((mode, tint)) = harness.colors {
            (self.appearance.color_mode, self.appearance.color_tint) = (mode, tint);
        }
        let scroll = match harness.state.as_str() {
            "settings" => {
                self.settings_open = true;
                self.overlay = Tween::settled(1.0);
                self.section = harness.section.unwrap_or(0).min(SECTIONS.len() - 1);
                &mut self.settings_scroll
            }
            _ => &mut self.list,
        };
        scroll.max = f32::MAX;
        scroll.jump(harness.scroll.unwrap_or(0.0));
        match harness.state.as_str() {
            "menu" => {
                self.menu_open = true;
                self.menu_fade = Tween::settled(1.0);
                self.menu_at = harness.cursor.unwrap_or((300.0, 260.0));
            }
            "toasts" => {
                self.toasts.done("Link copied");
                self.toasts.push("Upload failed (no connection)", ToastKind::Failed, Some(("Retry", ())));
                self.toasts.push("Version 0.2.0 ready", ToastKind::Notice, None);
                self.toasts.hold();
            }
            "empty" => self.search.set("zzz".to_string()),
            "loading" => self.loading = true,
            _ => {}
        }
    }

    fn save(&self) {
        storage::write_json_soon(&self.identity.data_folder().join("appearance.json"), &self.appearance);
    }

    fn shown(&self) -> Vec<usize> {
        let wanted = self.search.text.trim().to_lowercase();
        (0..self.rows.len()).filter(|&index| wanted.is_empty() || self.rows[index].title.to_lowercase().contains(&wanted)).collect()
    }

    fn open_settings(&mut self, open: bool) {
        self.settings_open = open;
        self.overlay.toward(if open { 1.0 } else { 0.0 }, if open { OVERLAY_IN } else { OVERLAY_OUT });
    }

    fn open_menu(&mut self, open: bool) {
        self.menu_open = open;
        self.menu_fade.toward(if open { 1.0 } else { 0.0 }, if open { MENU_IN } else { MENU_OUT });
    }

    fn scroll_of(&mut self, control: Control) -> &mut Scroll {
        if control == Control::SettingsScroll {
            &mut self.settings_scroll
        } else {
            &mut self.list
        }
    }

    fn drag_scroll(&mut self, control: Control) {
        let Some(track) = self.ui.scroll_track(control) else { return };
        let (cursor, grab) = (self.ui.cursor.1, self.grab);
        self.scroll_of(control).drag(&track, cursor, grab);
    }

    fn grab_scroll(&mut self, control: Control) {
        let Some(track) = self.ui.scroll_track(control) else { return };
        let cursor = self.ui.cursor.1;
        let on_thumb = cursor >= track.thumb_y && cursor < track.thumb_y + track.thumb_h;
        self.grab = if on_thumb { cursor - track.thumb_y } else { track.thumb_h / 2.0 };
        self.ui.dragging = Some(control);
        self.drag_scroll(control);
    }

    fn draw_bar(&mut self, frame: &mut Pixmap) {
        let ui = &mut self.ui;
        let s = ui.scale;
        let buttons = ui.window_buttons(frame, self.maximized, Control::Minimize, Control::Maximize, Control::Close);
        let middle = WINDOW_BUTTON_HEIGHT * s / 2.0;
        let text_y = ui.text.top_for_middle(middle, 14.0 * s, Weight::Bold);
        ui.text.draw(frame, self.identity.name, 16.0 * s, text_y, 14.0 * s, Weight::Bold, ink(0.9), buttons - 32.0 * s, Align::Left);
    }

    fn draw_page(&mut self, frame: &mut Pixmap) {
        let shown = self.shown();
        let ui = &mut self.ui;
        let s = ui.scale;
        let (x, width) = (32.0 * s, ui.width as f32 - 64.0 * s);
        let mut y = 52.0 * s;

        let title_w = ui.text.draw(frame, "Gallery", x, y, PAGE_TITLE * s, Weight::Bold, ink(1.0), width, Align::Left);
        let count = format!("{} songs", shown.len());
        ui.text.draw(frame, &count, x + title_w + 14.0 * s, y + 16.0 * s, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), 120.0 * s, Align::Left);
        let round = ui.round_button(frame, x + width - 40.0 * s, y, Control::Settings, Icon::Settings, self.settings_open);
        let field_w = (280.0 * s).min(width - title_w - 150.0 * s);
        let field = Area::new(round.x - 10.0 * s - field_w, y + 2.0 * s, field_w, 36.0 * s);
        ui.field(frame, field, &self.search, &mut self.search_shift, Control::Search, self.searching, Some(Icon::Search), "Search");
        y += 62.0 * s;

        let play = ui.button(frame, x, y, "Play", true, Control::Play);
        let shuffle = ui.button(frame, play.right() + 8.0 * s, y, "Shuffle", false, Control::Shuffle);
        ui.pill(frame, shuffle.right() + 8.0 * s, y + s, "Notify", Pill::Outlined, true, Control::Notify);
        let slider_w = (200.0 * s).min(width * 0.3);
        ui.slider(frame, x + width - slider_w, y + 17.0 * s, slider_w, self.volume, Control::Volume);
        y += 50.0 * s;
        let cell = (96.0 * s).min(width / MODES.len() as f32);
        ui.segmented(frame, x, y, cell, &MODES, Some(self.mode), Control::Mode);
        let label_y = ui.text.top_for_middle(y + 17.0 * s, 15.0 * s, Weight::Regular);
        ui.text.draw(frame, "Compact", x, label_y, 15.0 * s, Weight::Regular, ink(0.85), width - SWITCH_WIDTH * s - 12.0 * s, Align::Right);
        ui.switch(frame, x + width - SWITCH_WIDTH * s, y + 4.0 * s, self.compact, Control::Compact);
        y += 54.0 * s;

        let view = Area::new(x, y, width, ui.height as f32 - y);
        if self.loading {
            let seconds = if mike_ui::motion::still() { 0.0 } else { self.started.elapsed().as_secs_f32() };
            ui.skeleton_rows(frame, x, y, width, 4, seconds);
            return;
        }
        if shown.is_empty() {
            ui.empty_line(frame, x, y + 8.0 * s, width, "No matches");
            return;
        }
        let row_h = if self.compact { 44.0 } else { 56.0 } * s;
        let picture = row_h - 12.0 * s;
        let content = shown.len() as f32 * row_h + 16.0 * s;
        self.list.limit(content - view.h);
        let offset = self.list.value();
        clip::push_clip_faded(frame, view.x - 8.0 * s, view.y, view.w + 16.0 * s, view.h, 14.0 * s);
        ui.layer = Some(Placement { x: 0.0, y: 0.0, clip: view });
        for (position, &index) in shown.iter().enumerate() {
            let top = view.y + position as f32 * row_h - offset;
            if top + row_h < view.y || top > view.bottom() {
                continue;
            }
            let row = &self.rows[index];
            let control = Control::Row(index);
            let hovered = ui.hover_amount(control);
            if hovered > 0.0 {
                canvas::fill_rounded_rect(frame, x - 8.0 * s, top, width + 16.0 * s, row_h, 10.0 * s, ink(0.06 * hovered));
            }
            canvas::draw_image(frame, &row.picture, x, top + 6.0 * s, picture, picture, 6.0 * s);
            let text_x = x + picture + 14.0 * s;
            let text_w = width - picture - 80.0 * s;
            if self.compact {
                let text_y = ui.text.top_for_middle(top + row_h / 2.0, ROW_TITLE * s, Weight::Regular);
                ui.text.draw(frame, &row.title, text_x, text_y, ROW_TITLE * s, Weight::Regular, ink(1.0), text_w, Align::Left);
            } else {
                ui.text.draw(frame, &row.title, text_x, top + 9.0 * s, ROW_TITLE * s, Weight::Regular, ink(1.0), text_w, Align::Left);
                ui.text.draw(frame, &row.detail, text_x, top + 31.0 * s, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), text_w, Align::Left);
            }
            let length_y = ui.text.top_for_middle(top + row_h / 2.0, SECONDARY_TEXT * s, Weight::Regular);
            ui.text.draw(frame, &row.length, x, length_y, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), width - 4.0 * s, Align::Right);
            ui.push_local(Area::new(x - 8.0 * s, top, width + 16.0 * s, row_h), control);
        }
        ui.layer = None;
        clip::pop_clip();
        ui.scrollbar(frame, ui.width as f32 - 8.0 * s, view.y, view.h - 8.0 * s, content, &self.list, Control::ListScroll);
    }

    fn draw_settings(&mut self, frame: &mut Pixmap) {
        let amount = self.overlay.value();
        if amount <= 0.001 {
            return;
        }
        let mark = self.ui.controls.len();
        self.ui.veil(frame, 0.5 * amount, Control::Veil);
        if amount >= 0.999 {
            self.draw_settings_card(frame);
        } else if let Some(mut layer) = Pixmap::new(frame.width(), frame.height()) {
            self.draw_settings_card(&mut layer);
            canvas::blend_pixmap_scaled(frame, &layer, frame.width() as f32 / 2.0, frame.height() as f32 / 2.0, 0.96 + 0.04 * amount, amount);
        }
        if !self.settings_open {
            self.ui.controls.truncate(mark);
        }
    }

    fn draw_settings_card(&mut self, target: &mut Pixmap) {
        let ui = &mut self.ui;
        let window = SettingsWindow { title: "Settings", sections: &SECTIONS, icons: &SECTION_ICONS, selected: self.section, section: &Control::Section, close: Control::CloseSettings, background: Control::Card };
        let mut pane = ui.settings_begin(target, &window, &self.settings_scroll);
        let (width, mut y) = (pane.width, pane.start);
        let layer = &mut pane.layer;
        match self.section {
            0 => {
                y += ui.settings_group(layer, y, "LIST");
                y += ui.settings_toggle(layer, y, width, "Compact rows", None, self.compact, Control::Compact);
                y += ui.settings_choice(layer, y, width, "Play order", None, 96.0, &MODES, Some(self.mode), Control::Mode);
                let volume = format!("{}%", (self.volume * 100.0).round());
                y += ui.settings_slider(layer, y, width, "Volume", &volume, self.volume, Control::Volume);
                y += ui.settings_group(layer, y, "TOASTS");
                y += ui.settings_buttons(layer, y, width, "Sample toast", Some("Stacks at the bottom"), &[("Show", false, Control::Notify)]);
            }
            1 => y = ui.appearance_rows(layer, y, width, &self.appearance, Control::Appearance),
            _ => {
                y = ui.about_rows(layer, y, width, &self.identity);
                y += ui.update_row(layer, y, width, &self.identity, self.update_status, None, Control::Check, Control::Update);
                y += ui.settings_group(layer, y, "CHANGELOG");
                y = ui.release_list(layer, y + 6.0 * ui.scale, width, &self.releases, self.identity.version, Some(&self.release_list), Control::Release);
            }
        }
        ui.settings_end(target, pane, y, &mut self.settings_scroll, Control::SettingsScroll);
    }

    fn draw_menu(&mut self, frame: &mut Pixmap) {
        let title = self.rows.get(self.menu_row).map_or("", |row| row.title.as_str());
        let menu = Menu { x: self.menu_at.0, y: self.menu_at.1, title, items: &MENU_ITEMS, background: Control::MenuCard, open: self.menu_open, fade: self.menu_fade.value() };
        self.ui.menu(frame, &menu);
    }
}

impl App for Gallery {
    type Control = Control;
    type Event = ();

    fn ui(&mut self) -> &mut Ui<Control> {
        &mut self.ui
    }

    fn draw(&mut self, frame: &mut Pixmap) {
        self.draw_bar(frame);
        self.draw_page(frame);
        self.draw_settings(frame);
        self.draw_menu(frame);
        self.ui.toasts(frame, &mut self.toasts, Control::ToastCard, Control::ToastButton);
    }

    fn press(&mut self, control: Option<Control>, button: MouseButton, shell: &mut Shell<()>) {
        if self.menu_open {
            self.open_menu(false);
            if !matches!(control, Some(Control::MenuItem(_))) {
                return;
            }
        }
        if button == MouseButton::Right {
            if let Some(Control::Row(index)) = control {
                (self.menu_row, self.menu_at) = (index, self.ui.cursor);
                self.open_menu(true);
            }
            return;
        }
        self.searching = control == Some(Control::Search);
        let Some(control) = control else { return };
        match control {
            Control::Minimize => shell.minimize(),
            Control::Maximize => shell.toggle_maximized(),
            Control::Close => shell.exit(),
            Control::Settings => self.open_settings(!self.settings_open),
            Control::Veil | Control::CloseSettings => self.open_settings(false),
            Control::Search => {
                if let Some(area) = self.ui.area_of(Control::Search) {
                    let index = self.ui.field_index(area, &self.search, self.search_shift, true);
                    self.search.place(index, shell.modifiers.shift_key());
                }
            }
            Control::Play | Control::Row(_) => {}
            Control::Shuffle => self.mode = 1,
            Control::Notify => {
                self.toasts.push("Upload failed (no connection)", ToastKind::Failed, Some(("Retry", ())));
            }
            Control::Mode(index) => self.mode = index,
            Control::Volume => {
                self.ui.dragging = Some(Control::Volume);
                self.drag(Control::Volume, shell);
            }
            Control::ListScroll | Control::SettingsScroll => self.grab_scroll(control),
            Control::Section(index) => {
                self.section = index;
                self.settings_scroll.reset();
            }
            Control::Appearance(choice) => {
                self.appearance.choose(choice);
                self.save();
            }
            Control::Compact => self.compact = !self.compact,
            Control::Check => self.update_status = "up to date",
            Control::Release(index) => self.release_list.toggle(&self.releases[index].version, index),
            Control::MenuItem(2) => {
                mike_ui::clipboard::write(&self.rows[self.menu_row].title);
                self.toasts.done("Link copied");
            }
            Control::ToastCard(id) => self.toasts.dismiss(id),
            Control::ToastButton(id) => {
                if self.toasts.take_action(id).is_some() {
                    self.toasts.done("Uploaded");
                }
            }
            Control::Card | Control::Update | Control::MenuCard | Control::MenuItem(_) => {}
        }
    }

    fn drag(&mut self, control: Control, _shell: &mut Shell<()>) {
        match control {
            Control::Volume => self.volume = self.ui.slider_fraction(control).unwrap_or(self.volume),
            Control::ListScroll | Control::SettingsScroll => self.drag_scroll(control),
            _ => {}
        }
    }

    fn wheel(&mut self, pixels: f32, _shell: &mut Shell<()>) {
        if self.settings_open {
            self.settings_scroll.wheel(pixels);
        } else {
            self.list.wheel(pixels);
        }
    }

    fn key(&mut self, event: &KeyEvent, shell: &mut Shell<()>) {
        if event.logical_key == Key::Named(NamedKey::Escape) {
            if self.menu_open {
                self.open_menu(false);
            } else if self.settings_open {
                self.open_settings(false);
            } else {
                self.searching = false;
            }
        } else if self.searching && shell::edit_key(&mut self.search, event, shell.modifiers) {
            self.list.reset();
        }
    }

    fn tick(&mut self, shell: &mut Shell<()>) -> Option<Instant> {
        self.maximized = shell.maximized();
        self.toasts.wake()
    }

    fn animating(&self) -> bool {
        self.overlay.running() || self.menu_fade.running() || self.list.running() || self.settings_scroll.running() || self.release_list.running() || self.toasts.animating() || self.loading
    }

    fn editing(&self) -> bool {
        self.searching
    }

    fn zoom(&self) -> f32 {
        self.appearance.scale(1.0)
    }

    fn zooms(&self) -> bool {
        true
    }

    fn zoom_change(&mut self, change: ZoomChange, _shell: &mut Shell<()>) {
        if self.appearance.zoom_change(change) {
            self.save();
        }
    }

    fn passive(&self, control: Control) -> bool {
        matches!(control, Control::Veil | Control::Card | Control::MenuCard | Control::Row(_))
    }
}

fn main() {
    if harness::variable("STATE").is_some() || harness::variable("SHOT").is_some() || harness::variable("BENCH").is_some() {
        harness::enable();
    }
    let identity = mike_ui::identity!("Mike UI Gallery");
    shell::run(identity, WindowOptions::default(), |_: EventLoopProxy<()>| Gallery::new(identity));
}
