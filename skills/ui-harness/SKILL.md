---
name: ui-harness
description: Build and use a standalone UI preview harness to screenshot and check UI changes without the host app, and hold UI text, layout, views, controls, states (empty, loading, error), keys, colour schemes, motion and drawing cost to one strict, quiet standard - no filler text, no decorative icons, nothing that pops or jumps. Use for any UI change (text, layout, settings rows, toasts, tooltips, labels, lists, menus, search fields, themes, animations), for a new page, window or panel, for reproducing a UI bug from a screenshot, and for starting the UI or the preview harness of a new project.
---

# UI harness and UI standards

> **Quickstart (read first, any model):**
> 1. **Human UI, zero slop:** short, natural labels; never pack `Name: description (free)` into one line; no semicolons, colons, or filler essays in UI copy; no decorative symbols; `user-select: none` on chrome.
> 2. **Spatial discipline:** cap row/form reading width (`~720-920 px`) so labels and values stay connected; center empty full-screen states; never repeat a selected sidebar tab above a section group; center icons mathematically (never hardcoded pixel offsets).
> 3. **SRE reliability:** bound filesystem/network work, auto-create log directories before redirecting output, make imports/writes atomic and idempotent, keep automated checks as hard gates, and state on line 1 if a restart/reinstall is needed.
> 4. **Verify visually:** shoot only the states you touched (default + narrow + light mode if themed), inspect the PNGs, name 3 faults per shot, and fix them before replying.

Four parts. First, how to see a UI change: a preview harness, screenshots and a shot budget. Second, what good UI looks like: text, states, layout, views, controls, keys, colour and motion. Third, how to keep it smooth, reliable and cheap to draw (Google SRE + performance). Fourth, the traps a hand-drawn or web-wrapped UI sets.

This skill is the shared UI format for one user's projects. Its rules come from these:

- **FL Bridge** (studio multiplayer): an in-app overlay plugin built with Dear ImGui. Harness: `preview.bat`.
- **Better SoundCloud** (SC-Shuffle-Tool `desktop_player`): a desktop music player in Rust that draws every pixel in software (winit, softbuffer, tiny-skia, ab_glyph). Harness: `preview.ps1`. Its whole interface was built by following this skill.
- **x64-zt-gui**: a small Rust tool with the first standalone harness (see "Standalone" below). Its `harness/` stubs `storage` and `shortcut` and reads made-up logs from `harness/fixtures/`; `preview_run.ps1` builds and shoots it.
- **filedump** (`D:\GitHub\filedump`): a tray file vault in Rust on Better SoundCloud's drawing code, built from the start with a standalone harness. Harness: `preview.ps1`, states set by `FD_STATE`, `FD_SIZE`, `FD_CURSOR`, `FD_COLORS`, `FD_BACKGROUND` and `FD_STILL`.
- **mike-ui** (`D:\GitHub\mike-ui`): the shared Rust UI kit taken from Better SoundCloud, used by apps as a git submodule. It holds the tokens, the widgets, the Settings window, the window shell and the harness itself: `mike_ui::harness` reads `MIKE_STATE`, `MIKE_SIZE`, `MIKE_CURSOR`, `MIKE_COLORS`, `MIKE_SCROLL`, `MIKE_SECTION` and `MIKE_STILL`, and with `MIKE_SHOT=file.png` the app writes its own picture and exits. `mike-ui\preview.ps1` builds the standalone harness of any app from its git-excluded `harness/` folder (`harness.rs`, `harness.json`, `stubs/`, `fixtures/`). A new Rust app starts from it (`CLAUDE.md`, `examples/gallery.rs`): its tokens and shared widgets are already built.

The rules apply to any desktop or web UI. Where a rule names a detail of one stack, use the equivalent in yours. Numbers (pixels, milliseconds) are the values these projects settled on: start from them, and keep a project's own value once it has one. When a project settles a UI rule that holds for any app, add it here, so every project gets it.

### Start a new project in this order

1. **Name one visual reference per page** (see "Layout"). When the user sends a screenshot of a reference, match its structure in the app's own style.
2. **Set the tokens before the first page**: the colour tokens (see "Colour, themes and schemes"), one secondary text level, the accent's one job, the radii, the row and pill heights, the type sizes and the durations (see "Motion"). They sit together at the top of one file.
3. **Build the shared widgets once**: filled pill, outlined pill, round icon button, switch, segmented control, slider, text field, scroll bar, menu, toast, settings row, the per-item hover amount and the tween. Every later control copies one of them.
4. **Build the harness before the second UI iteration** (Part 1), with its fake state, its script and its state table.
5. **Write the UI record** below.
6. **First shots**: the default size, the narrow size and light mode.

### Keep a UI record in each project

Each project's CLAUDE.md keeps four short UI sections. Later work reads them first.

- **The UI harness**: the build flag, the script, every state and every environment variable.
- **Standards this app settled on**: each decision with its constants and function names ("Orange only for Sign in", "Hover fades in over 120 ms, out over 200 ms").
- **The user's directions**: the user's stated taste, one line each, newest last ("Smooth, never choppy", "Fewer menus").
- **Harness gaps**: what the harness cannot show yet, and what to add.

Repeat the most important rules of this skill there too. A rule that lives only in a skill is easy to forget in a long session.

How to write the record:

- **A decision carries who made it and when**: "(the user's call, November 2026)". Record what was tried and dropped as well ("23 px was too loose", "the corner disc was removed"), so it is not tried again.
- **Do not undo a recorded decision** unless the task asks for it.
- **When the record outgrows CLAUDE.md, split it**: one doc per area (harness, UI standards, each main view), and a table in CLAUDE.md that says which doc to read before which work. Write the docs one sentence per line, so a search hit is the sentence that matters.
- **The code is right.** When a doc and the code disagree, fix the doc in the same change. A changed size, wording or behaviour changes its doc in the same commit.

## Part 1: see the change before you claim it

### The harness

