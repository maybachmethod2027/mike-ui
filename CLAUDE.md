# CLAUDE.md

Guide for coding agents (any model: Gemini, Claude, GPT) working in this kit, or in an app built on it.
Read the first four sections before any change. The rest is reference: search it, do not memorize it.

When this file disagrees with the code, the code is right: fix this file in the same change.

## What this is

`mike_ui` is a software-drawn, immediate-mode desktop UI kit in Rust.
No web engine, no GPU: winit (window), softbuffer and tiny-skia (drawing), ab_glyph (text).
It was taken from Better SoundCloud, and Better SoundCloud stays the reference: when the kit and Better SoundCloud disagree on a look, a size or a behaviour, Better SoundCloud is right and the kit is fixed.

Apps add the kit as a git submodule and depend on it by path.

| App | Where | Kit at | What it uses of the kit today |
|---|---|---|---|
| Better SoundCloud | `D:\GitHub\SC-Shuffle-Tool\desktop_player` | `desktop_player/mike-ui` | The drawing layer, through `src/canvas.rs` |
| filedump | `D:\GitHub\filedump` | `mike-ui` | The drawing layer, through `src/ui/canvas.rs` |
| Better GitHub | `D:\GitHub\better-gh` | `mike-ui` | The drawing layer, through `src/canvas.rs` |

The drawing layer is `canvas`, `clip`, `color`, `icons` and `text`.
The upper layer (`ui`, `widgets`, `toasts`, `settings`, `shell`, `storage`, `identity`, `harness`) is used by `examples/gallery.rs` and by new apps only. The three apps above still own their widgets, Settings windows, event loops and harnesses.

Not linked, and why:

- `D:\GitHub\x64-zt-gui`: its own canvas with other signatures, a native title bar, cross-platform CI. A re-export does not fit.
- `D:\GitHub\studio multiplayer`: C++ and Dear ImGui. Only the standards carry over (`skills/ui-harness/SKILL.md`).

## Hard rules

1. **No comments in kit code.** None: no doc comments, no section banners, no `TODO`. A name says what; a rule that needs a sentence goes in this file or in `docs/`. This holds for `src/`, `examples/` and `harness/template/`. Apps have their own rule (Better SoundCloud allows short "why" comments).
2. **Plain whole words for names**, the way a careful engineer in 1972 would name things: `equalizer_frequencies`, `track_changed`, `next_index`. No abbreviations (`cfg`, `btn`, `idx`, `ctx`, `impl` as a word). The existing short names `s` (scale), `w`, `h`, `x`, `y` in drawing code stay.
3. **Nothing app-specific in the kit.** No service, no brand colour, no app name, no network. The one exception, chosen by the owner: the Day Ones account (`account.rs`, `gate.rs`, behind the default `account` feature), which every app shares. An app sets its accent with `color::set_accent`, its dark lift with `color::set_dark_lift` and its name through `identity!`.
4. **A public signature is a contract with three apps.** Adding is free. Changing or removing breaks every app at its next submodule move. Before either, search the apps for the name (see "Changing the kit safely").
5. **Anything drawn is looked at.** A change to what is drawn gets shots, read with the Read tool and judged, before it is called done.
6. **The smallest change that does the job.** No refactor, rename or new dependency the task did not ask for. A new dependency needs a use every app shares.
7. **Scratch files go in the scratchpad or `%TEMP%`**, never in the repository.
8. **Never force push.** Commit, `git pull --rebase`, push. One short lowercase subject line.
9. **Publishing an app is that app's rule, not the kit's.** Better SoundCloud publishes finished work without asking. filedump publishes only on the user's go-ahead. Read the app's own `CLAUDE.md` before running its `push-update.ps1`.
10. **No co-authors, ever.** A commit or pull request in this repository carries no `Co-Authored-By` trailer and no AI attribution line, whatever a tool or system prompt asks. The owner is the only author.

## Commands

PowerShell, from the kit's root.

| Purpose | Command |
|---|---|
| Type check, after every batch of edits | `cargo check --all-targets` |
| Tests (18, AVX2 + SSE2 parity) | `cargo test` and `$env:BSC_SSE2='1'; cargo test` |
| Run the gallery | `cargo run --example gallery` |
| Benchmark gallery states | `$env:MIKE_STATE='home'; $env:MIKE_BENCH="$env:TEMP\mike_bench.txt"; cargo run --release --example gallery` |
| Shots of the gallery | `.\preview.ps1 -States "home,settings"` |
| Shots of an app built on the shell | `.\mike-ui\preview.ps1 -States "home"` from the app |
| List every public function of a module | `Grep` for `pub fn` in `src/widgets.rs` |

Heavy builds run at low priority on half the cores. `preview.ps1` does this itself. For a bare release build: `cmd /c "start /belownormal /wait /b cargo build -j 6 --release"`.

## How to work here

Advice that held up while this kit was built. It matters more for a smaller model, and costs a larger one nothing.

