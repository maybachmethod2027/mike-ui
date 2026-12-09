use crate::canvas;
use crate::clip;
use crate::clipboard;
use crate::color::{light, surface};
use crate::harness::{self, Harness};
use crate::icons;
use crate::identity::Identity;
use crate::platform;
use crate::settings::ZoomChange;
use crate::present;
use crate::text_edit::{EditKey, TextEdit};
use crate::ui::Ui;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tiny_skia::{Color, Pixmap};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorGrabMode, CursorIcon, Fullscreen, Window, WindowId};

pub const CARET_BLINK: Duration = Duration::from_millis(530);
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);
pub const CAPTION_HEIGHT: f32 = 40.0;
pub const WHEEL_LINE: f32 = 100.0;
const CLOAKED_POLL: Duration = Duration::from_millis(250);
const MAX_ADAPTIVE_FRAME: Duration = Duration::from_millis(66);

#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub size: (f32, f32),
    pub least: (f32, f32),
    pub frameless: bool,
    pub icon_png: Option<&'static [u8]>,
}

impl Default for WindowOptions {
    fn default() -> WindowOptions {
        WindowOptions { size: (1180.0, 780.0), least: (560.0, 600.0), frameless: true, icon_png: None }
    }
}

pub struct Shell<E: 'static> {
    pub window: Rc<Window>,
    pub proxy: EventLoopProxy<E>,
    pub modifiers: ModifiersState,
    pub display_scale: f32,
    pub focused: bool,
    stale: bool,
    quit: bool,
}

impl<E: 'static> Shell<E> {
    pub fn request_redraw(&mut self) {
        self.stale = true;
        self.window.request_redraw();
    }

    pub fn exit(&mut self) {
        self.quit = true;
    }

    pub fn minimize(&self) {
        self.window.set_minimized(true);
    }

    pub fn toggle_maximized(&self) {
        self.window.set_maximized(!self.window.is_maximized());
    }

    pub fn maximized(&self) -> bool {
        self.window.is_maximized()
    }

    pub fn toggle_fullscreen(&self) {
        let next = match self.window.fullscreen() {
            Some(_) => None,
            None => Some(Fullscreen::Borderless(self.window.current_monitor())),
        };
        self.window.set_fullscreen(next);
    }

    pub fn dark_title(&self) {
        platform::dark_mode(&self.window, !light());
    }

    pub fn set_cursor_visible(&self, visible: bool) {
        self.window.set_cursor_visible(visible);
    }

    pub fn set_cursor_grab(&self, locked: bool) -> bool {
        if !locked {
            return self.window.set_cursor_grab(CursorGrabMode::None).is_ok();
        }
        self.window.set_cursor_grab(CursorGrabMode::Locked).is_ok() || self.window.set_cursor_grab(CursorGrabMode::Confined).is_ok()
    }
}

pub fn edit_key(edit: &mut TextEdit, event: &KeyEvent, modifiers: ModifiersState) -> bool {
    let (word, extend) = (modifiers.control_key(), modifiers.shift_key());
    let key = match &event.logical_key {
        Key::Named(NamedKey::ArrowLeft) => EditKey::Left,
        Key::Named(NamedKey::ArrowRight) => EditKey::Right,
        Key::Named(NamedKey::Home) => EditKey::Home,
        Key::Named(NamedKey::End) => EditKey::End,
        Key::Named(NamedKey::Backspace) => EditKey::Backspace,
        Key::Named(NamedKey::Delete) => EditKey::Delete,
        Key::Character(letter) if word => {
            match letter.to_lowercase().as_str() {
                "a" => edit.select_all(),
                "c" => clipboard::write(edit.selected_text()),
                "x" => {
                    clipboard::write(edit.selected_text());
                    edit.delete_selection();
                }
                "v" => edit.insert(&clipboard::read().unwrap_or_default()),
                _ => return false,
            }
            return true;
        }
        _ => {
            let typed = event.text.as_ref().filter(|text| !modifiers.alt_key() && text.chars().any(|letter| !letter.is_control()));
            return typed.is_some_and(|text| {
                edit.insert(text);
                true
            });
        }
    };
    edit.key(key, word, extend);
    true
}

