# AGENTS.md

Guide for coding agents working in this kit or in an app built on it.
Better SoundCloud (`SC-Shuffle-Tool/desktop_player`) is the reference: when the kit and Better SoundCloud disagree on a look or a behaviour, Better SoundCloud is right and the kit is fixed.
When this file disagrees with the code, the code is right: fix this file in the same change.

## What this is

A software-drawn immediate-mode UI kit in Rust: winit, softbuffer, tiny-skia, ab_glyph.
Apps add it as a git submodule and depend on it by path.
A change here reaches every app on its next build, so a changed signature is a change to every app.

## Commands

| Purpose | Command |
|---|---|
| Type check | `cargo check` |
| Tests | `cargo test` |
| Run the gallery | `cargo run --example gallery` |
| Shots of the gallery | `.\preview.ps1 -States "home,settings"` |
| Shots of an app | `.\mike-ui\preview.ps1 -States "home"` from the app |

## Hard rules

1. No comments in code. Names say what; a rule that needs a sentence goes in a doc.
2. Names are plain whole words: `equalizer_frequencies`, `track_changed`, `next_index`. No abbreviations (`cfg`, `btn`, `idx`).
3. The smallest change that does the job. No new dependency without a need every app shares.
4. Nothing app-specific in the kit: no service, no brand colour, no app name. An app sets its accent with `color::set_accent` and its name through `identity!`.
5. Any change to what is drawn gets harness shots, read and judged, before it is called done (`docs/harness.md`).
6. Scratch files go in a temporary folder, never in the repository.

## How an app is built on the kit

- **State.** One struct holds everything, with a `Ui<Control>` in it. `Control` is the enum of every clickable thing of the app.
- **Frames.** `shell::run` draws only when a frame is stale or `App::animating()` is true. An idle window costs nothing.
- **Hit areas.** Draw code pushes `(Area, Control)` as it draws. The last one drawn wins. Inside a scrolled layer set `ui.layer` and use `push_local`, which clips the area to the visible part.
- **Hover.** `ui.hover_amount(control)` is 0 to 1, eased (120 ms in, 200 ms out). Mix styles with `mix(off, on, amount)`; never switch on a bool.
- **Clicks.** `App::press` gets the control under the cursor and acts at once in one `match`.
- **Animation.** A `Tween` field, `toward` when the goal changes, `value()` in drawing, `running()` in `App::animating`. A `Glide` for a spring.
- **Scale.** Every pixel constant is multiplied by `ui.scale`. No bare pixel numbers.
- **Colour.** Drawing code never names a panel colour: `ink(alpha)` is the text and line colour, `surface(level, alpha)` a panel grey, `paper()` the ink on filled pills, `shade()` the backing of pills over a picture, `pure_white()` text over pictures. The accent has one job in an app.
- **Workers.** Network and disk run on threads that answer through the `EventLoopProxy`; `App::event` applies the answer.
- **Saving.** `storage::write_json_soon` writes on a writer thread. Nothing writes on the interface thread.
- **Identity.** `identity!("App Name")` reads the version and the authors from the `Cargo.toml` of the app. The About rows, the update row and the data folders follow it.

Mistakes this design invites:

1. A new animation never moves: its `running()` is missing from `animating()`.
2. A control inside an overlay closes the overlay: the veil is drawn first and the card pushes its own control over it, so every control of the card is pushed after both.
3. Harness code that touches the world: everything that reads or writes outside the process goes through `storage` or through a module a stub can replace.
4. Blocking the interface thread: no HTTP, no file read of unknown size, no sleep in `press`, `tick`, `draw` or `event`.

## Recipe: a new app

1. `cargo new`, add the submodule, add `mike_ui = { path = "mike-ui" }` and `authors` in `Cargo.toml`.
2. Copy the shape of `examples/gallery.rs`: a `Control` enum, a state struct with `Ui<Control>`, `impl App`, and `shell::run`.
3. `main.rs` exposes `pub fn identity() -> Identity` and `Application::new(proxy)`, so the harness can build the app with fake state.
4. Settings window: `settings_begin`, rows, `settings_end`. Every app has Appearance (`appearance_rows`) and About (`about_rows`, `update_row`, `release_list`).
5. Run `.\mike-ui\preview.ps1` once: it writes the `harness/` scaffold. Give `harness.rs` a state per page, with fixed fake data.
6. Shoot 1180x780, 560x600 and light mode. Judge each shot.
7. Keep everything that touches the world in a few small modules, so a stub can replace each.

## Recipes: controls

Each one has a working example in `examples/gallery.rs`.

| Need | Use |
|---|---|
| Main action | `ui.button(.., filled: true, ..)` |
| Second action | `ui.button(.., false, ..)` or `ui.pill(.., Pill::Outlined, ..)` |
| Button in the top bar | `ui.bar_pill`, `ui.round_button` |
| Bare icon | `ui.icon_button`, `ui.toggle_button` |
| On or off | `ui.switch` |
| Two to four modes | `ui.segmented` |
| A value | `ui.slider`, read back with `ui.slider_fraction` while dragging |
| Text | `ui.field` with a `TextEdit`, keys through `shell::edit_key` |
| Long content | `Scroll`, `clip::push_clip_faded`, `ui.scrollbar`, drag through `ui.scroll_track` |
| Right-click | `ui.menu` with a `Tween` for its fade |
| Window over the page | `ui.veil`, `ui.card`, `ui.close_button` |
| Result nothing else shows | `Toasts::done`, `Toasts::failed`, drawn by `ui.toasts` |
| Waiting on data | `ui.skeleton_rows` |
| Nothing to show | `ui.empty_line` |

## UI rules

- **Copy siblings.** A new row, button or window takes its sizes, fills, borders, radii and fonts from an existing one.
- **Text.** Fragments, not sentences ("Shown as offline", "176 MB"). Present tense, plain words, no "you" or "your". Parentheses for asides, never middle dots or `|`.
- **Toasts** only for problems, updates and actions with nothing else on screen to show for them.
- **Controls look like what they do.** A choice between modes is a segmented control. Buttons have a visible shape. Every control has a hover state that fades. Text fields stand out from their panel.
- **Motion.** Nothing snaps and nothing pops in.
- **Contrast.** Text at least 4.5:1; secondary text is `ink(SECONDARY)` and nothing fainter.
- No decorative symbols or emoji. Rows line up: labels on one left edge, controls on one right edge.

`skills/ui-harness/SKILL.md` has the full standard.

## Performance

- High-rate paths allocate nothing and log nothing.
- tiny-skia image fills and big path fills cost about 10 ns a pixel; integer loops about 1. Anything drawn every frame over more than a few thousand pixels goes through a cache and `canvas::blend_pixmap`.
- Rectangles on whole pixels take the fast path of `fill_rect`. Round the edges of lines and dividers.
- Mouse movement over a control redraws the interface, so a still redraw stays cheap (3 to 10 ms at 1180x780).
- Measure before and after a change to a hot path.

## Where code lives

All under `src/`. `README.md` lists what each module gives.
`widgets.rs`, `settings.rs` and `toasts.rs` are `impl Ui<C>` blocks; `ui.rs` holds the struct.
Sizes and durations are constants at the top of `ui.rs`, `widgets.rs`, `settings.rs` and `motion.rs`.

## Finishing a change

1. `cargo check` and `cargo test` are clean.
2. A drawn change has gallery shots at 1180x780 and 560x600, and in light mode.
3. Docs match: `README.md`, `docs/harness.md` and this file.
4. Commit with one short lowercase line and push. Never force push.
5. Each app moves to the new kit commit with `git submodule update --remote` and its own check.