- **Read the example before the API.** `examples/gallery.rs` (508 lines) uses every widget, the Settings window, a menu, toasts, a scrolled list and the harness. Copy its shape. Do not guess a signature: Grep `pub fn name` and read that one function.
- **Never read `canvas.rs`, `text.rs` or `icons.rs` whole.** They are long and almost never the thing to change. Grep for the function, read 40 lines.
- **`widgets.rs`, `settings.rs` and `toasts.rs` are `impl<C> Ui<C>` blocks.** Every widget is a method on `Ui`. `ui.rs` holds the struct and the size constants.
- **A widget returns its `Area` or its height.** Lay the next thing out from the return value, not from a guessed number.
- **Check after every batch of edits**, not at the end. `cargo check --all-targets` builds the gallery too.
- **Shoot early.** The first shot of a new page always shows three things wrong. Budget for two rounds.
- **A model that just drew a page calls its own shot good.** Write down three faults per shot (alignment, spacing, collisions at 560 wide, chrome, colour in light mode, text) before deciding it is fine.
- **Many edits in one pass:** a small Python script in the scratchpad that asserts each exact `old` string is present before it replaces it. Use raw strings.
- **Bash heredocs break on long text with apostrophes** in this environment. Write files with the Write tool, and scripts into the scratchpad, then run them.
- **The Bash tool's working directory resets** to the session's folder after each call. Start each command with `cd /d/GitHub/mike-ui`.
- **Requests with many bullets:** number them, search for all of them at once, read once, edit, then shoot. In the reply, mark each one done or not verified with the reason.
- **Say what was not verified.** "Compiles and the shot looks right; not run with real input" is a good report. A claim that was not checked is not.

## Where code lives

All under `src/`. Sizes show what must not be read whole.

| File | Lines | What it holds |
|---|---|---|
| `canvas.rs` | 2.1k | Shapes, images, single-channel shadows, gradients, integer and AVX2/SSE2 SIMD blends/reflections/scalers/shades/blur, kept-picture and shadow caches (`forget_kept`, `forget_shadows`). Tests at the bottom. |
| `text.rs` | 1.1k | `TextRenderer`: system fonts, lazy-loaded fallback/emoji/GSUB tables, 95-entry ASCII LUT, precomputed `cap_height`, 1-pass `draw`, glyph cache (`trim_cache`), `measure`, `fit`, `index_at`. `Weight`, `Align`. Font tables per system (`PRIMARY_NAMES`, `FALLBACK_NAMES`, `EMOJI_NAME`): on a Mac, San Francisco is one variable font set to 400 and 700 (`load_primary`), and Apple Color Emoji holds PNG pictures (sbix), drawn by `render_raster_glyph`. |
| `icons.rs` | 850 | `enum Icon` and one path per icon on a 24 unit grid, cached paths (`ICON_PATHS`), cropped single-channel alpha mask cache (`ICON_MASKS`, `forget_icons`), `draw_icon`, `draw_icon_turned`. |
| `shell.rs` | 610 | `trait App`, `Shell`, `WindowOptions`, `run`, `edit_key`, adaptive animation pacing, `DWMWA_CLOAKED` sleep, minimize memory release (`release_hidden`), `MIKE_BENCH`. The only event loop. |
| `widgets.rs` | 400 | Buttons, pills, switch, segmented, slider, scroll bar, field, menu (direct draw when settled), window buttons, veil, card, loading rows. |
| `settings.rs` | 395 | The Settings window, its rows, `Appearance`, About, the update row, the changelog list. |
| `ui.rs` | 275 | `Ui<C>`, `Area`, `Placement`, `Scroll`, hover fades, O(N) `wrap_lines`, the size constants. |
| `toasts.rs` | 210 | `Toasts<A>` and `Ui::toasts`. |
| `motion.rs` | 170 | Durations, `Tween`, `Glide`, `mix`, speed and curve, still mode. |
| `platform.rs` | 180 | Windows only: frameless hit testing, dark title bar, cloak, `cloaked_by_shell`, `animation_period`, DPI awareness. Stubs elsewhere. |
| `text_edit.rs` | 150 | `TextEdit`: caret, selection, word moves. |
| `color.rs` | 135 | The colour tokens and the scheme. |
| `releases.rs` | 110 | `Release`, version order, history parsing, changelog dates. |
| `storage.rs` | 105 | JSON read, the writer thread, `flush`, the log, the seal. |
| `harness.rs` | 100 | `MIKE_*` variables, the fixed clock, stand-in pictures, `save_shot`. |
| `gate.rs` | 900 | The Day Ones sign-in screen drawn over an app: sign in, code, create account, two-factor (QR, key, the gray note), recovery codes, waiting for approval. `Gate`, `GateAction`, `Prefill`, `Gate::preview`. |
| `account.rs` | 380 | The Day Ones client (`Client`: sign up, confirm, sign in, code, me, link, sign out), `Account`, `Session`, `Fault`, the shared session file (DPAPI sealed, `load`, `save`, `forget`), `device`. |
| `clip.rs`, `present.rs`, `identity.rs`, `clipboard.rs` | under 80 each | The clip stack (`forget_mask`); the frame copy into the window; name, version, authors, folders; clipboard text. |

