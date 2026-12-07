use crate::account::{self, Account, Client, Draft, Fault, Session, SignUp, MANAGE, SECURITY_NOTE};
use crate::canvas;
use crate::clip;
use crate::clipboard;
use crate::color::{amber, ink, paper, red, surface};
use crate::motion::{mix, Tween, OVERLAY_IN, PANEL_RESIZE};
use crate::shell;
use crate::text::{Align, Weight};
use crate::text_edit::TextEdit;
use crate::ui::{Area, Ui, BUTTON_TEXT, SECONDARY, SECONDARY_TEXT, WINDOW_TITLE};
use qrcodegen::{QrCode, QrCodeEcc};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::{Color, Pixmap};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, ModifiersState, NamedKey};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GateField {
    Email,
    Username,
    Name,
    Password,
    Again,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GateControl {
    Minimize,
    Maximize,
    Close,
    Card,
    Field(GateField),
    Primary,
    Secondary,
    CopyKey,
    SaveCodes,
    Manage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    SignIn,
    Code,
    SignUp,
    TwoFactor,
    Recovery,
    Waiting,
}

pub enum GateAction {
    Minimize,
    Maximize,
    Close,
    Drag,
    Visit(&'static str),
    Open(Session),
}

pub struct Prefill {
    pub service: String,
    pub name: String,
    pub username: String,
    pub avatar: Option<Pixmap>,
    pub link: Option<(String, String)>,
}

enum Answer {
    Drafted(Result<Draft, Fault>),
    Confirmed(Result<(Session, Vec<String>), Fault>),
    Challenged(Result<String, Fault>),
    SignedIn(Result<Session, Fault>),
    Linked(Result<Account, Fault>),
    Checked(Result<Account, Fault>),
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Title(&'static str),
    Linked,
    Field(GateField),
    Primary(&'static str),
    Error,
    Secondary(&'static str),
    Qr,
    Key,
    Note,
    Line(&'static str),
    Codes,
    Keep,
    Profile,
    Status,
    Manage,
}

struct Metrics {
    padding: f32,
    gap: f32,
    field: f32,
    button: f32,
    qr: f32,
}

const ROOMY: Metrics = Metrics { padding: 32.0, gap: 12.0, field: 46.0, button: 44.0, qr: 176.0 };
const COMPACT: Metrics = Metrics { padding: 24.0, gap: 8.0, field: 40.0, button: 38.0, qr: 148.0 };
const CARD_WIDTH: f32 = 400.0;
const CARD_RADIUS: f32 = 20.0;
const CHECK_EVERY: Duration = Duration::from_secs(10);
const BULLET: &str = "\u{2022}";

fn slot(field: GateField) -> usize {
    match field {
        GateField::Email => 0,
        GateField::Username => 1,
        GateField::Name => 2,
        GateField::Password => 3,
        GateField::Again => 4,
        GateField::Code => 5,
    }
}

fn masked(field: GateField) -> bool {
    matches!(field, GateField::Password | GateField::Again)
}

fn fields(step: Step) -> &'static [GateField] {
    match step {
        Step::SignIn => &[GateField::Email, GateField::Password],
        Step::SignUp => &[GateField::Email, GateField::Username, GateField::Name, GateField::Password, GateField::Again],
        Step::TwoFactor | Step::Code => &[GateField::Code],
        Step::Recovery | Step::Waiting => &[],
    }
}

fn link_service(service: &str) -> &str {
    if service == "filedump" {
        "discord"
    } else {
        service
    }
}

fn downloads() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    let folder = home.join("Downloads");
    if folder.is_dir() {
        folder
    } else {
        home
    }
}

fn free_path(folder: &Path, stem: &str) -> PathBuf {
    (0..1000)
        .map(|number| if number == 0 { folder.join(format!("{stem}.txt")) } else { folder.join(format!("{stem} ({number}).txt")) })
        .find(|path| !path.exists())
        .unwrap_or_else(|| folder.join(format!("{stem}.txt")))
}

fn reveal(path: &Path) {
    if cfg!(windows) {
        let _ = std::process::Command::new("explorer").arg("/select,").arg(path).spawn();
    } else if cfg!(target_os = "macos") {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    } else if let Some(folder) = path.parent() {
        let _ = std::process::Command::new("xdg-open").arg(folder).spawn();
    }
}

fn grouped(secret: &str) -> String {
    let letters: Vec<char> = secret.chars().collect();
    letters.chunks(4).map(|chunk| chunk.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

pub fn qr_pixmap(text: &str, side: u32) -> Option<Pixmap> {
    let code = QrCode::encode_text(text, QrCodeEcc::Medium).ok()?;
    let modules = code.size() as u32;
    let quiet = 3;
    let total = modules + quiet * 2;
    let cell = (side / total).max(1);
    let actual = cell * total;
    let mut pixmap = Pixmap::new(actual, actual)?;
    pixmap.fill(Color::WHITE);
    for y in 0..modules {
        for x in 0..modules {
            if code.get_module(x as i32, y as i32) {
                canvas::fill_rect(&mut pixmap, ((x + quiet) * cell) as f32, ((y + quiet) * cell) as f32, cell as f32, cell as f32, Color::BLACK);
            }
        }
    }
    Some(pixmap)
}

pub struct Gate {
    pub ui: Ui<GateControl>,
    client: Client,
    step: Step,
    edits: [TextEdit; 6],
    shifts: [f32; 6],
    focus: Option<GateField>,
    error: String,
    busy: bool,
    checking: bool,
    draft: Option<Draft>,
    challenge: String,
    recovery: Vec<String>,
    session: Option<Session>,
    prefill: Option<Prefill>,
    qr: Option<(u32, Pixmap)>,
    answers: Receiver<Answer>,
    sender: Sender<Answer>,
    wake: Arc<dyn Fn() + Send + Sync>,
    height: Tween,
    appear: Tween,
    checked_at: Instant,
    copied: bool,
    saved: Option<bool>,
    card: Area,
}

impl Gate {
    pub fn new(client: Client, prefill: Option<Prefill>, session: Option<Session>, wake: impl Fn() + Send + Sync + 'static) -> Gate {
        let (sender, answers) = channel();
        let step = match (&session, &prefill) {
            (Some(_), _) => Step::Waiting,
            (None, Some(_)) => Step::SignUp,
            (None, None) => Step::SignIn,
        };
        let mut gate = Gate {
            ui: Ui::new(),
            client,
            step,
            edits: std::array::from_fn(|_| TextEdit::new(String::new())),
            shifts: [0.0; 6],
            focus: None,
            error: String::new(),
            busy: false,
            checking: false,
            draft: None,
            challenge: String::new(),
            recovery: Vec::new(),
            session,
            prefill,
            qr: None,
            answers,
            sender,
            wake: Arc::new(wake),
            height: Tween::settled(0.0),
            appear: Tween::settled(1.0),
            checked_at: Instant::now(),
            copied: false,
            saved: None,
            card: Area::new(0.0, 0.0, 0.0, 0.0),
        };
        gate.enter(step);
        if gate.session.is_some() {
            gate.check();
        }
        gate
    }

    pub fn step(&self) -> Step {
        self.step
    }

    pub fn prefill_mut(&mut self) -> Option<&mut Prefill> {
        self.prefill.as_mut()
    }

    pub fn note(&mut self, message: &str) {
        self.error = message.to_string();
    }

    fn enter(&mut self, step: Step) {
        self.step = step;
        self.error.clear();
        self.busy = false;
        self.copied = false;
        self.saved = None;
        self.focus = fields(step).first().copied();
        self.edits[slot(GateField::Code)].set(String::new());
        if step == Step::SignUp {
            if let Some(prefill) = &self.prefill {
                if self.edits[slot(GateField::Username)].text.is_empty() {
                    self.edits[slot(GateField::Username)].set(prefill.username.clone());
                }
                if self.edits[slot(GateField::Name)].text.is_empty() {
                    self.edits[slot(GateField::Name)].set(prefill.name.clone());
                }
            }
        }
        self.appear = Tween::settled(0.0);
        self.appear.toward(1.0, OVERLAY_IN);
        self.ui.caret_visible = true;
    }

    fn text(&self, field: GateField) -> String {
        self.edits[slot(field)].text.trim().to_string()
    }

    fn spawn(&mut self, quiet: bool, work: impl FnOnce(Client) -> Answer + Send + 'static) {
        if quiet {
            self.checking = true;
        } else {
            self.busy = true;
            self.error.clear();
        }
        let (sender, wake, client) = (self.sender.clone(), self.wake.clone(), self.client);
        std::thread::spawn(move || {
            let answer = work(client);
            let _ = sender.send(answer);
            wake();
        });
    }

    fn check(&mut self) {
        let Some(session) = self.session.clone() else { return };
        self.checked_at = Instant::now();
        self.spawn(true, move |client| {
            let answer = client.me(&session.token);
            match &answer {
                Ok(account) => account::save(&Session { token: session.token.clone(), account: account.clone() }),
                Err(Fault::SignedOut) => account::forget(),
                Err(_) => {}
            }
            Answer::Checked(answer)
        });
    }

    fn save_codes(&mut self) {
        let account = self.session.as_ref().map(|session| session.account.clone()).unwrap_or_default();
        let mut text = format!("day ones recovery codes for @{} ({})\r\nEach works once, in place of a code from the authenticator app.\r\n\r\n", account.username, account.email);
        for code in &self.recovery {
            text.push_str(code);
            text.push_str("\r\n");
        }
        let path = free_path(&downloads(), "day ones recovery codes");
        let done = std::fs::write(&path, text).is_ok();
        if done {
            reveal(&path);
        }
        self.saved = Some(done);
    }

    fn submit(&mut self) -> Option<GateAction> {
        if self.busy {
            return None;
        }
        match self.step {
            Step::SignIn => {
                let (email, password) = (self.text(GateField::Email), self.edits[slot(GateField::Password)].text.clone());
                if email.is_empty() || password.is_empty() {
                    self.error = "Email and password needed".to_string();
                    return None;
                }
                self.spawn(false, move |client| match client.sign_in(&email, &password) {
                    Ok(account::SignedIn::Done(session)) => {
                        account::save(&session);
                        Answer::SignedIn(Ok(session))
                    }
                    Ok(account::SignedIn::Code(challenge)) => Answer::Challenged(Ok(challenge)),
                    Err(fault) => Answer::Challenged(Err(fault)),
                });
            }
            Step::Code | Step::TwoFactor => {
                let code = self.text(GateField::Code);
                if code.is_empty() {
                    self.error = "Code needed".to_string();
                    return None;
                }
                if self.step == Step::Code {
                    let challenge = self.challenge.clone();
                    self.spawn(false, move |client| {
                        let answer = client.sign_in_code(&challenge, &code);
                        if let Ok(session) = &answer {
                            account::save(session);
                        }
                        Answer::SignedIn(answer)
                    });
                } else {
                    let draft = self.draft.as_ref().map(|draft| draft.draft.clone()).unwrap_or_default();
                    self.spawn(false, move |client| {
                        let answer = client.confirm(&draft, &code);
                        if let Ok((session, _)) = &answer {
                            account::save(session);
                        }
                        Answer::Confirmed(answer)
                    });
                }
            }
            Step::SignUp => {
                let (email, username, name) = (self.text(GateField::Email), self.text(GateField::Username), self.text(GateField::Name));
                let (password, again) = (self.edits[slot(GateField::Password)].text.clone(), self.edits[slot(GateField::Again)].text.clone());
                let fault = if !email.contains('@') {
                    "Email not valid"
                } else if username.is_empty() {
                    "Username needed"
                } else if name.is_empty() {
                    "Name needed"
                } else if password.chars().count() < 10 {
                    "Password needs 10 characters"
                } else if password != again {
                    "Passwords differ"
                } else {
                    ""
                };
                if !fault.is_empty() {
                    self.error = fault.to_string();
                    return None;
                }
                let link = self.prefill.as_ref().and_then(|prefill| prefill.link.clone());
                self.spawn(false, move |client| {
                    let link = link.as_ref().map(|(service, token)| (service.as_str(), token.as_str()));
                    Answer::Drafted(client.sign_up(&SignUp { email: &email, username: &username, name: &name, password: &password, link }))
                });
            }
            Step::Recovery => return self.arrive(),
            Step::Waiting => {}
        }
        None
    }

    fn secondary(&mut self) -> Option<GateAction> {
        if self.busy && self.step != Step::Waiting {
            return None;
        }
        match self.step {
            Step::SignIn => self.enter(Step::SignUp),
            Step::SignUp | Step::Code => self.enter(Step::SignIn),
            // Skip: the account is made without an authenticator (one can be added on the account page).
            Step::TwoFactor => {
                let draft = self.draft.as_ref().map(|draft| draft.draft.clone()).unwrap_or_default();
                self.spawn(false, move |client| {
                    let answer = client.skip(&draft);
                    if let Ok((session, _)) = &answer {
                        account::save(session);
                    }
                    Answer::Confirmed(answer)
                });
            }
            Step::Recovery => {
                clipboard::write(&self.recovery.join("\n"));
                self.copied = true;
            }
            Step::Waiting => {
                if let Some(session) = self.session.take() {
                    let client = self.client;
                    std::thread::spawn(move || {
                        client.sign_out(&session.token);
                        account::forget();
                    });
                }
                self.enter(Step::SignIn);
            }
        }
        None
    }

    fn arrive(&mut self) -> Option<GateAction> {
        let session = self.session.clone()?;
        if session.account.whitelisted {
            return Some(GateAction::Open(session));
        }
        self.enter(Step::Waiting);
        self.checked_at = Instant::now();
        None
    }

    pub fn poll(&mut self) -> Option<GateAction> {
        let mut action = None;
        while let Ok(answer) = self.answers.try_recv() {
            if let Some(done) = self.apply(answer) {
                action = Some(done);
            }
        }
        action
    }

    fn apply(&mut self, answer: Answer) -> Option<GateAction> {
        if !matches!(answer, Answer::Checked(_)) {
            self.busy = false;
        }
        match answer {
            Answer::Drafted(Ok(draft)) => {
                self.draft = Some(draft);
                self.qr = None;
                self.enter(Step::TwoFactor);
            }
            Answer::Challenged(Ok(challenge)) => {
                self.challenge = challenge;
                self.enter(Step::Code);
            }
            Answer::SignedIn(Ok(session)) => {
                let link = self.prefill.as_ref().and_then(|prefill| prefill.link.clone()).filter(|(service, _)| session.account.linked(link_service(service)).is_none());
                self.session = Some(session.clone());
                if let Some((service, outside)) = link {
                    self.spawn(false, move |client| {
                        let answer = client.link(&session.token, &service, &outside);
                        if let Ok(account) = &answer {
                            account::save(&Session { token: session.token.clone(), account: account.clone() });
                        }
                        Answer::Linked(answer)
                    });
                    return None;
                }
                return self.arrive();
            }
            Answer::Confirmed(Ok((session, recovery))) => {
                self.session = Some(session);
                // skipped: no authenticator, so no recovery codes to save
                if recovery.is_empty() {
                    return self.arrive();
                }
                self.recovery = recovery;
                self.enter(Step::Recovery);
            }
            Answer::Linked(result) => {
                if let (Ok(account), Some(session)) = (result, self.session.as_mut()) {
                    session.account = account;
                }
                return self.arrive();
            }
            Answer::Checked(result) => {
                self.checking = false;
                match result {
                    Ok(account) => {
                        if let Some(session) = self.session.as_mut() {
                            session.account = account;
                        }
                        if self.step == Step::Waiting {
                            return self.arrive();
                        }
                    }
                    Err(Fault::SignedOut) => {
                        self.session = None;
                        self.enter(Step::SignIn);
                    }
                    Err(_) => {}
                }
            }
            Answer::Drafted(Err(fault)) | Answer::Challenged(Err(fault)) => self.error = fault.message(),
            Answer::SignedIn(Err(fault)) => {
                if fault.code() == "challenge_gone" {
                    self.enter(Step::SignIn);
                }
                self.edits[slot(GateField::Code)].set(String::new());
                self.error = fault.message();
            }
            Answer::Confirmed(Err(fault)) => {
                if fault.code() == "draft_gone" || fault.code() == "taken" {
                    self.draft = None;
                    self.enter(Step::SignUp);
                }
                self.edits[slot(GateField::Code)].set(String::new());
                self.error = fault.message();
            }
        }
        None
    }

    pub fn cursor(&mut self, x: f32, y: f32) -> bool {
        self.ui.cursor = (x, y);
        self.ui.update_hover()
    }

    pub fn press(&mut self, x: f32, y: f32) -> Option<GateAction> {
        self.ui.cursor = (x, y);
        match self.ui.control_at(x, y) {
            None => Some(GateAction::Drag),
            Some(GateControl::Minimize) => Some(GateAction::Minimize),
            Some(GateControl::Maximize) => Some(GateAction::Maximize),
            Some(GateControl::Close) => Some(GateAction::Close),
            Some(GateControl::Card) => None,
            Some(GateControl::Field(field)) => {
                self.focus = Some(field);
                if let Some(area) = self.ui.area_of(GateControl::Field(field)) {
                    let index = slot(field);
                    let shown = self.shown(field);
                    let at = self.ui.field_index(area, &shown, self.shifts[index], false);
                    let edit = &mut self.edits[index];
                    let position = if masked(field) {
                        let letters = at / BULLET.len();
                        edit.text.char_indices().nth(letters).map_or(edit.text.len(), |(byte, _)| byte)
                    } else {
                        at
                    };
                    edit.place(position, false);
                }
                self.ui.caret_visible = true;
                None
            }
            Some(GateControl::Primary) => self.submit(),
            Some(GateControl::Secondary) => self.secondary(),
            Some(GateControl::SaveCodes) => {
                self.save_codes();
                None
            }
            Some(GateControl::CopyKey) => {
                if let Some(draft) = &self.draft {
                    clipboard::write(&draft.secret);
                    self.copied = true;
                }
                None
            }
            Some(GateControl::Manage) => Some(GateAction::Visit(MANAGE)),
        }
    }

    pub fn key(&mut self, event: &KeyEvent, modifiers: ModifiersState) -> Option<GateAction> {
        if event.state != ElementState::Pressed {
            return None;
        }
        match &event.logical_key {
            Key::Named(NamedKey::Enter) => return self.submit(),
            Key::Named(NamedKey::Tab) => {
                let list = fields(self.step);
                if !list.is_empty() {
                    let at = self.focus.and_then(|field| list.iter().position(|item| *item == field)).unwrap_or(0);
                    let next = if modifiers.shift_key() { (at + list.len() - 1) % list.len() } else { (at + 1) % list.len() };
                    self.focus = Some(list[next]);
                    self.edits[slot(list[next])].select_all();
                }
                return None;
            }
            Key::Named(NamedKey::Escape) => {
                if matches!(self.step, Step::Code | Step::TwoFactor) {
                    return self.secondary();
                }
                return None;
            }
            _ => {}
        }
        let field = self.focus?;
        if masked(field) && modifiers.control_key() {
            if let Key::Character(letter) = &event.logical_key {
                if matches!(letter.to_lowercase().as_str(), "c" | "x") {
                    return None;
                }
            }
        }
        if shell::edit_key(&mut self.edits[slot(field)], event, modifiers) {
            self.ui.caret_visible = true;
            if !self.busy {
                self.error.clear();
            }
            let code = self.text(GateField::Code);
            if field == GateField::Code && code.len() == 6 && code.chars().all(|digit| digit.is_ascii_digit()) {
                return self.submit();
            }
        }
        None
    }

    pub fn tick(&mut self) -> Option<Instant> {
        if self.step != Step::Waiting || self.checking || self.session.is_none() {
            return None;
        }
        let due = self.checked_at + CHECK_EVERY;
        if Instant::now() >= due {
            self.check();
            return None;
        }
        Some(due)
    }

    pub fn animating(&self) -> bool {
        self.height.running() || self.appear.running() || self.ui.hover_running()
    }

    pub fn editing(&self) -> bool {
        self.focus.is_some()
    }

    fn shown(&self, field: GateField) -> TextEdit {
        let edit = &self.edits[slot(field)];
        if !masked(field) {
            return TextEdit { text: edit.text.clone(), caret: edit.caret, anchor: edit.anchor };
        }
        let bullets = |end: usize| edit.text[..end].chars().count() * BULLET.len();
        TextEdit { text: BULLET.repeat(edit.text.chars().count()), caret: bullets(edit.caret), anchor: bullets(edit.anchor) }
    }

    fn blocks(&self) -> Vec<Block> {
        let mut blocks = Vec::new();
        let linked = self.prefill.as_ref().is_some_and(|prefill| prefill.link.is_some());
        match self.step {
            Step::SignIn => {
                blocks.push(Block::Title("day ones"));
                if linked {
                    blocks.push(Block::Linked);
                }
                blocks.extend([Block::Field(GateField::Email), Block::Field(GateField::Password), Block::Primary("Sign in"), Block::Error, Block::Secondary("Create account")]);
            }
            Step::SignUp => {
                blocks.push(Block::Title("Create account"));
                if linked {
                    blocks.push(Block::Linked);
                }
                blocks.extend(fields(Step::SignUp).iter().map(|field| Block::Field(*field)));
                blocks.extend([Block::Primary("Continue"), Block::Error, Block::Secondary("Sign in")]);
            }
            Step::TwoFactor => blocks.extend([Block::Title("Two-factor"), Block::Note, Block::Qr, Block::Key, Block::Field(GateField::Code), Block::Primary("Confirm"), Block::Error, Block::Secondary("Skip")]),
            Step::Code => blocks.extend([Block::Title("Two-factor"), Block::Field(GateField::Code), Block::Primary("Confirm"), Block::Error, Block::Secondary("Back")]),
            Step::Recovery => blocks.extend([
                Block::Title("Recovery codes"),
                Block::Line("Single use, in place of a code (shown once)"),
                Block::Codes,
                Block::Primary("Saved them"),
                Block::Keep,
            ]),
            Step::Waiting => {
                blocks.extend([Block::Profile, Block::Status, Block::Manage, Block::Secondary("Sign out")]);
                if !self.error.is_empty() {
                    blocks.push(Block::Error);
                }
            }
        }
        blocks
    }

    fn block_height(&self, block: Block, metrics: &Metrics) -> f32 {
        match block {
            Block::Title(_) => 34.0,
            Block::Linked => 56.0,
            Block::Field(_) => metrics.field,
            Block::Primary(_) | Block::Secondary(_) | Block::Manage | Block::Keep => metrics.button,
            Block::Error => 18.0,
            Block::Qr => metrics.qr,
            Block::Key => 58.0,
            Block::Note | Block::Line(_) => 18.0,
            Block::Codes => 5.0 * 24.0 + 24.0,
            Block::Profile => 72.0 + 12.0 + 32.0 + 20.0,
            Block::Status => 22.0,
        }
    }

    fn natural(&self, metrics: &Metrics) -> f32 {
        let blocks = self.blocks();
        let content: f32 = blocks.iter().map(|block| self.block_height(*block, metrics)).sum();
        content + metrics.gap * blocks.len().saturating_sub(1) as f32 + metrics.padding * 2.0
    }

    pub fn draw(&mut self, frame: &mut Pixmap, maximized: bool) {
        self.ui.begin_frame();
        let s = self.ui.scale;
        let (window_w, window_h) = (self.ui.width as f32, self.ui.height as f32);
        let room = window_h / s - 56.0;
        let metrics = if self.natural(&ROOMY) <= room { &ROOMY } else { &COMPACT };
        let natural = self.natural(metrics) * s;
        if self.height.to == 0.0 {
            self.height = Tween::settled(natural);
        } else {
            self.height.aim(natural, PANEL_RESIZE);
        }
        let width = (CARD_WIDTH * s).min(window_w - 24.0 * s).round();
        let height = self.height.value().round();
        let card = Area::new(((window_w - width) / 2.0).round(), ((window_h - height) / 2.0).max(36.0 * s).round(), width, height);
        self.card = card;
        let radius = CARD_RADIUS * s;
        self.ui.card(frame, card, radius, 17, GateControl::Card);

        clip::push_clip(frame, card.x, card.y, card.w, card.h);
        let inner = Area::new(card.x + metrics.padding * s, card.y + metrics.padding * s, card.w - 2.0 * metrics.padding * s, 0.0);
        let mut y = inner.y;
        for block in self.blocks() {
            let h = self.block_height(block, metrics) * s;
            self.draw_block(frame, block, Area::new(inner.x, y, inner.w, h), metrics);
            y += h + metrics.gap * s;
        }
        clip::pop_clip();

        let veil = 1.0 - self.appear.value();
        if veil > 0.0 {
            canvas::fill_rounded_rect(frame, card.x + 1.0, card.y + 1.0, card.w - 2.0, card.h - 2.0, radius - 1.0, surface(17, veil));
        }
        if !cfg!(target_os = "macos") {
            self.ui.window_buttons(frame, maximized, GateControl::Minimize, GateControl::Maximize, GateControl::Close);
        }
    }

    fn draw_block(&mut self, frame: &mut Pixmap, block: Block, area: Area, metrics: &Metrics) {
        let s = self.ui.scale;
        match block {
            Block::Title(title) => {
                let top = self.ui.text.top_for_middle(area.y + area.h / 2.0, WINDOW_TITLE * s, Weight::Bold);
                self.ui.text.draw(frame, title, area.x, top, WINDOW_TITLE * s, Weight::Bold, ink(1.0), area.w, Align::Center);
            }
            Block::Linked => self.draw_linked(frame, area),
            Block::Field(field) => {
                let index = slot(field);
                let shown = self.shown(field);
                let placeholder = match (field, self.step) {
                    (GateField::Email, _) => "Email",
                    (GateField::Username, _) => "Username",
                    (GateField::Name, _) => "Name",
                    (GateField::Password, Step::SignUp) => "Password (10 or more)",
                    (GateField::Password, _) => "Password",
                    (GateField::Again, _) => "Password again",
                    (GateField::Code, Step::Code) => "Code or recovery code",
                    (GateField::Code, _) => "Code from the authenticator app",
                };
                let mut shift = self.shifts[index];
                let focused = self.focus == Some(field);
                self.ui.field(frame, area, &shown, &mut shift, GateControl::Field(field), focused, None, placeholder);
                self.shifts[index] = shift;
            }
            Block::Primary(label) => self.wide(frame, area, label, true, !self.busy, GateControl::Primary),
            Block::Secondary(label) => {
                let enabled = !self.busy || self.step == Step::Waiting;
                self.wide(frame, area, label, false, enabled, GateControl::Secondary)
            }
            Block::Manage => self.wide(frame, area, "Manage account", false, true, GateControl::Manage),
            Block::Error => {
                if !self.error.is_empty() {
                    let fitted = self.ui.text.fit(&self.error, SECONDARY_TEXT * s, Weight::Regular, area.w).into_owned();
                    self.ui.text.draw(frame, &fitted, area.x, area.y, SECONDARY_TEXT * s, Weight::Regular, red(1.0), area.w, Align::Center);
                }
            }
            Block::Note => {
                let fitted = self.ui.text.fit(SECURITY_NOTE, 12.0 * s, Weight::Regular, area.w).into_owned();
                self.ui.text.draw(frame, &fitted, area.x, area.y, 12.0 * s, Weight::Regular, ink(SECONDARY), area.w, Align::Center);
            }
            Block::Line(line) => {
                let fitted = self.ui.text.fit(line, SECONDARY_TEXT * s, Weight::Regular, area.w).into_owned();
                self.ui.text.draw(frame, &fitted, area.x, area.y, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), area.w, Align::Center);
            }
            Block::Qr => {
                let side = (metrics.qr * s).round() as u32;
                let uri = self.draft.as_ref().map(|draft| draft.uri.clone()).unwrap_or_default();
                if self.qr.as_ref().is_none_or(|(kept, _)| *kept != side) {
                    self.qr = qr_pixmap(&uri, side).map(|pixmap| (side, pixmap));
                }
                if let Some((_, pixmap)) = &self.qr {
                    let (w, h) = (pixmap.width() as f32, pixmap.height() as f32);
                    let x = (area.x + (area.w - w) / 2.0).round();
                    let y = (area.y + (area.h - h) / 2.0).round();
                    canvas::draw_image(frame, pixmap, x, y, w, h, 12.0 * s);
                }
            }
            Block::Key => {
                let secret = self.draft.as_ref().map(|draft| grouped(&draft.secret)).unwrap_or_default();
                let fitted = self.ui.text.fit(&secret, SECONDARY_TEXT * s, Weight::Regular, area.w).into_owned();
                self.ui.text.draw(frame, &fitted, area.x, area.y, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), area.w, Align::Center);
                let label = if self.copied { "Copied" } else { "Copy key" };
                let pill_w = self.ui.text.measure(label, BUTTON_TEXT * s, Weight::Bold) + 32.0 * s;
                let pill = Area::new((area.x + (area.w - pill_w) / 2.0).round(), area.y + 26.0 * s, pill_w.round(), 32.0 * s);
                self.wide(frame, pill, label, false, true, GateControl::CopyKey);
            }
            Block::Codes => {
                canvas::fill_rounded_rect(frame, area.x, area.y, area.w, area.h, 12.0 * s, ink(0.06));
                canvas::stroke_rounded_rect(frame, area.x, area.y, area.w, area.h, 12.0 * s, 1.0, ink(0.16));
                let column = area.w / 2.0;
                for (index, code) in self.recovery.iter().enumerate() {
                    let x = area.x + column * (index % 2) as f32;
                    let y = area.y + 12.0 * s + 24.0 * s * (index / 2) as f32;
                    let top = self.ui.text.top_for_middle(y + 12.0 * s, 14.0 * s, Weight::Regular);
                    self.ui.text.draw(frame, code, x, top, 14.0 * s, Weight::Regular, ink(1.0), column, Align::Center);
                }
            }
            Block::Keep => {
                let half = ((area.w - metrics.gap * s) / 2.0).floor();
                let copy = if self.copied { "Copied" } else { "Copy" };
                self.wide(frame, Area::new(area.x, area.y, half, area.h), copy, false, true, GateControl::Secondary);
                let save = match self.saved {
                    Some(true) => "Saved to Downloads",
                    Some(false) => "Not saved",
                    None => "Save to file",
                };
                self.wide(frame, Area::new(area.right() - half, area.y, half, area.h), save, false, true, GateControl::SaveCodes);
            }
            Block::Profile => self.draw_profile(frame, area),
            Block::Status => {
                let label = "Waiting for approval";
                let size = 15.0 * s;
                let text_w = self.ui.text.measure(label, size, Weight::Bold);
                let dot = 8.0 * s;
                let start = area.x + (area.w - text_w - dot - 8.0 * s) / 2.0;
                let middle = area.y + area.h / 2.0;
                canvas::fill_circle(frame, start + dot / 2.0, middle, dot / 2.0, amber(1.0));
                let top = self.ui.text.top_for_middle(middle, size, Weight::Bold);
                self.ui.text.draw(frame, label, start + dot + 8.0 * s, top, size, Weight::Bold, ink(1.0), text_w + 2.0, Align::Left);
            }
        }
    }

    fn wide(&mut self, frame: &mut Pixmap, area: Area, label: &str, filled: bool, enabled: bool, control: GateControl) {
        let s = self.ui.scale;
        let hovered = if enabled { self.ui.hover_amount(control) } else { 0.0 };
        let radius = area.h / 2.0;
        let color = if filled {
            canvas::fill_rounded_rect(frame, area.x, area.y, area.w, area.h, radius, ink(if enabled { mix(0.92, 1.0, hovered) } else { 0.45 }));
            paper(1.0)
        } else {
            canvas::fill_rounded_rect(frame, area.x, area.y, area.w, area.h, radius, ink(mix(0.06, 0.14, hovered)));
            canvas::stroke_lit_rounded_rect(frame, area.x, area.y, area.w, area.h, radius, 1.0, mix(0.22, 0.40, hovered));
            ink(if enabled { 1.0 } else { 0.5 })
        };
        let top = self.ui.text.top_for_middle(area.y + area.h / 2.0, BUTTON_TEXT * s, Weight::Bold);
        self.ui.text.draw(frame, label, area.x, top, BUTTON_TEXT * s, Weight::Bold, color, area.w, Align::Center);
        if enabled {
            self.ui.push(area, control);
        }
    }

    fn draw_avatar(&mut self, frame: &mut Pixmap, x: f32, y: f32, size: f32, letter: &str) {
        if let Some(avatar) = self.prefill.as_ref().and_then(|prefill| prefill.avatar.as_ref()) {
            canvas::draw_image(frame, avatar, x, y, size, size, size / 2.0);
        } else {
            canvas::fill_circle(frame, x + size / 2.0, y + size / 2.0, size / 2.0, ink(0.14));
            let text_size = size * 0.42;
            let top = self.ui.text.top_for_middle(y + size / 2.0, text_size, Weight::Bold);
            self.ui.text.draw(frame, letter, x, top, text_size, Weight::Bold, ink(1.0), size, Align::Center);
        }
    }

    fn draw_linked(&mut self, frame: &mut Pixmap, area: Area) {
        let s = self.ui.scale;
        let Some((name, service)) = self.prefill.as_ref().map(|prefill| (prefill.name.clone(), prefill.service.clone())) else { return };
        canvas::fill_rounded_rect(frame, area.x, area.y, area.w, area.h, 14.0 * s, ink(0.06));
        canvas::stroke_rounded_rect(frame, area.x, area.y, area.w, area.h, 14.0 * s, 1.0, ink(0.12));
        let size = 36.0 * s;
        let letter: String = name.chars().next().map(|letter| letter.to_uppercase().collect()).unwrap_or_default();
        self.draw_avatar(frame, area.x + 10.0 * s, area.y + (area.h - size) / 2.0, size, &letter);
        let text_x = area.x + 10.0 * s + size + 12.0 * s;
        let text_w = area.right() - text_x - 12.0 * s;
        let fitted = self.ui.text.fit(&name, 15.0 * s, Weight::Bold, text_w).into_owned();
        self.ui.text.draw(frame, &fitted, text_x, area.y + 9.0 * s, 15.0 * s, Weight::Bold, ink(1.0), text_w, Align::Left);
        self.ui.text.draw(frame, &service, text_x, area.y + 29.0 * s, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), text_w, Align::Left);
    }

    fn draw_profile(&mut self, frame: &mut Pixmap, area: Area) {
        let s = self.ui.scale;
        let account = self.session.as_ref().map(|session| session.account.clone()).unwrap_or_default();
        let size = 72.0 * s;
        self.draw_avatar(frame, (area.x + (area.w - size) / 2.0).round(), area.y, size, &account.initial());
        let name_y = area.y + size + 12.0 * s;
        let fitted = self.ui.text.fit(&account.name, WINDOW_TITLE * s, Weight::Bold, area.w).into_owned();
        let top = self.ui.text.top_for_middle(name_y + 16.0 * s, WINDOW_TITLE * s, Weight::Bold);
        self.ui.text.draw(frame, &fitted, area.x, top, WINDOW_TITLE * s, Weight::Bold, ink(1.0), area.w, Align::Center);
        let handle = format!("@{}", account.username);
        self.ui.text.draw(frame, &handle, area.x, name_y + 34.0 * s, SECONDARY_TEXT * s, Weight::Regular, ink(SECONDARY), area.w, Align::Center);
    }

    pub fn preview(step: &str, avatar: Option<Pixmap>) -> Gate {
        let client = Client { program: "preview", version: "0.0.0" };
        let prefill = Prefill { service: "SoundCloud".to_string(), name: "night owl".to_string(), username: "nightowl".to_string(), avatar, link: Some(("soundcloud".to_string(), "preview".to_string())) };
        let account = Account { id: 1, email: "owl@example.com".to_string(), username: "nightowl".to_string(), name: "night owl".to_string(), ..Account::default() };
        let mut gate = Gate::new(client, Some(prefill), None, || {});
        gate.edits[slot(GateField::Email)].set("owl@example.com".to_string());
        gate.edits[slot(GateField::Password)].set("correct horse battery".to_string());
        gate.edits[slot(GateField::Again)].set("correct horse battery".to_string());
        gate.draft = Some(Draft { draft: String::new(), secret: "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP".to_string(), uri: "otpauth://totp/Day%20Ones:owl%40example.com?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=Day%20Ones".to_string(), linked: None });
        gate.recovery = ["k7qz-m2xa-p4tn-w9cd", "b3hv-r6ye-j2lu-q8sf", "x5na-t7gm-c2wk-h4pz", "d9fe-l3qs-v6bx-n2ry", "g4mt-z8ua-s5kd-e7wc", "p2rj-y6hn-a3vq-m9tl", "w8cs-f4xb-k7ze-u2gd", "q5ly-n3pa-h8mr-t6vk", "e2zu-c7wd-r4js-b9fx", "m6tk-a2qy-l5ve-z3nh"].map(str::to_string).to_vec();
        match step {
            "signin" | "error" => {
                gate.prefill = None;
                gate.enter(Step::SignIn);
                if step == "error" {
                    gate.error = "Wrong email or password".to_string();
                }
            }
            "signinlinked" => gate.enter(Step::SignIn),
            "code" => {
                gate.enter(Step::Code);
                gate.edits[slot(GateField::Code)].set("4821".to_string());
            }
            "twofactor" => gate.enter(Step::TwoFactor),
            "recovery" => {
                gate.session = Some(Session { token: String::new(), account });
                gate.enter(Step::Recovery);
            }
            "waiting" => {
                gate.session = Some(Session { token: String::new(), account });
                gate.enter(Step::Waiting);
                gate.checked_at = Instant::now() + Duration::from_secs(3600);
            }
            _ => gate.enter(Step::SignUp),
        }
        gate.appear = Tween::settled(1.0);
        gate
    }
}
