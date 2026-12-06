# mike-ui

A software-drawn desktop UI kit in Rust.
It is the shared interface code of Better SoundCloud, Better GitHub and filedump, taken from Better SoundCloud, which stays the reference for design, performance and quality.

No web engine and no GPU: winit (window), softbuffer and tiny-skia (drawing), ab_glyph (text).
Nothing is drawn unless something changed, so an idle app uses 0% of a core.

## Use it

Add the repository as a submodule and depend on it by path.
An app picks up kit changes on its next build after `git submodule update --remote`.

```powershell
git submodule add https://github.com/maybachmethod2027/mike-ui mike-ui
```

```toml
[dependencies]
mike_ui = { path = "mike-ui" }
```

`examples/gallery.rs` is a whole app in one file: a frameless window, a scrolled list, a search field, a right-click menu, toasts and a Settings window with Appearance, About and a changelog.

```powershell
cargo run --example gallery
```

`examples/day_ones.rs` is the Day Ones sign-in gate on its own: sign in, create account, forced two-factor, recovery codes and waiting for approval (`account` feature, on by default)

```powershell
cargo run --example day_ones
```

## What is in it

| Module | What it gives |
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

## Preview harness

`preview.ps1` builds the harness of an app and writes screenshots without the real app, its data or the network.
The harness lives in the `harness/` folder of the app, which the script hides from git through `.git/info/exclude`.
`docs/harness.md` has the details.

```powershell
.\mike-ui\preview.ps1 -States "home,settings" -Width 1180 -Height 780
```

## For coding agents

`CLAUDE.md` holds the rules, the traps, the recipes for a new app and for a control, and how to change the kit without breaking the apps on it.
`skills/ui-harness/SKILL.md` is the UI standard the kit was built by.