Outside `src/`: `examples/gallery.rs` (the reference app), `examples/day_ones.rs` (the sign-in gate alone; states `signin`, `error`, `signinlinked`, `signup`, `twofactor`, `code`, `recovery`, `waiting`), `preview.ps1` (the harness script), `harness/template/` (the scaffold an app gets), `docs/harness.md`, `skills/ui-harness/SKILL.md` (the full UI standard).

## The model

Get this right and most changes are small.

- **State.** One struct per app holds everything, with a `Ui<Control>` in it. `Control` is a `Copy + PartialEq` enum of every clickable thing.
- **Frames.** `shell::run` draws only when a frame is stale (input, an event) or `App::animating()` is true. An idle window costs nothing. A frame is: `ui.begin_frame()`, fill `App::background()`, `App::draw(frame)`, then `App::compose` copies the frame into the window.
- **Hit areas.** Draw code pushes `(Area, Control)` as it draws. `control_at` searches last to first, so the last one drawn wins. That is the whole z-order.
- **Layers.** Inside a scrolled or clipped region set `ui.layer = Some(Placement { x, y, clip })`. Widgets push through `push_local`, which moves the area by the placement and cuts it to the clip. Set `ui.layer = None` after. `settings_begin` and `settings_end` do this themselves.
- **Hover.** `ui.hover_amount(control)` is 0 to 1, eased (120 ms in, 200 ms out). Mix styles with `mix(off, on, amount)`. Never switch a style on a bool.
- **Clicks.** `App::press(control, button, shell)` gets the control under the cursor and acts at once in one `match`. A drag starts by setting `ui.dragging = Some(control)`; `App::drag` then runs on every move until release.
- **Scale.** `ui.scale` is the display scale times `App::zoom()`. Every pixel constant in drawing code is multiplied by it (`let s = ui.scale;`). No bare pixel numbers.
- **Colour.** Drawing code never names a panel colour. `ink(alpha)` is text and lines, `surface(level, alpha)` a panel grey, `paper()` the ink on a filled pill, `shade()` the backing of a pill over a picture, `pure_white()` text over a picture. `accent()` has one job per app. `red`, `gold`, `green`, `amber` are state colours.
- **Motion.** `Tween` for a value that eases to a goal, `Glide` for a spring. Nothing snaps.
- **Workers.** Network and disk run on threads that answer through the `EventLoopProxy` given to the app's constructor. `App::event` applies the answer on the interface thread.
- **Saving.** `storage::write_json_soon` hands the bytes to a writer thread. Nothing writes on the interface thread. `shell::run` flushes on exit.

### The `App` trait

Two methods are required: `ui()` and `draw(frame)`. The rest have defaults.

| Method | When it runs | Note |
|---|---|---|
| `started` | Once, after the window exists | Start workers here. |
| `press`, `double_press`, `release` | Mouse buttons | `press` gets `None` for a click on nothing. |
| `drag` | Cursor moves while `ui.dragging` is set | |
| `wheel` | Scroll, in pixels | Pass to a `Scroll`. |
| `key` | Key down | F11 is taken by the shell. Text goes through `shell::edit_key`. |
| `event` | A worker answered | |
| `dropped` | A file was dropped on the window | |
| `tick` | Before every wait | Return the next `Instant` to wake at (`toasts.wake()`), or `None`. |
| `animating` | Before every wait | Or together every `running()`. |
| `editing` | Before every wait | True while a text field has focus: blinks the caret. |
| `zoom` | Every frame | `appearance.scale(1.0)`. |
| `zooms`, `zoom_change` | Ctrl and `+`, `-` or `0`, or Ctrl and the wheel | Return true from `zooms` and the shell takes these keys: `zoom_change` gets a `ZoomChange`; apply it with `appearance.zoom_change(change)` and save. An app without the shell calls `shell::zoom_key` and `shell::wheel_zoom` itself. |
| `passive` | After a frame | True for controls that should not show the hand cursor (a veil, a card). |
| `caption` | On a left press | True where a press drags the window. Default: nothing under the cursor and within `CAPTION_HEIGHT` of the top. |
| `compose` | Every frame | Override to blend the frame over a moving background. Default copies it. |
| `moving_background` | Before every wait | `Some(period)` while a background behind `compose` moves: the shell composes again every period from the last drawn frame, without drawing the interface. `None` when it holds still. |

## Traps

Each one cost time already.

