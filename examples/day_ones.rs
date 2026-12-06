use mike_ui::account::{self, Client};
use mike_ui::gate::{Gate, GateAction, GateControl};
use mike_ui::harness;
use mike_ui::settings::Appearance;
use mike_ui::shell::{self, App, Shell, WindowOptions};
use mike_ui::ui::Ui;
use std::sync::Mutex;
use std::time::Instant;
use tiny_skia::Pixmap;
use winit::event::{KeyEvent, MouseButton};
use winit::event_loop::EventLoopProxy;

struct DayOnes {
    gate: Gate,
    maximized: bool,
    signed_in: Option<String>,
}

impl DayOnes {
    fn act(&mut self, action: Option<GateAction>, shell: &mut Shell<()>) {
        match action {
            Some(GateAction::Minimize) => shell.minimize(),
            Some(GateAction::Maximize) => shell.toggle_maximized(),
            Some(GateAction::Close) => shell.exit(),
            Some(GateAction::Visit(address)) => {
                let _ = std::process::Command::new("explorer").arg(address).spawn();
            }
            Some(GateAction::Open(session)) => self.signed_in = Some(session.account.name),
            Some(GateAction::Drag) | None => {}
        }
    }
}

impl App for DayOnes {
    type Control = GateControl;
    type Event = ();

    fn ui(&mut self) -> &mut Ui<GateControl> {
        &mut self.gate.ui
    }

    fn draw(&mut self, frame: &mut Pixmap) {
        self.gate.draw(frame, self.maximized);
    }

    fn press(&mut self, _control: Option<GateControl>, button: MouseButton, shell: &mut Shell<()>) {
        if button != MouseButton::Left {
            return;
        }
        let (x, y) = self.gate.ui.cursor;
        let action = self.gate.press(x, y);
        self.act(action, shell);
    }

    fn key(&mut self, event: &KeyEvent, shell: &mut Shell<()>) {
        let action = self.gate.key(event, shell.modifiers);
        self.act(action, shell);
    }

    fn event(&mut self, _event: (), shell: &mut Shell<()>) {
        let action = self.gate.poll();
        self.act(action, shell);
        if let Some(name) = self.signed_in.take() {
            println!("signed in as {name}");
            shell.exit();
        }
    }

    fn tick(&mut self, shell: &mut Shell<()>) -> Option<Instant> {
        self.maximized = shell.maximized();
        self.gate.tick()
    }

    fn animating(&self) -> bool {
        self.gate.animating()
    }

    fn editing(&self) -> bool {
        self.gate.editing()
    }

    fn passive(&self, control: GateControl) -> bool {
        control == GateControl::Card
    }
}

fn main() {
    if harness::variable("STATE").is_some() || harness::variable("SHOT").is_some() || harness::variable("BENCH").is_some() {
        harness::enable();
    }
    let identity = mike_ui::identity!("Day Ones");
    shell::run(identity, WindowOptions::default(), |proxy: EventLoopProxy<()>| {
        let mut appearance = Appearance::default();
        let gate = match harness::get() {
            Some(harness) => {
                if let Some((mode, tint)) = harness.colors {
                    (appearance.color_mode, appearance.color_tint) = (mode, tint);
                }
                Gate::preview(harness.state.as_str(), Some(harness::gradient(7, 144)))
            }
            None => {
                let proxy = Mutex::new(proxy);
                let client = Client { program: "day-ones-example", version: env!("CARGO_PKG_VERSION") };
                Gate::new(client, None, account::load(), move || {
                    let _ = proxy.lock().map(|proxy| proxy.send_event(()));
                })
            }
        };
        appearance.apply();
        DayOnes { gate, maximized: false, signed_in: None }
    });
}