pub fn zoom_key(event: &KeyEvent, modifiers: ModifiersState) -> Option<ZoomChange> {
    if !modifiers.control_key() || modifiers.alt_key() {
        return None;
    }
    if let Key::Character(character) = &event.logical_key {
        match character.as_str() {
            "+" | "=" => return Some(ZoomChange::In),
            "-" => return Some(ZoomChange::Out),
            "0" => return Some(ZoomChange::Reset),
            _ => {}
        }
    }
    match event.physical_key {
        PhysicalKey::Code(KeyCode::Equal | KeyCode::NumpadAdd) => Some(ZoomChange::In),
        PhysicalKey::Code(KeyCode::Minus | KeyCode::NumpadSubtract) => Some(ZoomChange::Out),
        PhysicalKey::Code(KeyCode::Digit0 | KeyCode::Numpad0) => Some(ZoomChange::Reset),
        _ => None,
    }
}

pub fn wheel_zoom(gathered: &mut f32, pixels: f32) -> Option<ZoomChange> {
    *gathered += pixels;
    if gathered.abs() < WHEEL_LINE {
        return None;
    }
    let change = if *gathered > 0.0 { ZoomChange::In } else { ZoomChange::Out };
    *gathered = 0.0;
    Some(change)
}

pub trait App: Sized + 'static {
    type Control: Copy + PartialEq;
    type Event: Send + 'static;

    fn ui(&mut self) -> &mut Ui<Self::Control>;
    fn draw(&mut self, frame: &mut Pixmap);

    fn started(&mut self, _shell: &mut Shell<Self::Event>) {}
    fn press(&mut self, _control: Option<Self::Control>, _button: MouseButton, _shell: &mut Shell<Self::Event>) {}
    fn double_press(&mut self, _control: Option<Self::Control>, _shell: &mut Shell<Self::Event>) {}
    fn release(&mut self, _shell: &mut Shell<Self::Event>) {}
    fn release_button(&mut self, _button: MouseButton, _shell: &mut Shell<Self::Event>) {}
    fn drag(&mut self, _control: Self::Control, _shell: &mut Shell<Self::Event>) {}
    fn pointer_moved(&mut self, _x: f32, _y: f32, _shell: &mut Shell<Self::Event>) {}
    fn wheel(&mut self, _pixels: f32, _shell: &mut Shell<Self::Event>) {}
    fn wheel_axes(&mut self, _horizontal: f32, _vertical: f32, _shell: &mut Shell<Self::Event>) {}
    fn raw_mouse_motion(&mut self, _delta_x: f64, _delta_y: f64, _shell: &mut Shell<Self::Event>) {}
    fn key(&mut self, _event: &KeyEvent, _shell: &mut Shell<Self::Event>) {}
    fn key_release(&mut self, _event: &KeyEvent, _shell: &mut Shell<Self::Event>) {}
    fn focused(&mut self, _focused: bool, _shell: &mut Shell<Self::Event>) {}
    fn event(&mut self, _event: Self::Event, _shell: &mut Shell<Self::Event>) {}
    fn dropped(&mut self, _path: PathBuf, _shell: &mut Shell<Self::Event>) {}
    fn tick(&mut self, _shell: &mut Shell<Self::Event>) -> Option<Instant> {
        None
    }
    fn closing(&mut self) {}

    fn animating(&self) -> bool {
        false
    }
    fn editing(&self) -> bool {
        false
    }
    fn intercept_f11(&self) -> bool {
        true
    }
    fn zoom(&self) -> f32 {
        1.0
    }
    fn zooms(&self) -> bool {
        false
    }
    fn zoom_change(&mut self, _change: ZoomChange, _shell: &mut Shell<Self::Event>) {}
    fn background(&self) -> Color {
        surface(10, 1.0)
    }
    fn passive(&self, _control: Self::Control) -> bool {
        false
    }
    fn cursor_icon(&self) -> Option<CursorIcon> {
        None
    }
    fn caption(&mut self, control: Option<Self::Control>) -> bool {
        let ui = self.ui();
        control.is_none() && ui.cursor.1 < CAPTION_HEIGHT * ui.scale
    }
    fn present(&mut self, _frame: &Pixmap, _shell: &mut Shell<Self::Event>) -> bool {
        false
    }
    fn compose(&mut self, frame: &Pixmap, out: &mut [u32]) {
        present::copy_opaque(frame.data(), out);
    }
    fn moving_background(&self) -> Option<Duration> {
        None
    }
}