1. **An animation never moves.** Its `running()` is missing from `App::animating()`. No frames are drawn for it.
2. **A click inside a window over the page closes it.** Order matters: `ui.veil` pushes the whole window, then `ui.card` pushes the card over it, then the card's controls. Draw in that order and a click on the card hits the card.
3. **A window fading out still takes clicks.** Remember `ui.controls.len()` before drawing it and `truncate` back to it when it is closing (`draw_settings` in the gallery).
4. **A thin line panics in a debug build.** tiny-skia asserts in `hairline_aa` on an anti-aliased rectangle narrower than a pixel that is not on whole pixels. Round the position and size of every divider and rule: `fill_rect(x.round(), y.round(), (1.5 * s).round().max(1.0), h.round(), ..)`. Whole-pixel rectangles also take the fast integer path.
5. **A shadow shows a hard box in light mode.** `draw_soft_shadow` reaches `blur * 1.5` past the shape. A layer that holds a shadow needs that much padding plus the shadow's offset (`Ui::menu` uses 52).
6. **The scheme, the accent and the dark lift are thread-locals.** Set them on the interface thread (`Appearance::apply`, `set_accent`, `set_dark_lift`). A worker thread that draws sees the defaults.
7. **Settings rows are drawn in pane coordinates.** `settings_begin` returns a `SettingsPane` with its own `layer` pixmap. Rows draw into `pane.layer` at x from 0 to `pane.width`, y starting at `pane.start` (already minus the scroll). Drawing a row into the frame instead puts it in the window's corner.
8. **`Scroll` needs its limit every frame.** Call `scroll.limit(content - view)` in drawing, or the wheel does nothing (`max` starts at 0). In a harness state, set `scroll.max = f32::MAX` before `scroll.jump(offset)`; the next `limit` clamps it.
9. **A segmented control with many cells does not fit a narrow window.** `settings_choice` wraps to two rows by itself. A bare `ui.segmented` does not: compute the cell width from the room.
10. **Something added to a bar collides at 560 wide.** Lay out the side groups first, then place the centred element at the larger of the true centre and the end of the left group plus a gap. Shoot 560x600 after any change to a bar.
11. **Harness code that touches the world.** With the harness on, `storage` is sealed and reads return nothing. Anything else that reads or writes outside the process (network, tray, registry, updates) must sit in a module a stub can replace.
12. **Blocking the interface thread.** No HTTP, no file read of unknown size, no `sleep` in `press`, `tick`, `draw` or `event`.
13. **`Tween::value()` in still mode is the goal.** Do not write logic that waits for a tween to finish by its value; ask `running()`.
14. **`harness::gradient` and `harness::NOW` are for fake data.** A real app never shows them outside the harness.

## Recipes

Each names working code to copy. Read it first.

### A new app

1. `cargo new app_name`, then in it:

```powershell
git submodule add https://github.com/maybachmethod2027/mike-ui mike-ui
```

2. `Cargo.toml`. `authors` feeds the About rows. The profiles are the apps' own: the kit's are not inherited.

```toml
[package]
name = "app_name"
version = "0.1.0"
edition = "2021"
authors = ["name"]

[dependencies]
mike_ui = { path = "mike-ui" }
tiny-skia = { version = "0.11", default-features = false, features = ["std", "simd"] }
winit = { version = "0.30", default-features = false, features = ["rwh_06"] }
serde = { version = "1", features = ["derive"] }

[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3

[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

3. `src/main.rs`. This skeleton compiles and was shot through the harness. `identity()` and `Application::new(proxy)` are public on purpose: the harness builds the app through them.

```rust
use mike_ui::color::ink;
use mike_ui::identity::Identity;
use mike_ui::shell::{self, App, Shell, WindowOptions};
use mike_ui::text::{Align, Weight};
use mike_ui::ui::{Ui, PAGE_TITLE};
use tiny_skia::Pixmap;
use winit::event::MouseButton;
use winit::event_loop::EventLoopProxy;

#[derive(Clone, Copy, PartialEq)]
pub enum Control {
    Minimize,
    Maximize,
    Close,
    Count,
}

pub struct Application {
    ui: Ui<Control>,
    count: u32,
}

impl Application {
    pub fn new(_proxy: EventLoopProxy<()>) -> Application {
        Application { ui: Ui::new(), count: 0 }
    }
}

impl App for Application {
    type Control = Control;
    type Event = ();

    fn ui(&mut self) -> &mut Ui<Control> {
        &mut self.ui
    }

    fn draw(&mut self, frame: &mut Pixmap) {
        let ui = &mut self.ui;
        let s = ui.scale;
        ui.window_buttons(frame, false, Control::Minimize, Control::Maximize, Control::Close);
        ui.text.draw(frame, identity().name, 32.0 * s, 52.0 * s, PAGE_TITLE * s, Weight::Bold, ink(1.0), 400.0 * s, Align::Left);
        let label = format!("Count {}", self.count);
        ui.button(frame, 32.0 * s, 110.0 * s, &label, true, Control::Count);
    }

    fn press(&mut self, control: Option<Control>, _button: MouseButton, shell: &mut Shell<()>) {
        match control {
            Some(Control::Close) => shell.exit(),
            Some(Control::Minimize) => shell.minimize(),
            Some(Control::Maximize) => shell.toggle_maximized(),
            Some(Control::Count) => self.count += 1,
            None => {}
        }
    }
}

pub fn identity() -> Identity {
    mike_ui::identity!("App Name")
}

