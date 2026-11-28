# The preview harness

The harness is the interface of an app alone in its own process: fake state, no saved files, no network.
One state gives one picture, every time.

## How it is put together

- The sources of the app hold no harness code.
- The harness is the `harness/` folder next to `src/`.
- `preview.ps1` adds `harness/` to `.git/info/exclude`, so nothing about it is committed, not even the rule that hides it.
- The script copies `src/` into `target\harness\crate`, lays the stubs over it, adds `harness.rs` as a module and renames `fn main` to `fn app_main`.
- It writes the `Cargo.toml` of that crate from the one of the app, so the dependencies never drift.
- It builds into `target\harness` at low priority on half the cores.
- A copied file is written only when its content changed, so a second run rebuilds only what changed.

## The harness folder

| File | What it is |
|---|---|
| `harness.rs` | `pub fn main()`: calls `mike_ui::harness::enable()`, builds the app, sets the fake state for `harness.state`, runs it. |
| `harness.json` | `parent`: the module `harness.rs` becomes a child of (empty for the crate root), so it reaches the private state of that module. `include`: folders copied beside `src/` (default `assets`). `drop`: dependencies left out of the harness build. |
| `stubs/` | A file here replaces the file of the same path under `src/`. The real file stays beside it as `<name>_real.rs`. |
| `fixtures/` | Made-up input files. |

The first run in an app with no `harness/` writes this scaffold and stops.

## What `enable()` does

- Seals `mike_ui::storage`: reads return nothing and writes are dropped.
- Applies `MIKE_COLORS` to the colour scheme.
- Turns on still mode when asked: tweens and glides sit at their goal and `shell` takes no input.
- `harness::now()` returns the fixed clock `harness::NOW`, so "3h ago" never changes.

Modules of the app that touch the world (network, tray, updates, a database) are replaced by stubs.

## Variables

| Variable | Meaning |
|---|---|
| `MIKE_STATE` | The state name. |
| `MIKE_SIZE=w,h` | The size of the window in pixels. The scale is then 1 unless `MIKE_SCALE` is set. |
| `MIKE_SCALE` | The display scale. |
| `MIKE_CURSOR=x,y` | Where the cursor sits, so hover styles show. |
| `MIKE_COLORS=mode,tint` | Mode 0 dark, 1 light, 2 black. Tint 0 to 5. |
| `MIKE_SCROLL` | A scroll offset for the open page. |
| `MIKE_SECTION` | A sidebar section. |
| `MIKE_STILL=1` | No input, no motion. |
| `MIKE_SHOT=file.png` | Draw the state, write the picture, exit. Implies still. |
| `MIKE_BENCH=file` | Time `draw` and `compose` over 30 rounds without showing a window, append one summary line to `file`, and exit. |

### Benchmarking

```powershell
foreach ($s in "home","settings","menu","toasts") {
    $env:MIKE_STATE = $s
    $env:MIKE_SIZE = "1180,780"
    $env:MIKE_BENCH = "$env:TEMP\mike_bench.txt"
    cargo run --release --example gallery
}
Get-Content "$env:TEMP\mike_bench.txt"
```

Measured on Ryzen 5 7600X at 1180x780 (gallery release): `home` draw 1.26 ms (med 1.19), `settings` 1.80 ms, `menu` 1.37 ms, `toasts` 1.59 ms, compose 0.10 ms. Set `$env:BSC_SSE2='1'` to measure the SSE2 path on an AVX2 machine.

An app reads its own extra variables with `harness::variable("NAME")`, `harness::number`, `harness::flag` and `harness::pair`.
The script passes them with `-Set "NAME=value,OTHER=value"`.

## The script

```powershell
.\mike-ui\preview.ps1 -States "home,settings" -Width 560 -Height 600 -Colors "1,0" -Tag light
```

| Parameter | Meaning |
|---|---|
| `-App` | The folder of the app. Default: the nearest folder above the kit with a `Cargo.toml`. |
| `-Example` | Shoot one of the examples of the kit instead (`gallery`). |
| `-States` | State names, comma separated. |
| `-Width`, `-Height` | The size of the window. |
| `-Cursor`, `-Colors`, `-Scale`, `-Scroll`, `-Section` | The variables above. |
| `-Set` | Extra variables. |
| `-Tag` | A suffix for the file name, so a varied shot does not overwrite the plain one. |
| `-Open` | Leave the window up for clicking around. |
| `-Release` | Build optimized. |

Shots land in `target\preview\<state>-<w>x<h>[-tag].png`, and the script prints each path.
The app writes the picture itself from its frame, so nothing on screen can cover it and no window needs to be visible.

## States of the gallery example

| State | Shows | Varied by |
|---|---|---|
| `home` | The page: buttons, segmented control, slider, switch, the list. | `MIKE_SCROLL`, `MIKE_CURSOR` |
| `settings` | The Settings window. | `MIKE_SECTION` 0 General, 1 Appearance, 2 About. `MIKE_SCROLL` |
| `menu` | The right-click menu at the cursor. | `MIKE_CURSOR` |
| `toasts` | Three toasts held on screen. | |
| `empty` | A search with no matches. | |
| `loading` | The pulsing rows. | |

## Shot budget

Shoot only the states a change touches, at 1180x780 and 560x600, plus light mode (`-Colors "1,0"`) for new UI.
Name three faults in each shot, then fix them or say why they stay.