struct Graphics {
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    frame: Pixmap,
}

struct Runner<A: App> {
    app: A,
    identity: Identity,
    options: WindowOptions,
    harness: Option<&'static Harness>,
    proxy: EventLoopProxy<A::Event>,
    shell: Option<Shell<A::Event>>,
    graphics: Option<Graphics>,
    last_present: Instant,
    last_press: Option<(Instant, Option<A::Control>)>,
    last_cursor: CursorIcon,
    animation_period: Duration,
    frame_cost: f32,
    minimized: bool,
    caret_at: Instant,
    zoom_wheel: f32,
    was_animating: bool,
    frames: u32,
    background_cost: f32,
}

pub fn run<A: App>(identity: Identity, options: WindowOptions, build: impl FnOnce(EventLoopProxy<A::Event>) -> A) {
    platform::dpi_aware();
    let Ok(event_loop) = EventLoop::<A::Event>::with_user_event().build() else { return };
    let proxy = event_loop.create_proxy();
    let mut runner = Runner {
        app: build(proxy.clone()),
        identity,
        options,
        harness: harness::get(),
        proxy,
        shell: None,
        graphics: None,
        last_present: Instant::now(),
        last_press: None,
        last_cursor: CursorIcon::Default,
        animation_period: Duration::from_millis(16),
        frame_cost: 0.0,
        minimized: false,
        caret_at: Instant::now(),
        zoom_wheel: 0.0,
        was_animating: false,
        frames: 0,
        background_cost: 0.0,
    };
    let _ = event_loop.run_app(&mut runner);
    crate::storage::flush();
}

impl<A: App> Runner<A> {
    fn still(&self) -> bool {
        self.harness.is_some_and(|harness| harness.still)
    }

    fn animating(&mut self) -> bool {
        self.app.animating() || self.app.ui().hover_running()
    }

    fn release_hidden(&mut self) {
        if let Some(graphics) = &mut self.graphics {
            if let Some(tiny) = Pixmap::new(1, 1) {
                graphics.frame = tiny;
            }
            if let Some(one) = NonZeroU32::new(1) {
                let _ = graphics.surface.resize(one, one);
            }
        }
        let ui = self.app.ui();
        ui.scratch = None;
        ui.text.trim_cache();
        canvas::forget_kept();
        canvas::forget_shadows();
        icons::forget_icons();
        clip::forget_mask();
    }

    fn resize(&mut self, width: u32, height: u32) {
        let Some(graphics) = &mut self.graphics else { return };
        if width == 0 || height == 0 || (graphics.frame.width() == width && graphics.frame.height() == height) {
            return;
        }
        if let Some(frame) = Pixmap::new(width, height) {
            graphics.frame = frame;
        }
        let ui = self.app.ui();
        (ui.width, ui.height) = (width, height);
    }

    fn rescale(&mut self) {
        let Some(shell) = &self.shell else { return };
        let display = self.harness.and_then(|harness| harness.scale).unwrap_or(if self.harness.is_some_and(|harness| harness.size.is_some()) { 1.0 } else { shell.display_scale });
        let scale = display * self.app.zoom();
        self.app.ui().scale = scale;
    }