A harness is the UI alone in its own process, without the host app (a DAW, a game, a browser extension's host) and without real data (an account, a network, saved files). If the project has no harness, build one before the second UI iteration. It pays for itself at once.

- **Standalone, outside the app and its git history.** This is the preferred shape for a new project (x64-zt-gui is the model). The app's sources hold no harness code: no feature, no define, no environment variable, no fake data. The harness is its own crate in a `harness/` folder next to `src/`:
  - `harness/build.rs` copies the app's `src/` and `assets/` into `OUT_DIR`, replaces each module that touches the world (storage, shortcuts, network, tray, updates) with a stub of the same name from `harness/`, adds `pub mod harness;` to the UI module, and renames the app's `fn main` so the harness's own `main` runs instead.
  - `harness/harness.rs` becomes a child module of the UI module, so it reaches private state without the app exposing anything. It holds the fake state, the environment variables and its own event loop wrapper.
  - The script writes `harness/Cargo.toml` from the app's `[dependencies]` (with an empty `[workspace]` table), so the two never drift, and builds into `target\harness`.
  - `harness/`, the preview script and any run script are listed in `.git/info/exclude`, not in `.gitignore`. Nothing about the harness is committed, not even the rule that hides it.
  - The app is written with those seams from the start: everything that reads or writes outside the process sits in a few small modules a stub can replace.
  - A stub may reuse part of the real module: filedump's `harness/stubs/platform.rs` pulls the real file in as a child (`#[path = "platform_real.rs"] mod real;`, copied there by `build.rs`) and re-exports the harmless functions, so only what touches the world is faked.
  - Files the app embeds from outside `src/` (`include_bytes!("../server/cert.pem")`) are copied into `OUT_DIR` at the same relative place, or the harness does not build.
  - The app may offer a few plain fields the harness sets and the app never does, instead of any harness code: filedump has `still` (take no input), `fixed_size` (draw at one size whatever the DPI) and `fixed_now` (the clock "3h ago" is measured from).
  - Windows-only dependencies the harness does not use (a shortcut writer) are left out of the written `Cargo.toml`.
  - Made-up input files sit in `harness/fixtures/` (x64-zt-gui's logs), never in the app's tree.
- **One build flag (older projects).** FL Bridge, Better SoundCloud and better-gh compile the same UI sources into a small exe with a define or a feature (`FLB_HARNESS`, the cargo feature `ui_harness`). Keep every harness-only behaviour behind it, so the shipped binary never gets it. Build into a separate output folder (`target\harness`), so the harness never replaces the real build.
- **No side effects.** The harness installs no global hooks, opens no network connections, joins no lobby, and reads or writes none of the user's files. Logs or a *copy* of the settings go to `%TEMP%\<app>-preview\`. It can run while the real app runs. New start-up work, saves and threads check the flag before they touch anything.
- **Same state, same picture.** The fake data is fixed: the same names, counts and times, and a fixed clock for anything drawn ("3h ago" is measured from a constant, not from now). No random values. Two shots of one state are the same image, so a difference between two shots is the change.
- **Environment-driven.** Every shot is set up from environment variables, so a screenshot run needs no clicks. A useful set:
  - the state or page (`*_STATE`, `*_TAB`, `*_PAGE`, `*_SECTION` for a sidebar section),
  - the window size and the DPI scale (`*_SIZE=w,h`, `*_SCALE`),
  - a cursor position, so hover styles show in a still shot (`*_CURSOR=x,y`),
  - "still": ignore the real mouse and keyboard while capturing (`*_STILL=1`),
  - a scroll offset for the open page (`*_SCROLL=px`),
  - the theme and the colour scheme (`*_THEME=style,speed,...`, `*_COLORS=mode,tint`),
  - an animation held at a fraction, to see a transition mid-way (`BSC_GLIDE=0.5`),
  - an open menu or drop-down (`*_MENU=1`, `*_MENU=song`), and a row held mid-drag (`*_DRAG=1`),
  - typed text in a field (`*_FILTER=text`), so a filtered list and its "No matches" line show,
  - the states a list goes through: loading, empty (`*_EMPTY=1`), offline (`*_OFFLINE=1`), and work at a percentage (`BSC_UPLOAD=42`, then `100` for the finished state),
  - who is looking: own profile, a role (`*_ROLE=host|guest`), signed out,
  - a timed mode that measures drawing cost instead of showing the window (`*_BENCH=file`, see Part 3),
  - any toggle that one state needs (the idle dim, paused, a stand-in banner, the toast stack).
- **Fake state.** The harness opens on fake data that covers the variants: a 40-item list, two accounts, gradients standing in for artwork (a different one per item), fake history and fake play counts. Pick entries so that one is normal, one has each tag, one has an error, one is pending, and one is long enough to wrap or scroll. The fake fills the same data the UI reads. It opens and sends nothing.
- **New UI gets a new state.** When new UI cannot be reached from the fake data (in a session, hosting, an error, the card after an update), add a state value to the fake-state function. Do not add a one-off hack. Add the state to the state table in the same change.
- **A state table in the docs.** One row per state: its name, what it shows, and the options that vary it. Without the table, states get built twice.
- **A one-command screenshot script.** The script builds the harness, starts it, sizes the window, waits for the opening animations to settle (about 700 ms), captures the client area, closes it and prints the PNG path. It takes several states in one run: `.\preview.ps1 -States "player,settings" -Width 1180 -Height 780 -Cursor "300,250"`. Name shots by state and size: `build/preview/tab<T>-page<P>-<W>x<H>[-state].png`, `target\preview\<state>-<w>x<h>[-hover].png`. Add an `open` mode that leaves the window up, so a person can click around in it.
- **Capture the window itself.** On Windows, `PrintWindow` on the client area captures the window even when other windows cover it. The script makes itself DPI aware, or a scaled display crops the shot to its top-left part. A window taller than the screen is clipped, so stay under the screen height.
- **Small windows shoot at their own size.** A mini player or a pop-up window is shot at its real size (380x176), not inside a big window.

Running it from an agent shell:

- **Variables do not last between tool calls.** Set an extra variable in the same command line as the script (`$env:BSC_SECTION = "2"; .\preview.ps1 -States settings`), and clear it before a shot that must not have it.
- **The first shot after a build can fail** because the new exe's window was not up in time. Run the same command again.
- **Close harness windows by path, never by process name.** The user's real app has the same name and may be running.
- **The real app may look signed out from an agent shell**, when the shell runs in a sandbox with its own copy of the app data folders. The harness does not care. For a check in the real app, start it through the system shell or ask the user.

### The shot budget

Each shot costs seconds and context. Take few, chosen ones.

- Shoot only the states your change touches, at two sizes: the minimum or narrow window and the default. (FL Bridge: 660x440 and 920x640. Better SoundCloud: 560x600 and 1180x780.)
- For a shared helper (a row builder, a pill drawer, a spacing or colour constant), pick 2 or 3 states that use it differently. Never loop over every state and every size: a 27-shot pass was called excessive.
- For new UI in an app with colour schemes, add one shot in light mode (or the scheme least like the default). Colours that work on dark often fail on light.
- For a new list or page, shoot its empty state and its loading state once.
- To reproduce a bug from a user's screenshot, shoot at the screenshot's size first. At 100% scale, screenshot pixels equal UI units.
- Check high DPI with scale 1.5 or 2 only when the change touches sizing.
- Read only the PNG paths the script printed in this run. The folder keeps PNGs from older builds.
- Shot names do not include the environment variables. When you vary one (a theme, a section, a cursor) across shots of the same state and size, copy each shot to the scratchpad under its own name before the next run overwrites it.
- Batch the shots of one pass into one command.

### Requests with many UI bullets

1. Number the bullets. For each one, write the exact text or function it touches.
2. Search for every quoted string at once (`"Username|Check for updates|Detached"`), not bullet by bullet.
3. Read each function once, make all the edits, then shoot. Do not alternate between reading and editing.
4. In the reply, mark every bullet "done" or "not verified (why)". Never let a bullet disappear silently. Say plainly which UI the harness could not show.

### Look at your shot like a critic

A model that just wrote a page tends to call its own shot "looks good". Before the reply, write down three faults in each new shot, then fix them or say why each one is fine. Check these in order:

- **Alignment.** Every repeated element (a bullet, an icon, a title, a date) starts at the same x as its siblings, and baselines line up. A shared helper that worked for one caller can break for another. In ImGui, for example, `TextWrapped` puts the cursor back at the window's left edge, so an indented list loses its indent after the first line.
- **Spacing.** The gaps between lines of one item are smaller than the gaps between items. No item has much more empty space than its content needs. Nothing floats or is cramped.
- **Collisions at the narrow size.** A new button on one side of a bar pushes into a centred element (a search pill) at the narrow width. After adding anything to a bar, shoot the narrow size. Lay out the side groups first, then put the centred element at the larger of the true centre and the end of the left group plus a gap.
- **Chrome.** Count the borders, dividers and background fills around each piece of content. A single line of text inside a rounded card, under a header line, with padding on every side, is too much. Fills, borders and hover states match the siblings.
- **Colour.** The accent colour means one thing in the app (see "Colour, themes and schemes"). Do not spend it on decoration. In a light-mode shot, look for dark-mode literals left behind: a fade to black, a white border on white, white text that is not over a picture.
- **Text.** Look for text that is cut off, in the wrong case or wordy, for words repeated on every row ("Version 0.1.24", "Version 0.1.23" ...), and for a heading that repeats the selected tab.
- **Habits.** Go through "Defaults to refuse" in Part 2. Each line found in the shot is a fault.

### A new page copies its siblings

A new page, list, overlay, row or button follows the ones next to it: their row height, sizes, fills, borders, radii, labels, hover colour, fonts and padding. Take divider lines from them only if the new page is also a list of setting rows (see "Long lists"). Do not invent cards, header bars or new colours for one page. Do not add a control that already lives on another page, such as a second "Check for updates" button.

## Part 2: UI standards

### Defaults to refuse

A model that writes UI adds these by habit. The user removed each one from these projects at least once. Look for them in every new shot.

| Habit | Instead |
|---|---|
| A hint line under a control, a tooltip on a plain button, "Right-click to ..." | Nothing. The title is enough (see "Cut text") |
| A subtitle or an intro sentence under a page title | The title and a count |
| An icon, emoji, dot or glow in front of a label, to fill space | No symbol unless it carries state |
| A card, a border and a header bar round every piece of content | Content straight on the page. A picture stands on the background with a drop shadow |
| A black box behind text that lies over a picture | A soft dark haze with no edge, or a text shadow |
| "X · Y", "X \| Y", "X • Y" | Parentheses, commas, or a small icon in front of each value |
| A toast that confirms what the screen already shows | No toast |
| A spinner, or the word "Loading..." | Kept data at once, or pulsing rows shaped like the result |
| An empty state with a picture, a paragraph and a button | One fragment: "No likes", "Nothing queued" |
| "Something went wrong" | The real reason in a few words |
| An ellipsis on a long title | A marquee with soft edges |
| The accent colour on every button, switch and link | One job for the accent |
| A glossy border, a gradient fill, a glow | Flat fills. At most a button border lit gently from above |
| A badge on the active item, on top of its highlight | One signal. The item's own control shows the state |
| The same choice in two places | One place. The second one goes |
| A close button on a page | The bar button that opened the page, and Escape |
| A pop-up window for something used beside the content | A side panel. The content moves over |
| A dropdown or a row of switches for two or three modes | A segmented control |
| A label beside a picture or icon that already says it | The picture alone (an account pill: picture and arrow, no name) |
| The domain's jargon, or the API's field name ("scrobbles", "permalink") | The plain word ("Played", "Track link") |
| A feature faked when the service cannot do it | Leave it out, and tell the user why in the reply |
| A settings section or menu with a single item | Fold it into a related one |

### Text

UI text includes toasts, chat system lines, setting titles, hints, tooltips, labels, buttons, empty states and update prompts. It is short and factual. It says what happened or what the option does, nothing more.

- **Prefer a fragment to a sentence.** "Saved Song.flp", "Shown as offline", "Relay connected", "Link copied", "176 MB".
- **No narration** of what the program or other people's apps will do: "Everyone else saves their copy too", "Sending it to everyone".
- **No reassurance or filler**: "You're in sync", "Don't worry", "Heads up", "Say hi".
- **No navigation inside a toast**: "Change this in Settings > Recording". Do not join a reason and an instruction in one line.
- **Present tense for states**: "Playing separately", "Playing along", not "Detached" / "Reattached".
- **Plain words for people who barely use programs**: "Lock room", not "Approve each person who joins". "Share session publicly", not "Show in the online session list". Use sentence case.
- **Buttons are one or two words, a verb or a place**: "Shuffle", "Play", "Station", "Open", "Clear", "Show more", "Add songs". A back button names where it goes ("Playlists"), not "Back".
- **Destructive red text is one direct standard word, never prompt regurgitation.** A red menu item or confirmation button uses the standard verb ("Delete", "Remove", "Stop", "Reset"), never euphemistic or prompt-parroted phrasing like "Put it away". Context menu labels stay crisp and direct ("Videos", "Open folder", "Copy name", "Delete"), dropping repetitive possessives ("Open its videos", "Show its folder", "Copy its name").
- **Do not paste the request into the product.** The user's prompt explains *why* they want a change. That explanation is for you, not for the UI. Do not turn the prompt's wording, reasoning or examples into labels, hints, tooltips, comments or docs. Write what the end user needs to see, in your own short words.
- **Label + description hierarchy (human copy, never machine syntax).** Never join a service or control name and its explanation into one bold line with a colon, semicolon, dash, or stacked parentheticals (`"fal: pictures, thumbnails and sound effects (paid, always asked first)"`). Put the short proper name (`fal`) on line 1 in primary ink, and a plain human phrase (`Images, thumbnails, and sound effects`) in secondary ink below it. Avoid `;`, `:`, `—`, and robotic prose in UI text; write the way a real product designer writes for humans.
- **Avoid "me", "you", "your" and "for you"** unless the sentence truly needs them. "Shown as offline", not "You are shown as offline". "Saved", not "Saved for you". Keep them where they carry meaning, for example a "you" badge on the user's own row in a people list, or "Waiting for Sam to let you in". The same rule holds for code comments and repo docs: do not write about the user or the assistant. Write about the code.
- **Changelog lines are UI text.** One plain line per change, about eight words at most, with no ticket numbers and no internal names: "Share button copies the song link".

### Empty, loading and error states

Every list, page and panel has these three states. Design them with the view, not after it.

- **Empty is one fragment** that names what is missing: "No likes", "No comments", "Nothing queued", "No one yet". Inside a list or section, show secondary text where the first item would be. When an entire screen is empty (first-run Home, an empty inbox, unlinked Stats), centre a calm focal block vertically and horizontally with one clear primary action (plus one optional secondary action such as Import) instead of leaving text huddled in the top-left corner or rendering multiple empty form sections ("Pending: None", "No questions").
- **Say why it is empty when there are two reasons.** A filter with no hits says "No matches". The same list with nothing in it says "No likes". A time range with nothing says "No likes from then".
- **"Yet" only for a list that fills by itself over time** ("No messages yet", "No friends sharing yet").
- **Never open an empty view.** When there is nothing to show (no lyrics for this song), keep the current view and say so in a toast.
- **Loading shows kept data first** (see "Instant clicks"). With nothing kept, show up to four placeholder rows or tiles shaped like the result (a picture square, a title bar, a second bar) that pulse one after another. No spinner and no "Loading" text.
- **A refresh under shown results is quiet.** The results stay. A short light sweeping along the foot of the field is enough. A failed refresh keeps what is shown.
- **Results arrive, they do not pop.** New rows fade and rise about 8 px over about 260 ms, each row about 35 ms after the one above. A refresh that brings the same items changes nothing on screen.
- **An error states the reason.** Show the service's own reason when it gives one ("Permalink has already been taken"). Use a warning toast only when nothing on screen can show the failure.
- **Fall back before failing, and say so in the row.** A missing helper program lowers the quality instead of blocking the feature, and the row's value line says it ("Best: needs ffmpeg, else 128 kbit").
- **Retry quietly.** A picture that failed to load is asked again after about 30 s while it is on screen.
- **Long work with a known size shows a real progress bar**, then the result in the same place. When the user closed the view meanwhile, the result comes as a toast.

### Toasts are rare and small

- **Only for problems, updates, and actions with nothing else on screen to show for them** ("Link copied", "No lyrics for this track"). Before adding one, ask what the screen shows without it. If the answer is the result, add none.
- **No toast for these**: a like, a skip, a reorder, a shuffle, a list change, "Up to date", "Signed in as ...", "Continue in the browser", or anything a status line, a changed button or an updated list already shows.
- **Small.** A compact pill or card as wide as its text (Better SoundCloud: 140 to 460 px, 44 px tall), no title line, at most two lines, and an optional button inline on the right.
- **The badge is the kind.** A small solid round badge and the text share one colour: a green check for done, a red cross for failed, the ink colour for a notice (an update, a friend's message). FL Bridge uses amber for a warning.
- **One place.** Toasts sit centred near the foot of the window. They rise into place with a small overshoot while fading in, and sink while fading out. They never slide in from a side. The stack moves with an ease when one leaves.
- **The same text twice merges** into the toast already shown. A click closes a toast.

### Cut text that a control explains by itself

Most hint text is noise. Remove about 90% of it. Keep a hint only when the control cannot explain itself. When in doubt, no text beats some text: a missing hint costs nothing, and a wall of text costs every reader.

- **Tooltips and right-click hints follow the same rule.** No hover tooltip on a control that explains itself. No "Right-click to ..." captions: they are ugly, and few people read them. If an action needs a hint to be found, give it a visible button or a standard key (Esc to clear, Delete to remove) instead.
- **Moving text into a tooltip is not cutting it.** "Help and defaults now show when you hover the setting name" keeps the same wall of text, only hidden. Delete the hint. Keep a tooltip only for the few hints that pass the rules below.
- **A self-explaining control gets no hint.** "Username" with a text box needs nothing under it.
- **A control only experts use gets no lecture either.** A "Steam ID" field is there for tech-savvy people. Others skip it, and a paragraph under it is just a wall of text. A title is enough.
- **Keep a hint when the effect is surprising or not visible**: what a setting changes for other people, a cost (CPU, bandwidth), or a state that cannot be reached right now ("Host a session to play").
- **A value line states a fact, not a description.** Under a setting's title, show its current state or cost ("93% heard, Best, shared", "820 MB"), not a sentence about what the setting is.
- **Remove whole rows that do nothing useful** ("Check for updates" when the updates run anyway). Keep the stored setting and its default: users who turned it off keep it off.
- **Do not repeat the title in the hint.** If the title says it, the hint goes.

### Layout

- **Scale every pixel constant** by the DPI scale (`N * s`). No bare pixel numbers. Base widths on the available content region, never on a fixed window width.
- **Still things sit on whole pixels.** Round the position of anything that is not moving, so a 1 px border is one crisp line and a picture is not blurred by half a pixel.
- **Rows line up.** Labels share one left edge and controls one right edge. The title, its control and its switch share one vertical centre. Check the first row of each page: a heading pad added inside the row body pushes the first title above its field. Put the pad above the row instead.
- **Groups stay grouped.** Related checkboxes form one block with even spacing. A stray `Spacing()` at the top of a helper doubles the gap.
- **A title and its second line sit close.** Under a 16 px title, the second line starts 19 to 20 px below the title's top. 23 px was too loose.
- **Separators: parentheses and commas, no middle dots, no bars.** "Guest (Playing separately, FL 24.2.2)", "Likes (mjkzy)", "Lyrics from LRCLIB (Artist - Title)". Never "X · Y" or "X | Y". In a row of facts, a small icon in front of each value does the separating (a play icon before the play count, a clock before the length). Show a tag only when it differs from the normal case, for example the version only when it does not match. Two links side by side are two buttons or two links with a gap, not text joined by a dot.
- **No decorative symbols or emoji.** No dot, bullet, glow or icon in front of a timestamp, a size or a label just to fill space. A symbol stays only when it carries state the text does not: a green or grey presence dot, a red error mark, a verified tick. Even then, no blur or glow: a small flat shape reads cleaner.
- **No heading that names the obvious.** A list of projects under "Workspace" needs no "Projects" caption. A group label earns its place only when a page has several groups, or when the list content is not clear from its items. Settings pages with many groups keep their group labels.
- **Fewer menus.** No settings section or menu with a single item. Fold it into a related one (an Equalizer section went into Audio).
- **One place for one choice.** A second control for a choice that already has a home is removed (a genre button in the top bar went, because the genre chips on the list page already chose).
- **Rarely used features do not take prime space.** Minigames sat on the main Session page and moved to a Settings page. Keep only the part that needs attention right now (a "Resume" card).
- **Narrow windows stack.** At the minimum size, a row's control (a segmented control, a slider) moves under its label instead of being clipped. A filter field takes its own row. A labelled pill in a full row becomes a round icon button. Optional parts that do not fit hide.
- **The main content keeps its room.** Secondary groups are capped (3 accounts and 3 albums above the songs in a search), and capped lower on a short window, so the main rows always show.
- **Content grows with the window, chrome does not.** The main stage may scale with the window (clamped, for example 0.75 to 1.6 times the display scale). Bars, menus and overlays stay at the display scale. A big window shows more rows or columns of a list (two to six columns of 160 px), not bigger ones.
- **Long titles scroll instead of being cut.** A title too long for its space scrolls as a marquee (hold, glide to the end, hold, glide back) with soft faded edges, not an ellipsis. It wakes frames only while it moves.
- **Control bars are balanced.** The main button sits in the middle with the same number of buttons on each side. Related functions sit opposite each other with icons that mirror (Shuffle and Repeat, Back 15 s and Forward 15 s).
- **Settings are a window with a section sidebar.** Each row is a title, an optional value line, and its control on the right. Groups inside a section have uppercase labels (ACCOUNT, QUEUE). Do not repeat the selected sidebar item as a giant title directly above the first group label; the highlighted sidebar item already names the section, so start the right pane directly with its groups or rows.
- **Cap reading and form measure (Gestalt proximity).** Constrain key-value rows, settings panes, and inboxes to a sensible maximum width (about 720 to 920 px) so a value or action button never drifts 1,400 px away from its label on a wide display.
- **Ambient floating chrome recedes when idle.** A persistent floating input (such as a bottom chat bar) dims to about 30% opacity and compacts slightly when not hovered, focused, or holding text, then eases back to full opacity on interaction so the page stays calm.
- **Chrome is never accidentally text-selectable.** Navigation items, tabs, headers, icons, and buttons set `user-select: none` (or do not handle text selection) so clicking or dragging near a control never highlights UI glyphs.
- **Centre icon geometry mathematically.** Place close crosses (`×`), chevrons, and glyphs via centre transforms (`50%` + `translate(-50%, -50%)`) or symmetric SVG `viewBox` coordinates, never hardcoded pixel offsets (`left: 10px; top: 16px`) that drift off-centre when a 1 px border or button size changes.
- **Input text sits flush and vertically centred.** Watch CSS specificity on shared textarea/input rules (e.g., an auto-growing textarea class adding horizontal padding) so input text never gets double-padded on the left or pushed off the vertical centre line of its action button.
- **A new setting defaults to the cheap, quiet choice**, and older settings files keep loading: a missing field takes its default.
- **Custom window chrome.** An app that draws its own title bar keeps the system's window buttons as the system draws them (46x32, flush in the corner, close red under the mouse). The bare top band drags the window and a double-click there maximizes. A 6 px band on each edge resizes. F11 toggles fullscreen.
- **Follow one visual reference per page** and match the existing widgets: their sizes, colours and fonts. (FL Bridge: the Epic Games launcher. Better SoundCloud: Spotify for the artist page and equalizer, YouTube Music for Home and filter chips, FL Studio for the settings window, soundcloud.com for the feed and comments.) Do not invent a new style.

### Views: pages, windows and panels

Three kinds of view. Pick the lightest one that fits.

- **A page** is a main place (Home, Likes, Feed). It fills the area under the bar on the app's own background. The bar keeps working. Pages give way to one another. A page has no close button and no dimming.
- **A window** is a task that takes over (Settings, Equalizer). It is a centred card over a dimmed backdrop. A click outside it or Escape closes it.
- **A panel** is used beside the content (comments, friends, a chat). It runs down one side with no dimming. The content moves over to make room and keeps working. On a window too narrow for both, the panel covers the content edge to edge.

Rules for all three:

- **Do not use a window for what a panel does.** Something read while the content plays (comments) is a panel, not a pop-up.
- **The bar button is a toggle.** The button that opens a view closes it too. While its view is open, its icon is filled or lit.
- **Switch, do not only close.** With one view open, a click on another view's bar button goes straight to that view.
- **Every view has a plain way back**: a visible button (a Home button in the bar, a back pill that names the place) and Escape.
- **A view keeps its place.** Back returns to the list at the scroll offset it had. A panel opened over a page leaves the page under it, with its scroll, and closing the panel returns to it.
- **A page header is the title and a count**, then the page's filter field and its main button on the right. No subtitle.
- **One main button per view.** The main action is a filled pill (ink fill, paper label). The actions beside it are outlined pills.
- **Views cross-fade** (about 240 ms). A window fades in and rises slightly; a panel slides in from its side.
- **Edit mode keeps the page's look.** Starting to edit swaps the controls for fields. The header, the banner and the layout stay where they are.
- **Decide what each control remembers, and record it.** Saved between runs: a preference (a sort order, a view switch that reads as a setting, a group's open state). Kept for the session: a size the user dragged. Reset on open: a filter text, a time-range pick, a temporary switch.

### Controls look like what they do

A person must see what is clickable, what is selected and what is disabled without trying it. Plain words in a row ("form · as written · save · put back · show") fail all three: modes, actions and disabled items look the same as labels. FL Studio does this well: every button has a visible shape, and the selected mode is clearly lit.

- **Modes are a segmented control.** Two or three views or choices of the same thing ("Form", "As written"; "Gapless, Crossfade, Blend"; "Dark, Light, Black") sit in one bordered group of equal cells. Not a dropdown, not a row of switches. The selected cell is filled or lit, and the others are plain but still inside the border.
- **A long list of choices is a pill with a menu.** The pill shows the current value ("All time") and is lit when the value is not the default. Each choice in the menu shows how many items it holds. A menu of several on-off choices stays open while they are switched.
- **Actions are buttons.** "Save", "Put back", "Show in Explorer" each get a shape (a pill or circle with a fill and a 1 px border, or an outline), never bare text, and sit apart from the mode switch, usually on the right. A disabled button keeps its shape and dims its text. It does not turn into faint loose text.
- **A toggle in a bar is lit while it is on** (Repeat, Lyrics), and lit while its work runs (a station being fetched).
- **State shows through the control, not through a badge.** The playing item keeps its pause circle without hover. It gets no extra mark in its corner.
- **The same control behaves the same everywhere.** A Repeat button in the main bar, the mini player, the floating strip and the phone page is one setting with one look.
- **Every clickable thing reacts to hover.** The background lightens, or the outline or text brightens, and the cursor becomes a hand. Text that does nothing does not react. A link inside a detail panel ("Show in Explorer") must look like a button or a link before the hover too, not like the path above it. A name that links to a profile gets an underline on hover; a picture that links gets a ring.
- **Hover fades.** A hover state eases in over about 120 ms and out over about 200 ms; the background and the icon colour fade together. Store a 0..1 amount per item and mix colours with it (`mix(off, on, amount)`), instead of switching on a bool (ImGui: `GetStateStorage()` keyed on the item id). Each item keeps its own amount, so moving from one item to the next cross-fades the two. When the app has an animations setting and it is off, hover switches instantly.
- **Hover shows and warms. It never acts.** Hovering may brighten an item, fade in its caption, open a pop-up or start a fetch. It never plays, selects or moves anything, and it never shifts the layout.
- **The hover band hugs its row.** Make the band only as tall as the clickable line, about 1.5 to 2 times the text height (here 30 px for a 16 px title). Never make it a tall block. Keep a few pixels between the band and the heading or row above it, so the band never touches other text.
- **Tabs have visible boundaries.** Tabs in a strip or a sidebar get a separator line between them or their own cell, plus a clear selected state (fill, accent bar or underline). A run of words with even gaps does not read as tabs.
- **Hover pop-ups bridge their gap.** A panel opened by hovering (a search panel, a volume slider) counts the gap between its button and itself as part of it, so the pointer never crosses a gap that closes it. It stays while dragged. With nothing typed it closes when the pointer leaves both; with text typed it stays until Escape or a click outside. Draw it last, so it lies over the page.
- **Menus open at the pointer**, grow from it, and open toward the free side. The header is the item's name in secondary text. A divider separates groups of actions (play actions, then links). Any click closes the menu; only a click on an item acts.
- **A hidden gesture is a shortcut, never the only way.** What a right-click or a double-click does is also in a menu or on a button.
- **Scroll bars** are a thin thumb (here 6 px) that widens (9 px) and brightens on hover or drag. The hit area covers the whole track (20 px): dragging the thumb scrolls, a click on the track jumps there. Every scrolling area uses the same scroll bar. Scrolling eases; nothing jumps or flickers.
- **A long list shows a page at a time.** 50 rows, then a "Show more" pill that adds 50. A new item or a new sort resets it.
- **Icons.** One line width for every icon (here 1.9 units in a 24-unit box). Filled icon shapes get a thin round-joined outline in the same colour, which softens their corners. A play triangle is centred on its centroid, not its bounding box. One icon means one thing everywhere.
- **Button borders.** A flat 1 px border, or one lit gently from above (1.3 times the middle strength along the top, 0.8 at the bottom). A stronger light reads as shiny and was toned down. Panels and cards keep the flat border.
- **Idle chrome dims.** Chrome that is not needed while content plays (top bar buttons) may fade to 20 to 30% after about 8 s without use, over about 900 ms. Any use, a pause, a hover or an open menu brings it back over about 150 ms.
- **Check hover and focus in the harness.** A static shot shows neither. Put the cursor on the control with the harness's cursor variable, or use the `open` mode to hover each new control once.

### Text fields and search

- **Text fields stand out from the backdrop.** On a dark page, a field filled darker than the page with no border looks like a hole. Make the field fill slightly lighter than the surface it sits on, or give it a 1 px border with at least 3:1 contrast against the page (WCAG non-text contrast). Keep one field style for the whole app.
- **A placeholder is one or two words** ("Search"). A longer one must tell something the field cannot ("Comment at 1:38").
- **Placeholders never pop.** A field's grey placeholder stays while the field is empty, focused or not, hovered or not. Opening and closing a panel never makes text appear or vanish.
- **Opening a search view focuses its field.** Ctrl+F focuses the search or filter field of the view that is open.
- **Enter acts on the first result. Escape clears the text, then closes.** Tab moves to the next field, or takes the completion.
- **A filter narrows the list in place**, and the view's main button (Shuffle, Play) then acts on what is shown.
- **Matching is forgiving.** Every typed word must match, in any order. The word still being typed matches the start of a word. Case and spacing are ignored.
- **An empty search field offers recent searches** (the 8 latest, under a small RECENT label). Only a search that led somewhere is remembered.
- **Suggestions while typing**: up to three under the field, with the part past the typed words in bold. The likeliest one that continues the text shows faintly in the field; Tab or the right arrow takes it.
- **Results are grouped by kind in a fixed order** (accounts, albums, songs), each row with the one action it offers as a pill on the right ("Profile", "Open").

### Keys, wheel and drag

- **Escape closes the top layer, one layer per press**: a menu, then a pop-up, then a window, then a page.
- **A focused text field takes the keys first.**
- **Keys work only while the window has the keyboard.** The app reads no key globally unless a feature is exactly that.
- **Use the standard keys, and print no hint for them**: Space for the main action, the arrows, Enter, Tab, Delete, Ctrl+F, F11. Keys the user can rebind are listed in a Keys section in Settings: click a slot, press a key, Escape cancels, Backspace clears, Reset restores.
- **The wheel acts on what is under the pointer.** It scrolls that list. Over a slider or a volume button it moves the value by a fixed step (5). Over a row of tiles it moves one tile per notch.
- **A drag keeps its hold** when the pointer leaves the slider or the scroll bar.
- **Reordering by drag**: the held row follows the pointer and is drawn last; the other rows ease apart.
- **A file dropped anywhere on the window goes to the view that takes it.** Where a drop works, paste works too.
- **A local edit shows at once.** When a server or a host owns the list, its next answer replaces the local guess.

### Colour, themes and schemes

- **The accent has one job.** Give the brand or accent colour one meaning and spend it nowhere else. (Better SoundCloud: orange only on the Sign in button; switches, sliders, selected rows and focus are white or grey.) Amber for warnings and red for danger (the close button under the mouse) are separate from the accent.
- **A colour exception is the user's call, and it has a name.** Each one carries one meaning, is one named function, and is listed in the record (a red heart for a liked song, a gold heart for a favorite, green for a friend's live status). Do not add one on your own.
- **One secondary level.** Secondary text is one constant (here white at 0.62, about 7:1 on the dark panels). Do not add a third grey.
- **Drawing code never names a panel colour.** Use semantic tokens, so a scheme change is one switch:
  - `ink()`: text and icons (near-white in dark mode, near-black in light mode),
  - `surface(level, alpha)`: a panel grey, given by its dark-mode level and mapped for each scheme,
  - `paper()`: text and icons on an ink-filled pill (the dark label of a white pill),
  - `shade()`: the backing of pills that sit over a picture or a moving background,
  - `pure_white()`: text over pictures, which stays white in every scheme.
  - Shadows and the dims over pictures stay black in every scheme.
- **Schemes are a mode and a tint.** Mode is Dark, Light or Black. A tint (Neutral, Blue, Purple, Rose, Green, Amber) leans the greys toward a hue. In light mode, a background made from artwork becomes a pale wash of the same colours, and things that fade with distance fade toward a pale surface, not toward black.
- **A named colour has a deeper version for light mode** (the gold, the green), so it keeps its contrast on a pale surface.
- **Text weight per scheme.** A gamma lift that keeps light text on dark from looking thin makes dark text on light look heavy and blotchy. Apply it only to light text.
- **A scheme change clears drawn-ahead layers.** A kept background, banner or blurred copy is drawn again.
- **Themes are multipliers.** Speed, size, colour strength and brightness each have a range, and 1.0 gives exactly the original look. An animated background runs on its own clock, so a speed change never jumps.
- **Moving colour literals to tokens** is one pass with a small script that asserts each exact old string exists before replacing it. Then shoot every scheme once.

### Pictures

- **Never an empty box.** While a picture loads, or when there is none, a stand-in shows: a smaller copy that is already kept, else a related picture (a playlist with no artwork shows its first song's cover), else the item's icon on a dark square.
- **A picture arriving changes no layout.** It fades in (covers over about 350 ms, a wide banner over about 450 ms) in the box its stand-in had. A small copy and then the full one share one box, and the full one swaps in without a second fade.
- **Pictures on a page stand on the background** with a drop shadow under them (dropped 8 px, 22 px blur), not on a card.
- **A picture that plays or opens something** dims on hover under a round play button, which pops in with a small overshoot.
- **Text over pictures** stays white in every scheme and gets a soft text shadow, or a soft dark haze with no edge behind the whole text block. Never a black box. A pill over a picture gets a dark backing. A picture that is itself the content keeps its own colours (a white banner stays white).
- **Fetch one row past the visible ones**, so scrolling finds pictures ready.
- **Limit the picture cache, and drop the least recently drawn first.** Never drop a picture that is always on screen (the account's own picture).

### Motion

The user's direction: smooth, never choppy. Animations ease and fade; nothing snaps.

- **Everything that changes animates**: hover, menus, overlays, pop-outs, captions, the chrome's idle dim, scrolling, a list's reorder, a panel's height.
- **Tweens are cubic ease-out; fades use smoothstep.**
- **Things that follow input use a critically damped spring** (a row gliding to a new item). It leaves rest gently, never overshoots, and a new target mid-move keeps the current speed.
- **A backdrop dim only fades.** When a window rises or slides in over a dimmed page, only the window moves. The dim stays fixed over the whole page and fades, or a strip without dim slides in at one edge. Draw the dim apart from the moving layer.
- **A small overshoot is only for something popping into place** (a toast, a play button). Content positions never overshoot.
- **Replaced content cross-fades.** The old text fades out (about 160 ms) and the new fades in (about 220 ms, rising 4 px). Each item keeps its own fade, so moving between two items cross-fades their captions instead of swapping them.
- **A removed item fades out (about 200 ms), then the items after it glide into the gap (about 260 ms).**
- **Reference durations** (Better SoundCloud): hover in 120 ms, out 200 ms. Overlays in 180 ms, out 130 ms, rising slightly. Menus in 150 ms, out 110 ms, growing from the pointer. Pop-outs in 180 ms, sliding down 8 px. A panel eases to a new height over 220 ms. A view cross-fades with the next over 240 ms. New list rows arrive over 260 ms, 35 ms apart. Images cross-fade over 350 ms. Items gliding to a new place ease over 480 ms.
- **Redraw at the animation rate only while something moves.** When everything has settled, draw nothing until something changes.
- **On the web, honour reduced motion**: no drifting background and no slides for a visitor who asked for less motion.

### Nothing jumps

A screen that shifts under the pointer feels broken, even when every animation is smooth.

- **Keep room for what arrives later.** When a strip of content may appear (comments under a waveform), its room is there from the start whenever the feature is on, so the layout does not move when the data lands.
- **A refresh only appends.** It never reorders the tiles on screen.
- **Hover never moves the layout.** A hovered item may brighten or lift its own caption; its neighbours stay.
- **A size change eases.** A panel that gains rows grows to its new height; a row is drawn once the panel's edge has passed it.
- **Late answers are dropped.** Every answer from a worker carries a key or a generation, and one for an older request never overwrites newer content.
- **A derived picture comes from the drawn pixels.** A reflection or a glow is made from the frame as drawn, not from a second copy of the source, because a copy drifts from the original while both move.

### Instant clicks

A click acts at once, never "loading, then the click". Do the work a click would wait on ahead of time, or keep its result.

- **Fetch ahead** what the next click likely needs (the next and previous item's image).
- **Keep recent results** (the last 5 covers, the last 12 pages). Show kept data at once. If it is older than a few minutes, show it and fetch it again behind it.
- **Warm on hover.** Resting on an item starts its fetch, so the click finds it ready.
- **Typing searches after a short pause** (about 300 ms) on a thread. An answer for older text is dropped. A phrase searched before shows its kept results at once.
- **Local choices never wait.** A mode, a filter chip or a sort acts on data already held; the fetch behind it only adds to it.
- **Mind what a fetch spends.** When the service limits requests, fetch ahead only what is likely to be used (the next 2 items, not 4).
- **No disk writes on the UI thread.** A writer thread keeps the newest content for each file. Flush it before exit.

### Long lists

- **Collapse only to save real space.** When each item is a few lines, as in release notes, show every item open by default. A click can still close one. "Latest three open" hides content and looks tidy only in the first shot. Collapse by default only when the items are long or the list has many groups, as below.
- **Space, not lines, between items.** Separate the items of a list with a gap that is larger than the gap inside an item. Divider lines belong to settings rows, where each line pairs a label with its control. In a feed or a list of groups they only add noise.
- **Format data you did not write.** Text that comes from data, such as commit subjects as release notes or file names, gets a display pass: a capital first letter, trimmed bullets and dashes, no trailing spaces. Do not change the words themselves.
- **Show what matters first.** When a list holds many items and only a few are edited often, put the important group first and open, and put the rest in collapsed groups. Example: the game folder's config files open by default, a second install's files ("sp23") collapsed.
- **Groups are collapsible and remember their state.** A group header shows a chevron and a count when collapsed ("sp23 (5)"). The open or closed state persists between runs.
- **Hide what nobody edits.** Generated, cache or internal files do not need a row. If someone needs one, a "Show all files" toggle at the end of the list is enough.
- **A list ends in a soft fade** where it runs under a floating bar, and scrolls far enough for its last row to clear the bar.

### Dates, times, sizes and counts

Raw machine values ("2026-09-26 17:20 utc", "176 mb") are for logs. In the UI, format them for a person.

- **Times are local, not UTC.** Show the user's local time and drop the zone name. Show UTC only where people in different zones must agree on one time, and then write "UTC" in capitals.
- **Recent times are relative.** Where a line has room, use words: "Just now", "3 hours ago", "Yesterday 17:20", "3 months ago", "8 years ago". In a tight row, use the short form: "12m ago", "3h ago", "2d ago". Older ones use a short date: "26 Sep 17:20", and add the year only when it is not the current year ("26 Sep 2025"). No seconds unless they matter. Follow the system locale for 12 h or 24 h clocks when the stack makes it easy.
- **Hover shows the exact value.** A relative time ("8 years ago") fades to the exact date ("May 1, 2018") while hovered.
- **Sizes use correct units and sensible precision.** "176 MB", "4.2 GB", "820 KB": a space before the unit, units in capitals (lowercase "mb" means millibits), three significant digits at most, the unit picked by size. Never "180355072 bytes". Durations are "4:19".
- **Counts are words with the right number.** "24 songs", "1 play", "1 day ago", never "1 plays" or "song(s)". Large counts are short ("48M plays"); exact ones get a thousands separator ("5,154"). A count of zero shows nothing, not "(0 plays)".
- **Numbers in a list line up.** Right-align sizes, counts and durations in their column, and use tabular (fixed-width) digits so the columns do not jitter. Keep them one secondary colour that still passes the contrast check.
- **One format per app.** Every list, toast and dialog uses the same date and size formatter. Write the helper once and call it everywhere.

### Readability: font and colour

A UI can follow every rule above and still be hard to read. Check every shot for this, not only the part you changed.

- **Contrast first.** Body text needs at least 4.5:1 contrast with its background (WCAG AA), and large or bold text at least 3:1, in every scheme. Dim grey on near-black, grey on dark purple, or light grey on white usually fails. Check the actual colour values. Do not trust your eyes on a screenshot.
- **Dim is for one secondary level, not for half the screen.** If timestamps, sizes, links and labels are all dim, nothing stands out and everything is hard to read. Keep the main text bright, and make secondary text dimmer but still readable. Interactive text (links, "show in explorer") must look interactive: brighter, or underlined on hover, not the same grey as the labels.
- **A busy image behind a list** lowers contrast unevenly: darken it heavily, move it out of the text area, or drop it.
- **A small type scale.** Three or four sizes carry the whole app (Better SoundCloud: page title 30 px bold, row and tile title 16 px bold, toast text 14 px bold, secondary lines 13 px). A new size needs a reason.
- **Font size and weight.** Small thin fonts, especially small monospace text in all lowercase, tire the eyes. When the project's font is hard to read, propose a fix and ask the user before you apply it. A size or font change touches every screen. Options to offer:
  - one size step up for body text (for example 13 to 14 or 15 px at 100% scale),
  - a medium or semibold weight for titles and the main text of each row,
  - a clearer face for prose (a sans-serif such as Inter or Segoe UI), keeping monospace only for paths, ids and code.
- **If you draw text yourself**, use the font's kerning, put glyphs at quarter-pixel positions, snap the baseline and each size's x-height to whole pixels, and blend light text on dark in a gamma space (about 1.8) so it keeps its weight. Text that people type (names, chats, comments) needs emoji: a colour emoji font, joined sequences, and no box for an invisible joiner.
- **Show before and after.** For any font or colour change, take one shot of the same page before and after, at the same size, and show both to the user.
- **Case and wording.** Sentence case reads faster than all lowercase for labels and messages. Row text should be short. "Access violation in cod23-cod.exe" says the same as "an access violation in cod23-cod.exe". "Error raised in KERNELBASE.dll" says the same as "an error the game raised itself in KERNELBASE.dll".

## Part 3: smooth, reliable and cheap to draw

The user's direction: smooth on weak PCs, with low CPU and RAM, and rock-solid under real-world failure modes (Google SRE discipline), never by cutting features. Find shortcuts instead (caches, cheaper drawing while moving, adaptive frame rates) and engineer away toil and silent failure.

### Reliability & SRE standards (any stack)

- **SLOs over vibes.** Track explicit targets: cold start under 1 s once built, click-to-paint under 100 ms, still frame redraw under 8 ms, idle CPU near 0%, and zero visual/theme/layout gate regressions.
- **Fail fast and bound every scan.** Never block a dev server, launcher, or settings view on unbounded directory walks (for example, a bundler scanning leftover data folders or a migration screen walking hundreds of unrelated projects). Scope entrypoints explicitly (`optimizeDeps.entries`), ignore data directories, and bound/cache slow disk inspections.
- **Idempotent, read-only, atomic state transitions.** Imports and migrations read source data without modifying it, record what was imported so re-running never duplicates items, and write app state atomically (`.part` file then rename).
- **Observability before guessing.** Every launcher or background helper creates its log directory before redirecting stdout/stderr, logs real errors (never silent failure), and exposes deterministic CLI/test entrypoints to verify backend state independently of the UI.
- **Automate regressions into gates (eliminate toil).** When a class of bug happens twice (off-theme colours, nested boxes, overlapping controls, stray text styles), codify it in a fast check script rather than relying on prompt memory alone.
- **Respect process and desktop boundaries.** Agent shells on Windows often run in isolated window stations or job objects that hide GUI windows and terminate child processes on exit. Keep desktop launchers independent of agent sessions, and tell the user on the first line whenever a binary restart or reinstall is required for a change to appear.

### Drawing and frame budgets

- **Write the budget down.** The project's record states a target (Better SoundCloud: under 50 MB of RAM and a few percent of one core while playing). A change that adds a per-frame cost, a thread or a large allocation is measured against it.
- **Measure first.** A bench mode in the harness times each state: the full redraw and the present while the state's opening animations run ("moving") and after they settle ("still"), plus each part drawn alone (list, stage, bar, overlay, menu). Find the costly part before you change anything. For CPU and RAM, open a state, wait 3 s, and read the process's processor time and working set over 10 s.
- **A still redraw must stay cheap.** Mouse movement over a control redraws the interface, so a still frame matters as much as an animation frame. (Better SoundCloud brought a still redraw from 17 to 54 ms down to 3 to 10 ms.)
- **Cache what does not change**, keyed by whole-pixel size: shadows, blurred copies, list tiles, banners. Something that changes size every frame (a gliding tile) skips the cache instead of filling it with one-frame entries. Give every cache a limit (for example 48 entries or 16 MB).
- **Use the cheap path for big areas.** A generic path or image fill can cost ten times a plain integer loop. Anything drawn every frame over more than a few thousand pixels goes through a cache and an integer blend that skips transparent pixels. Draw many small shapes of one colour as one path.
- **Cheaper while moving.** A moving element draws a kept copy with a fast scaler, uses blurred copies at a small size, and draws only the part not hidden by nearer elements.
- **Patch what changes.** When only one element changes (a progress bar), put back the pixels saved under it and draw it again. Skip the patch when something may lie over it (a window, a menu, a toast).
- **A settled overlay draws straight onto the frame.** Use a separate layer only while it fades.
- **Fewer presents.** Each present has a fixed cost, so presenting less saves more than drawing faster. Redraw only when something changed. Run an animated background at 30 fps unless it needs more. The frame rate is the main CPU knob.
- **Drop the rate, not frames.** When a frame runs slow (past 8 to 10 ms), halve the background's rate, so a weak PC gets an even, slower rate instead of stutter. Pace animation frames to whole refresh periods of the monitor (60 a second on 60 Hz, 72 on 144 Hz).
- **Less when nobody looks.** An unfocused window runs its background at a few frames a second (here 8). A hidden or minimized one draws nothing. A small mode (a mini player) draws only its own parts and stops reading data it does not show.
- **High-rate paths allocate nothing and log nothing** (the audio callback, per-frame drawing).
- **A costly option says so** in its value line, and the cheap choice is the default.

### Harness gaps worth closing

A harness shows still frames, so smoothness is judged by numbers, not by eye. When a project needs it, add:

- a frame-time readout in `open` mode (the last and worst redraw, presents per second),
- captures of a transition at set times (for example 0, 60, 120 and 240 ms into a hover or a glide), so a fade or a snap shows in shots,
- a CPU and RAM sample script next to the screenshot script,
- a live state (music "playing", a session running), so timed UI such as an idle dim or a progress fill runs unattended.

## Part 4: traps in a hand-drawn UI

An immediate-mode UI, or any UI that keeps its own hit areas and redraw flags, invites the same mistakes in every project. Check a new control against each one.

1. **A new control inside a window does nothing and closes the window.** The "click outside closes it" check must know every control that lives inside. Find that list and add the control.
2. **A new animation never moves.** The check that asks "is anything moving" must include the new tween, or no frames are drawn for it.
3. **Hit areas follow drawing order.** The last area pushed wins, so draw a pop-up last. Inside a scrolled or clipped layer, clip each hit area to the visible part, or a row scrolled out of view still takes clicks.
4. **A patch region smaller than what is drawn leaves marks.** The region holds everything the element draws, its shadow included. A shadow outside it is drawn again each frame and builds up into a dark band.
5. **See-through shapes that overlap stack darker.** An icon made of a fill and an outline is drawn opaque on a scratch square and blended once, so the overlap does not show as a darker rim.
6. **Harness code that touches the world.** With the harness flag set the program does no network and reads and writes no saved files. A new save, thread or start-up step needs the check.
7. **Work on the UI thread.** No HTTP, no file read of unknown size and no sleep in a click handler, a tick or drawing. The work goes to a thread that answers with an event.
8. **A strict parser fails the whole list.** Parse data from a service leniently (a number that arrives as a string), so one odd item does not empty the view.

## Before you reply

1. The real build succeeded, not just the harness build.
2. You looked at the PNGs this run printed, at the narrow size and the default size, and in light mode for new UI in an app with schemes.
3. You named three faults in each new shot and fixed or explained each one. No line of "Defaults to refuse" is in a shot.
4. All new text passes Part 2. Read it once as a user who has never seen the app.
5. Every text colour on the pages you shot passes the contrast check in every scheme you shot. New drawing code uses colour tokens, not literals. Any font change you want to make was proposed to the user first.
6. Every new clickable control has a visible shape, a selected or disabled state where it applies, and a hover state you checked. Its hover and its appearance fade.
7. A new list or view has its empty line and its loading rows, a way back, and Escape. A new field has its placeholder, Enter and Escape.
8. Nothing on the changed screen shifts when data arrives, on hover, or on a refresh.
9. If the change touches per-frame drawing, you measured it with the bench mode.
10. Before you commit, `git status` and `git log` show what is yours. Another session may work in the same repository and may already have committed some of your files. Stage only your own files.
11. New standards and user directions are in the project's record, each with who decided it and when. Rules that hold for any app are in this skill.
12. The reply maps each request bullet to "done" or "not verified (why)". If the change still needs an install step to show up in the real app, say so on the first line.