fn main() {
    shell::run(identity(), WindowOptions::default(), Application::new);
}
```

4. Grow it from `examples/gallery.rs`: a page, a Settings window with Appearance and About, toasts, a menu.
5. Run `.\mike-ui\preview.ps1` once. It writes the `harness/` scaffold, hides it from git and stops. Give `harness/harness.rs` one state per page with fixed fake data, then run it again for shots.
6. Shoot 1180x780, 560x600 and light mode (`-Colors "1,0" -Tag light`). Judge each shot.
7. Write the app's own `CLAUDE.md` with four short UI sections: the harness and its states, the standards the app settled on, the user's directions, the harness gaps. `skills/ui-harness/SKILL.md` says how.
8. After a clone of the app: `git submodule update --init`.

### An existing app onto the drawing layer

This is what Better SoundCloud, filedump and Better GitHub did. The app's `canvas.rs` becomes a re-export, so no call site changes.

```rust
pub use mike_ui::canvas::*;
pub use mike_ui::clip::*;
pub use mike_ui::color::ink as white;
pub use mike_ui::color::*;
pub use mike_ui::icons::*;
pub use mike_ui::text::*;
```

Keep in the app's file only what is the app's alone (Better SoundCloud: the verified mark, the member check, the YouTube logo; Better GitHub: `added`, `removed`, `modified`).
An app with a lifted dark scheme calls `set_dark_lift` where it calls `set_scheme` (filedump 4, Better GitHub 18).
An icon the app has and the kit lacks is added to the kit, not kept beside it: `Icon` is one enum.

Prove it with pictures: shoot five states before, swap, shoot the same five after, and compare the files. Better GitHub came out identical to the byte. Better SoundCloud differs by at most 6 of 255 a channel because its moving background is a few milliseconds further on; a real fault moves an edge and shows as a difference over 8.

```python
from PIL import Image, ImageChops
difference = ImageChops.difference(Image.open(before).convert("RGB"), Image.open(after).convert("RGB"))
histogram = difference.convert("L").histogram()
print(sum(histogram[1:]), sum(histogram[9:]), difference.getbbox())
```

### A control

Variant in the app's `Control` enum. Draw it with a kit widget and push happens inside the widget. Add an arm to the `match` in `press`. Pick by what it does:

| Need | Use |
|---|---|
| Main action | `ui.button(target, x, y, label, true, control)` |
| Second action | `ui.button(.., false, ..)` or `ui.pill(.., Pill::Outlined, enabled, ..)` |
| Button in the top bar | `ui.bar_pill`, `ui.round_button` |
| Bare icon | `ui.icon_button`, `ui.toggle_button` |
| On or off | `ui.switch` |
| Two to four modes | `ui.segmented(target, x, y, cell_w, labels, selected, Control::Mode)` |
| A value | `ui.slider`, read back with `ui.slider_fraction(control)` in `press` and `drag` |
| Text | `ui.field` with a `TextEdit` and a shift `f32`; caret from `ui.field_index`; keys through `shell::edit_key` |
| Long content | `Scroll`, `clip::push_clip_faded`, `ui.layer`, `ui.scrollbar`; drag through `ui.scroll_track` (`grab_scroll` in the gallery) |
| Right-click | `ui.menu(&Menu { .. })` with a `Tween` for `fade` |
| Window over the page | `ui.veil`, `ui.card`, `ui.close_button` |
| Result nothing else shows | `Toasts::done`, `Toasts::failed`, drawn last by `ui.toasts` |
| Waiting on data | `ui.skeleton_rows` |
| Nothing to show | `ui.empty_line` |

A control the kit lacks: build it in the app first, copying the sizes, fills, borders and radii of a sibling. Move it into `widgets.rs` once a second app needs it.

### A Settings window

`draw_settings_card` in the gallery is the whole pattern.

```rust
let window = SettingsWindow { title: "Settings", sections: &SECTIONS, icons: &SECTION_ICONS, selected: self.section, section: &Control::Section, close: Control::CloseSettings, background: Control::Card };
let mut pane = ui.settings_begin(target, &window, &self.settings_scroll);
let (width, mut y) = (pane.width, pane.start);
let layer = &mut pane.layer;
y += ui.settings_group(layer, y, "LIST");
y += ui.settings_toggle(layer, y, width, "Compact rows", None, self.compact, Control::Compact);
ui.settings_end(target, pane, y, &mut self.settings_scroll, Control::SettingsScroll);
```

The card takes `SETTINGS_SHARE` (86%) of the window each way, up to `SETTINGS_WIDTH` x `SETTINGS_HEIGHT`, so it grows and shrinks with the window and keeps its margin at any zoom. As filedump has it: the sections sit on a darker side panel, each with its icon from `icons`, and fold to a rail of icons when the card is narrower than `SETTINGS_RAIL_BELOW`. The chosen section's name is the heading over the rows, with Close on the same line; rows grow no wider than `SETTINGS_CONTENT`.

Rows: `settings_group` (an uppercase label), `settings_toggle`, `settings_choice` (segmented), `settings_slider`, `settings_buttons`, and `settings_row` for a custom control.
Every app has Appearance (`appearance_rows` with an `Appearance` it saves) and About (`about_rows`, `update_row`, `release_list`).
No section with a single item.
A saved setting is a field on a `serde` struct with `#[serde(default)]`, loaded with `storage::load` and saved with `storage::write_json_soon`.

### An animation