    fn draw(&mut self) {
        let Some(graphics) = &mut self.graphics else { return };
        canvas::next_frame();
        self.app.ui().begin_frame();
        graphics.frame.fill(self.app.background());
        self.app.draw(&mut graphics.frame);
        self.frames += 1;
    }

    fn present(&mut self) {
        let Some(graphics) = &mut self.graphics else { return };
        if let Some(shell) = &mut self.shell {
            if self.app.present(&graphics.frame, shell) {
                self.last_present = Instant::now();
                return;
            }
        }
        let (Some(width), Some(height)) = (NonZeroU32::new(graphics.frame.width()), NonZeroU32::new(graphics.frame.height())) else { return };
        if graphics.surface.resize(width, height).is_err() {
            return;
        }
        let Ok(mut buffer) = graphics.surface.buffer_mut() else { return };
        self.app.compose(&graphics.frame, &mut buffer);
        let _ = buffer.present();
        self.last_present = Instant::now();
    }

    fn background_due(&mut self) -> Option<Instant> {
        if self.still() {
            return None;
        }
        let period = self.app.moving_background()?;
        let period = period.max(Duration::from_secs_f32(self.background_cost * 4.0 / 1000.0)).min(MAX_ADAPTIVE_FRAME * 2);
        let stale = self.shell.as_ref().is_none_or(|shell| shell.stale);
        if !stale && Instant::now() >= self.last_present + period {
            let started = Instant::now();
            self.present();
            let cost = started.elapsed().as_secs_f32() * 1000.0;
            self.background_cost = if self.background_cost == 0.0 { cost } else { self.background_cost * 0.8 + cost * 0.2 };
        }
        Some((self.last_present + period).max(Instant::now() + Duration::from_millis(1)))
    }

    fn redraw(&mut self) {
        let started = Instant::now();
        self.rescale();
        self.draw();
        if self.app.ui().update_hover() {
            self.draw();
        }
        self.present();
        let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
        self.frame_cost = if self.frame_cost == 0.0 { elapsed_ms } else { self.frame_cost * 0.8 + elapsed_ms * 0.2 };
        if let Some(shell) = &mut self.shell {
            shell.stale = false;
            let hover = self.app.ui().hover;
            let hand = hover.is_some_and(|control| !self.app.passive(control));
            let cursor = self.app.cursor_icon().unwrap_or(if hand { CursorIcon::Pointer } else { CursorIcon::Default });
            if cursor != self.last_cursor {
                self.last_cursor = cursor;
                shell.window.set_cursor(cursor);
            }
        }
    }

    fn shoot(&mut self, event_loop: &ActiveEventLoop) {
        let Some(path) = self.harness.and_then(|harness| harness.shot.clone()) else { return };
        self.rescale();
        for _ in 0..3 {
            self.draw();
            self.app.ui().settle_hover();
        }
        if let Some(graphics) = &self.graphics {
            let mut pixels = vec![0u32; (graphics.frame.width() * graphics.frame.height()) as usize];
            self.app.compose(&graphics.frame, &mut pixels);
            harness::save_shot(&path, graphics.frame.width(), graphics.frame.height(), &pixels);
        }
        event_loop.exit();
    }

