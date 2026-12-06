# mike-ui

personal UI kit written Rust-first for slop projects

mike-ui is written using winit, softbuffer, tiny-skia, and ab_glyph

## use

add the repo as a submodule and make sure your project dependencies includes it

```powershell
git submodule add https://github.com/maybachmethod2027/mike-ui mike-ui
```

```toml
[dependencies]
mike_ui = { path = "mike-ui" }
```

`examples/gallery.rs` includes a app that has a frameless window, scrolled list, search field, a right-click menu, toasts and a Settings window with Appearance, About and a changelog for templating future projects

```powershell
cargo run --example gallery
```

`examples/day_ones.rs` is the Day Ones sign-in gate on its own: sign in, create account, forced two-factor, recovery codes and waiting for approval (`account` feature, on by default)

```powershell
cargo run --example day_ones
```

## included

| module | purpose |
|---|---|
| `color` | Colour tokens that follow the scheme (Dark, Light, Black, six tints): `ink`, `surface`, `paper`, `shade`, `pure_white`, `accent`, `red`, `gold`, `green`, `amber`. |
| `canvas` | Shapes, images, shadows, blends, gradients, the kept-picture cache. |
| `clip` | A clip stack with soft edges for scrolled areas. |
| `icons` | Line icons drawn from paths (`Icon`, `draw_icon`). |
| `text` | `TextRenderer`: system fonts, colour emoji, measuring, fitting, alignment. |
| `text_edit` | The caret, selection and editing of a single-line text field. |
| `clipboard` | Text to and from the clipboard. |
| `motion` | `Tween`, `Glide`, the shared durations, the speed and curve settings, still mode. |
| `ui` | `Ui<Control>`: hit areas, hover fades, scroll state, layers, the size constants. |
| `widgets` | Buttons, pills, round and icon buttons, switch, segmented control, slider, scroll bar, text field, menu, window buttons, cards, loading rows. |
| `toasts` | A toast stack that slides and fades. |
| `settings` | The Settings window, its rows, `Appearance` (mode, tint, motion, zoom), About and the changelog list. |
| `releases` | Version order, release history parsing, changelog lines and dates. |
| `identity` | The name, version and authors of the app (from its own `Cargo.toml`) and its data folders. |
| `storage` | JSON files written by a writer thread, a log, and the seal that stops all of it in the harness. |
| `shell` | The window and event loop: the `App` trait, a frameless window, a redraw only when stale or animating. |
| `present` | The copy of a drawn frame into the window buffer. |
| `platform` | Windows details: frameless hit testing, dark title bar, cloak on first show. |
| `harness` | Preview states from `MIKE_*` variables, a fixed clock, shots written as PNG. |

## preview/debug

`preview.ps1` builds the harness of an app and writes screenshots without the real app, its data or the network. you can find the source at `harness/` (git excludes it)

```powershell
.\mike-ui\preview.ps1 -States "home,settings" -Width 1180 -Height 780
```

## for coding agents

`CLAUDE.md` holds the rules, traps, recipes for a new app and for a control, and how to change the kit without breaking the apps on it. `skills/ui-harness/SKILL.md` is the UI standard the kit was built by.