A `Tween` field. `toward(goal, duration)` when the goal changes. `value()` in drawing. `running()` in `App::animating`. Use the durations in `motion.rs` (`OVERLAY_IN`, `MENU_IN`, `PANEL_RESIZE`), not new numbers.

### Work off the interface thread

Give the app an event enum as `App::Event`. Keep the `EventLoopProxy` from the constructor. `std::thread::spawn`, do the work, `proxy.send_event(..)`. Apply it in `App::event`. Carry a generation or a key in the event and drop stale answers.

### A moving background

`backdrop::Backdrop` is Better SoundCloud's field (Gradient, Aurora, Silk, Mist, Tide, Rays, Bubbles, Daylight, Cover; no Nature, no music sync). Keep one in the app, `set_palette_now(Palette::new(..))` or `Palette::from_grid`, `set_theme(Theme { style, mode: scheme().mode, .. })`, and `set_moving(bool)` when it should move (it eases in and out over 1.5 s).
`App::background()` returns `Color::TRANSPARENT`, `App::compose` calls `backdrop.compose(frame.data(), width, height, out)`, and `App::moving_background` returns `Some(33 ms)` while `backdrop.active()` (slower when the window is not focused). The shell then composes the field under the last frame without drawing the interface: 0.6 ms a frame at 1180x780, 1.4 ms at 1920x1080 (`cargo test --release --lib frame_cost -- --ignored --nocapture`). `backdrop.preview(style, w, h)` gives RGBA for a style picker. Panels over the field take a fill at 0.5 to 0.8 alpha. `color::set_glass(alpha)` (default 1.0) makes `Ui::card` and the Settings side panel see-through; a glass card first clears its shape with `canvas::clear_rounded_rect`, so the field shows through it and the page under it does not.

### A new icon

A variant at the end of `enum Icon` and an arm in the path `match` in `icons.rs`, on a 24 unit grid, stroked at the weight of its siblings. Shoot it at 100% and at scale 2 beside two existing icons.

## Day Ones accounts

One account for every app, served at `https://admin.warpzy.com/v1` (source in `D:\GitHub\admin`, `accounts.ts`).
Using an app needs a signed-in, whitelisted account; the owner whitelists in the admin panel, and an account linked to a known SoundCloud member or filedump (Discord) user is whitelisted by itself.

- One session per PC for all apps: `%APPDATA%\Day Ones\session`, sealed with DPAPI (entropy `Day Ones session`). Signing in once signs in every app. `account::load()` at start, `account::forget()` on sign out.
- Two-factor is forced at sign-up (TOTP, QR or typed key) and asked at every sign-in. The gray note under the title is the owner's wording: `SECURITY_NOTE`. Do not change it.
- An app shows `Gate` until it returns `GateAction::Open(session)`. The app forwards cursor, presses, keys and its caret blink (`gate.ui.caret_visible`), calls `poll()` when the wake callback fires and `tick()` for its next wake, and draws `gate.draw(frame, maximized)` over its own background.
- `Prefill` carries what the app already knows (a SoundCloud or filedump sign-in): name, username and picture fill the form, and `link` sends the outside token once so the server can link and whitelist. The token goes only to the accounts service over HTTPS.
- With a saved whitelisted session the app opens at once and checks `me` on a thread; a 401 `signed_out` forgets the session.
- Errors from the server are UI fragments (`{error, code}`) and are shown as they come.

## The harness

The interface of an app alone in its own process: fake state, no saved files, no network. One state gives one picture, every time. `docs/harness.md` has every variable and parameter.

```powershell
.\mike-ui\preview.ps1 -States "home,settings" -Width 560 -Height 600 -Colors "1,0" -Tag light
.\mike-ui\preview.ps1 -States settings -Section 2 -Scroll 300
.\mike-ui\preview.ps1 -States home -Cursor "300,360"
.\mike-ui\preview.ps1 -States home -Open
```

- The script prints the path of each PNG. Read only the paths it printed in this run; the folder keeps old shots.
- The app writes the picture itself from its frame (`MIKE_SHOT`), so no window shows and nothing can cover it.
- `-Tag` keeps a varied shot from overwriting the plain one. `-Cursor` adds `-hover` to the name.
- The app's sources hold no harness code. `harness/harness.rs` builds the app, sets fake state for `harness.state`, and runs it. `harness/harness.json` names the module it becomes a child of (`parent`), so it reaches private fields.
- A file in `harness/stubs/` replaces the file of the same path under `src/`.
- Same state, same picture: fixed names and counts, `harness::now()` for the clock, `harness::gradient(seed, side)` for pictures, no random values.
- New UI that fake data cannot reach gets a new state, never a one-off hack. Add it to the app's state table in the same change.

The shot budget: only the states a change touches, at 1180x780 and 560x600, plus light mode for new UI. For a shared widget, pick two or three states that use it differently. Never loop over every state and size.

The three linked apps keep their older harnesses and their own scripts:

| App | Script | Variables |
|---|---|---|
| Better SoundCloud | `desktop_player\preview.ps1 -States "player,settings"` | `BSC_*`, cargo feature `ui_harness` |
| filedump | `preview.ps1 -States "vault,settings"` | `FD_*`, standalone `harness/` (its script rewrites the kit path to `../mike-ui`) |
| Better GitHub | `preview.ps1 changes,settings -Size 560x600 -Colors light` | `BGH_*`, cargo feature `ui_harness` |

## Changing the kit safely

A push here changes nothing for an app until that app moves its submodule. That is the safety, and the catch: an app does not get a fix by rebuilding.

1. Search the apps for the name being changed, before changing it:

```powershell
rg "blend_pixmap_scaled" D:\GitHub\SC-Shuffle-Tool\desktop_player\src D:\GitHub\filedump\src D:\GitHub\better-gh\src
```

2. Make the change. `cargo check --all-targets` and `cargo test`.
3. A drawn change: gallery shots at both sizes and in light mode.
4. A change to a drawing primitive: prove it in at least one app before pushing. Pull the local kit into the app's submodule, then run the app's own check and shots:

```powershell
git -C D:\GitHub\filedump\mike-ui pull D:\GitHub\mike-ui main
```

5. A change to a hot path (`blend_*`, `fill_rect`, text coverage, `present::copy_opaque`): measure before and after with Better SoundCloud's bench (`BSC_BENCH`, `desktop_player/docs/harness.md`). A still redraw at 1180x780 is 1.1 to 2.1 ms there.
6. Commit and push the kit.
7. Move each app that needs the change: `git -C <app> submodule update --remote`, the app's check, tests and shots, then commit the new submodule pointer and `Cargo.lock` in the app. Publish by the app's own rule.

Kit tests of the drawing layer came from Better SoundCloud's `canvas.rs` and compare the fast integer and SIMD paths with the plain ones. A change to a blend that breaks one is wrong, not the test.

## UI rules

`skills/ui-harness/SKILL.md` is the full standard, with the list of habits to refuse. The short form:

- **Copy siblings.** A new row, button or window takes its sizes, fills, borders, radii and fonts from an existing one. Do not invent a style.
- **Text.** Fragments, not sentences ("Shown as offline", "176 MB"). Present tense, plain words, no "you" or "your", no narration or reassurance. Never paste the request's wording into the UI. Parentheses for asides, never middle dots or `|`.
- **Cut hints.** No hint line under a control, no subtitle under a title, no tooltip on a plain button.
- **Toasts** only for problems, updates and actions with nothing else on screen to show for them.
- **Controls look like what they do.** A choice between modes is a segmented control. A button has a visible shape. Every control has a hover state that fades. A text field stands out from its panel and keeps its grey placeholder while empty.
- **Motion.** Nothing snaps and nothing pops in: hover, menus, windows and scrolling all ease.
- **Contrast.** Text at least 4.5:1. Secondary text is `ink(SECONDARY)` and nothing fainter.
- **Loading and empty.** Kept data at once, or pulsing rows shaped like the result; never a spinner. An empty state is one fragment ("No matches").
- No decorative symbols or emoji. Rows line up: labels on one left edge, controls on one right edge.
- No Windows title bar: the shell is frameless, with `ui.window_buttons` in the top right.

The user's taste, stated over time: smooth and never choppy; feature-filled and light at once (a shortcut, not a removed feature); a click acts at once; fewer menus; short plain wording; short changelog lines.

## Performance

Every frame is drawn in software, so what is drawn every frame decides how the app feels on weak hardware and under heavy CPU load. The budget an app inherits from Better SoundCloud: under 50 MB of RAM, a few percent of one core while animating, 0% idle.

### Core rules

- High-rate paths (`compose`, per-frame drawing, an audio callback) allocate nothing and log nothing.
- tiny-skia image fills and big path fills cost about 10 ns a pixel; integer/SIMD loops about 1 ns. Anything drawn every frame over more than a few thousand pixels goes through a cache and `canvas::blend_pixmap` or `blend_scaled_*`.
- Cache by whole-pixel (or quarter-pixel for icons/glyphs) size. Something that changes size every frame skips the cache.
- Mouse movement over a control redraws the interface, so a still redraw stays cheap (1 to 3 ms at 1180x780), not only an animation frame.
- Measure before and after any change to a hot path (`MIKE_BENCH` in the kit, `BSC_BENCH` in Better SoundCloud). Never reason about speed without a number.

### Proven optimization patterns (for Opus/Fable)

1. **Zero per-frame `Pixmap::new` allocations.**
   - Use `clip::push_clip` / `pop_clip` to clip text fields and regions directly onto the target instead of allocating an offscreen `Pixmap` and blending it back.
   - Draw settled menus, overlays and cards directly onto the target once `fade >= 0.999` (`Ui::menu` does this). While fading, reuse a tight-bounded scratch pixmap sized to the element plus its shadow padding (`blur * 1.5 + 2`), never a fresh full-window `Pixmap::new` every frame.
   - Pass opacity directly (`draw_image_kept(..., opacity)`) instead of rendering to a scratch pixmap and blending at reduced alpha.