    fn bench(&mut self, event_loop: &ActiveEventLoop) {
        let Some(path) = self.harness.and_then(|harness| harness.bench.clone()) else { return };
        self.rescale();
        for _ in 0..5 {
            self.draw();
            self.app.ui().settle_hover();
        }
        let draw_runs = 60usize;
        let mut draw_ms = Vec::with_capacity(draw_runs);
        for _ in 0..draw_runs {
            let started = Instant::now();
            self.draw();
            draw_ms.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let compose_runs = 30usize;
        let mut compose_ms = Vec::with_capacity(compose_runs);
        let (width, height) = self.graphics.as_ref().map_or((0, 0), |graphics| (graphics.frame.width(), graphics.frame.height()));
        if let Some(graphics) = &self.graphics {
            let mut pixels = vec![0u32; (width * height) as usize];
            for _ in 0..compose_runs {
                let started = Instant::now();
                self.app.compose(&graphics.frame, &mut pixels);
                compose_ms.push(started.elapsed().as_secs_f64() * 1000.0);
            }
        }
        draw_ms.sort_by(f64::total_cmp);
        compose_ms.sort_by(f64::total_cmp);
        let draw_mean = draw_ms.iter().sum::<f64>() / draw_ms.len().max(1) as f64;
        let draw_med = draw_ms.get(draw_ms.len() / 2).copied().unwrap_or(0.0);
        let draw_worst = draw_ms.last().copied().unwrap_or(0.0);
        let compose_mean = compose_ms.iter().sum::<f64>() / compose_ms.len().max(1) as f64;
        let state = self.harness.map_or("", |harness| harness.state.as_str());
        let label = if state.is_empty() { "default" } else { state };
        let line = format!(
            "{label} {width}x{height}: draw {draw_mean:.2} ms (med {draw_med:.2}, worst {draw_worst:.2}), compose {compose_mean:.2} ms\n"
        );
        print!("{line}");
        if path.as_os_str() != "-" {
            if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&path, line);
        }
        event_loop.exit();
    }

    fn with_shell(&mut self, act: impl FnOnce(&mut A, &mut Shell<A::Event>)) {
        if let Some(shell) = &mut self.shell {
            act(&mut self.app, shell);
        }
    }

    fn finish(&mut self, event_loop: &ActiveEventLoop) {
        self.app.closing();
        crate::storage::flush();
        event_loop.exit();
    }
}

impl<A: App> ApplicationHandler<A::Event> for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.shell.is_some() {
            return;
        }
        let mut attributes = Window::default_attributes()
            .with_title(self.identity.name)
            .with_decorations(!self.options.frameless)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(self.options.size.0, self.options.size.1))
            .with_min_inner_size(LogicalSize::new(self.options.least.0, self.options.least.1));
        if let Some((width, height)) = self.harness.and_then(|harness| harness.size) {
            attributes = attributes.with_inner_size(PhysicalSize::new(width, height)).with_min_inner_size(PhysicalSize::new(1, 1));
        }
        if let Some(icon) = self.options.icon_png.and_then(|bytes| Pixmap::decode_png(bytes).ok()) {
            let (width, height) = (icon.width(), icon.height());
            let straight: Vec<u8> = icon.pixels().iter().map(|pixel| pixel.demultiply()).flat_map(|pixel| [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]).collect();
            attributes = attributes.with_window_icon(winit::window::Icon::from_rgba(straight, width, height).ok());
        }
        let Ok(window) = event_loop.create_window(attributes) else { return event_loop.exit() };
        let window = Rc::new(window);
        if self.options.frameless {
            platform::frameless::install(&window);
        }
        platform::dark_mode(&window, !light());
        let Ok(context) = softbuffer::Context::new(window.clone()) else { return event_loop.exit() };
        let Ok(surface) = softbuffer::Surface::new(&context, window.clone()) else { return event_loop.exit() };
        let size = window.inner_size();
        let Some(frame) = Pixmap::new(size.width.max(1), size.height.max(1)) else { return event_loop.exit() };
        let ui = self.app.ui();
        (ui.width, ui.height) = (frame.width(), frame.height());
        if let Some(cursor) = self.harness.and_then(|harness| harness.cursor) {
            ui.cursor = cursor;
        }
        self.graphics = Some(Graphics { surface, frame });
        self.animation_period = platform::animation_period(&window);
        self.shell = Some(Shell { display_scale: window.scale_factor() as f32, window: window.clone(), proxy: self.proxy.clone(), modifiers: ModifiersState::empty(), focused: true, stale: true, quit: false });
        self.rescale();
        self.with_shell(|app, shell| app.started(shell));
        if self.harness.is_some_and(|harness| harness.shot.is_some()) {
            return self.shoot(event_loop);
        }
        if self.harness.is_some_and(|harness| harness.bench.is_some()) {
            return self.bench(event_loop);
        }
        self.draw();
        if self.still() {
            self.app.ui().settle_hover();
            self.draw();
        } else if self.app.ui().update_hover() {
            self.draw();
        }
        platform::set_cloaked(&window, true);
        window.set_visible(true);
        self.present();
        platform::set_cloaked(&window, false);
        if let Some(shell) = &mut self.shell {
            shell.stale = false;
        }
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: StartCause) {
        if self.app.editing() && self.caret_at.elapsed() >= CARET_BLINK {
            self.caret_at = Instant::now();
            let ui = self.app.ui();
            ui.caret_visible = !ui.caret_visible;
            self.with_shell(|_, shell| shell.request_redraw());
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: A::Event) {
        self.with_shell(|app, shell| app.event(event, shell));
        if self.shell.as_ref().is_some_and(|shell| shell.quit) {
            self.finish(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let input = !self.still();
        match event {
            WindowEvent::CloseRequested => return self.finish(event_loop),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    self.minimized = false;
                    self.resize(size.width, size.height);
                    if let Some(shell) = &self.shell {
                        self.animation_period = platform::animation_period(&shell.window);
                    }
                    self.redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.with_shell(|_, shell| {
                    shell.display_scale = scale_factor as f32;
                    shell.request_redraw();
                });
            }
            WindowEvent::Focused(focused) => self.with_shell(|app, shell| {
                shell.focused = focused;
                app.focused(focused, shell);
            }),
            WindowEvent::ModifiersChanged(modifiers) => self.with_shell(|_, shell| shell.modifiers = modifiers.state()),
            WindowEvent::CursorMoved { position, .. } if input => {
                let (x, y) = (position.x as f32, position.y as f32);
                self.app.ui().cursor = (x, y);
                self.with_shell(|app, shell| app.pointer_moved(x, y, shell));
                match self.app.ui().dragging {
                    Some(control) => self.with_shell(|app, shell| {
                        app.drag(control, shell);
                        shell.request_redraw();
                    }),
                    None => {
                        if self.app.ui().update_hover() {
                            self.with_shell(|_, shell| shell.request_redraw());
                        }
                    }
                }
            }
            WindowEvent::CursorLeft { .. } if input => {
                self.app.ui().cursor = (-1.0, -1.0);
                if self.app.ui().dragging.is_none() && self.app.ui().update_hover() {
                    self.with_shell(|_, shell| shell.request_redraw());
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } if input => {
                let (x, y) = self.app.ui().cursor;
                let control = self.app.ui().control_at(x, y);
                let double = button == MouseButton::Left && self.last_press.take().is_some_and(|(at, last)| at.elapsed() < DOUBLE_CLICK && last == control);
                if button == MouseButton::Left && !double {
                    self.last_press = Some((Instant::now(), control));
                }
                let caption = button == MouseButton::Left && self.options.frameless && self.app.caption(control);
                self.with_shell(|app, shell| {
                    if caption && double {
                        shell.toggle_maximized();
                    } else if caption {
                        let _ = shell.window.drag_window();
                    } else if double {
                        app.double_press(control, shell);
                    } else {
                        app.press(control, button, shell);
                    }
                    shell.request_redraw();
                });
            }
            WindowEvent::MouseInput { state: ElementState::Released, button, .. } if input => {
                self.with_shell(|app, shell| {
                    app.release_button(button, shell);
                    if button == MouseButton::Left {
                        app.release(shell);
                    }
                    shell.request_redraw();
                });
                if button == MouseButton::Left {
                    self.app.ui().dragging = None;
                }
            }
            WindowEvent::MouseWheel { delta, .. } if input => {
                let scale = self.app.ui().scale;
                let (horizontal, vertical) = match delta {
                    MouseScrollDelta::LineDelta(columns, lines) => (columns * WHEEL_LINE * scale, lines * WHEEL_LINE * scale),
                    MouseScrollDelta::PixelDelta(position) => (position.x as f32, position.y as f32),
                };
                if self.shell.as_ref().is_some_and(|shell| shell.modifiers.control_key()) && self.app.zooms() {
                    let unscaled = if matches!(delta, MouseScrollDelta::LineDelta(..)) { vertical / scale } else { vertical };
                    if let Some(change) = wheel_zoom(&mut self.zoom_wheel, unscaled) {
                        self.with_shell(|app, shell| {
                            app.zoom_change(change, shell);
                            shell.request_redraw();
                        });
                    }
                    return;
                }
                self.with_shell(|app, shell| {
                    app.wheel_axes(horizontal, vertical, shell);
                    app.wheel(vertical, shell);
                    shell.request_redraw();
                });
            }
            WindowEvent::KeyboardInput { event, .. } if input && event.state == ElementState::Pressed => {
                self.caret_at = Instant::now();
                self.app.ui().caret_visible = true;
                self.with_shell(|app, shell| {
                    if event.logical_key == Key::Named(NamedKey::F11) && app.intercept_f11() {
                        shell.toggle_fullscreen();
                    } else if let Some(change) = zoom_key(&event, shell.modifiers).filter(|_| app.zooms()) {
                        app.zoom_change(change, shell);
                    } else {
                        app.key(&event, shell);
                    }
                    shell.request_redraw();
                });
            }
            WindowEvent::KeyboardInput { event, .. } if input && event.state == ElementState::Released => {
                self.with_shell(|app, shell| {
                    app.key_release(&event, shell);
                    shell.request_redraw();
                });
            }
            WindowEvent::DroppedFile(path) if input => self.with_shell(|app, shell| {
                app.dropped(path, shell);
                shell.request_redraw();
            }),
            _ => {}
        }
        if self.shell.as_ref().is_some_and(|shell| shell.quit) {
            self.finish(event_loop);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.shell.as_ref().is_some_and(|shell| shell.quit) {
            return self.finish(event_loop);
        }
        if self.shell.as_ref().is_some_and(|shell| shell.window.is_minimized().unwrap_or(false)) {
            if !self.minimized {
                self.minimized = true;
                self.release_hidden();
            }
            return event_loop.set_control_flow(ControlFlow::Wait);
        }
        if self.minimized {
            self.minimized = false;
            if let Some(size) = self.shell.as_ref().map(|shell| shell.window.inner_size()) {
                self.resize(size.width, size.height);
            }
            self.with_shell(|_, shell| shell.request_redraw());
        }
        if self.shell.as_ref().is_some_and(|shell| platform::cloaked_by_shell(&shell.window)) {
            return event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + CLOAKED_POLL));
        }
        let mut wake = None;
        self.with_shell(|app, shell| wake = app.tick(shell));
        let animating = self.animating();
        if animating || self.was_animating {
            let adaptive = Duration::from_secs_f32((self.frame_cost * 2.0 / 1000.0).max(0.0));
            let period = self.animation_period.max(adaptive).min(MAX_ADAPTIVE_FRAME);
            let due = self.last_present + period;
            if Instant::now() >= due {
                self.with_shell(|_, shell| shell.request_redraw());
            }
            self.was_animating = animating;
            return event_loop.set_control_flow(ControlFlow::WaitUntil(due.max(Instant::now() + Duration::from_millis(1))));
        }
        let background = self.background_due();
        let blink = self.app.editing().then(|| self.caret_at + CARET_BLINK);
        match [wake, blink, background].into_iter().flatten().min() {
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device_id: DeviceId, event: DeviceEvent) {
        if self.still() {
            return;
        }
        if let DeviceEvent::MouseMotion { delta: (delta_x, delta_y) } = event {
            self.with_shell(|app, shell| app.raw_mouse_motion(delta_x, delta_y, shell));
        }
    }
}