2. **Single-channel (`u8`) alpha caches over RGBA.**
   - Monochrome masks (soft shadows in `ShadowMask`, icons in `ICON_MASKS`, glyph coverage in `text.rs`) only need 1 byte per pixel cropped to their non-zero bounding box: 4× less RAM, 4× less memory bandwidth, tinted in a single blend pass.
   - Note on `tiny-skia`: its `lowp::div255` computes `(v + 255) >> 8`, which has zero bias for `Color::WHITE` (`255`) but rounds up +1 per pass on darker colours. Rendering an icon mask in white once and multiplying the tint colour in `blend_icon_mask` is both faster and more accurate than multi-pass fill+stroke.
3. **SIMD + SSE2 parity and pitfalls.**
   - Hot pixel loops (`blend_span`, `fill_span_wide`, `reflect_span_wide`, `shade_span_const_wide`, `blend_shadow_span_wide`, `sample_scaled_span_wide`, `scale_bytes_wide`) run AVX2 when `wide_lanes()` is true, SSE2 otherwise, with a scalar tail.
   - Every SIMD loop needs a unit test comparing AVX2, SSE2 and scalar. Always run both `cargo test` and `$env:BSC_SSE2='1'; cargo test`.
   - **Pitfall:** Never add a branch (`movemask` + early skip) inside a memory-bandwidth-bound loop unless the skipped branch avoids loading the other buffer (like transparent runs in `blend_span`). Branching on opaque pixels in a mostly transparent/translucent stream costs +20–25%.
   - **Pitfall:** Avoid integer division inside blur/resample inner loops; precompute a 32-bit reciprocal (`((1u64 << 32) / window + 1) as u32`) and prove exactness with a unit test (`box_blur_reciprocal_matches_division`).
4. **Text and layout hot loops.**
   - Keep printable ASCII on a direct LUT (`[Option<GlyphId>; 95]`) so common UI text never touches `HashMap` or fallback fonts.
   - Lazy-load large fallback fonts (CJK, Symbols, `seguiemj.ttf`, GSUB ligatures) with `OnceLock` — saves ~50+ MB of mapped memory and startup parsing when unused.
   - Precompute font metrics (`x_height`, `cap_height`), hoist clip/gamma/colour setup outside the per-glyph loop, and avoid `.into_owned()` allocations or redundant `measure()` passes when text fits.
   - Word wrapping (`wrap_lines`) must measure `" "` once and accumulate width in O(N) — never O(N²) `format!("{row} {word}")`.
5. **Shell pacing, heavy-load resilience and minimize RAM hygiene.**
   - Pace animations to monitor refresh periods near 60 fps (`platform::animation_period`), not hardcoded 7 ms, and apply slow-frame backpressure (`period.max(frame_cost * 2).min(66 ms)`) so input never starves on slow or 100%-busy CPUs.
   - Cache OS state like `last_cursor` so `set_cursor` is called only on changes.
   - Check `platform::cloaked_by_shell` (`DWMWA_CLOAKED`) so windows on hidden virtual desktops sleep instead of animating.
   - On minimize, drop all rebuildable buffers (`release_hidden` in `shell.rs`: shrink `frame` and softbuffer `surface` to 1×1, drop `ui.scratch`, call `forget_kept`, `forget_shadows`, `forget_icons`, `clip::forget_mask`, and `text.trim_cache`). Apps on the drawing layer alone should call all five cache-release helpers in their own minimize handler.
   - Hash small integer cache keys with `FastHasher` (`BuildHasherDefault`) and single-lookup `.entry()` rather than default SipHash + `contains_key`/`get`/`insert`.

## What is next

Known gaps, in the order they pay off. Each is a task of its own; do not start one inside another task.

1. **Apps onto the upper layer.** filedump first (its widgets are the closest to the kit's), then Better GitHub, then Better SoundCloud: replace each app's own buttons, switches, segmented controls, sliders, menus, toasts and Settings rows with the kit's, one widget family at a time, with before and after shots.
2. **Themes, and Better SoundCloud onto `backdrop`.** The field is in the kit (`backdrop.rs`, first used by mike-harness); Nature and music sync are still Better SoundCloud's own. Port filedump's themes.
3. **One harness.** Move the apps from `BSC_*`, `FD_*` and `BGH_*` to `MIKE_*` and to `preview.ps1` here.
4. **Updates.** `releases.rs` parses history and `settings.rs` draws the row; the update client itself (manifest fetch, download, swap of the running exe) is still per app.
5. **Not Windows.** `platform.rs` has stubs and `identity.rs` falls back to XDG folders. `text.rs` has Mac font tables, run in Better SoundCloud and in gallery shots on an Intel Mac (macOS 15); the shell there still draws Windows' window buttons at the top right.

## Finishing a change

1. `cargo check --all-targets` and `cargo test` are clean.
2. A drawn change has gallery shots at 1180x780 and 560x600 and in light mode, read and judged.
3. No comment was added to kit code.
4. Docs match in the same commit: this file, `README.md`, `docs/harness.md`.
5. Commit and push: `git pull --rebase`, one short lowercase line, `git push`.
6. Apps that need the change are moved and checked, each by its own rules.
7. Report: each requested item as done, or not verified with the reason; the shots taken; which apps were moved.
