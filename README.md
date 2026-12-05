# tinyBird

A programmable Game Boy Advance runtime written in Rust, with desktop and browser play, a plugin workshop, memory research tools, link-cable emulation, and headless automation.

For Python control, repeatable frame actions, and named memory observations, see
[Headless automation](docs/automation.md). The runtime is a separate layer above
`tinybird-core` and can also be embedded directly in Rust.

For local reinforcement learning, Gymnasium tasks, PPO/DQN training, and Mario
experiments with a hybrid visual/RAM network, see [Local AI training](docs/local-training.md).

## Features

- ARM7TDMI CPU core (ARM + Thumb instruction sets)
- BIOS HLE, DMA, timers, and savestate support
- Full GBA memory map with mirroring and open bus behavior
- PPU rendering with backgrounds, sprites, affine transforms, windows, and effects
- Audio output via CPAL
- Controller support via gilrs
- Battery saves plus multiple save-state slots with overwrite confirmation
- Classic menu bar and status bar, driven by mouse or keyboard, with the stream dashboard as an optional view inside it
- Settings that persist between sessions, including a recent-ROM list
- Pluggable game addons: Pokemon FireRed/LeafGreen, Final Fantasy Tactics Advance, and a cartridge fallback that works for any ROM
- `tinybird-probe`, a memory research CLI for writing addons for new games
- Runs in a browser via WebAssembly, with no `wasm-bindgen` and no npm
- A local browser player with automatic recovery, and an add-on Workshop for building readers beside a running game
- Desktop frontend with home screen, pause menu, speed controls, color-correction toggle, and game-specific addon exports

## Requirements

- Rust (stable)
- A GBA ROM (`.gba` or `.bin`)
- **The original GBA BIOS**, dumped from your own console: at `./gba_bios.bin`,
  or anywhere you choose in the desktop app's **Settings → Paths**

As with most GBA emulators, the real BIOS is needed for games to run as they
do on hardware. It cannot be distributed, so this repository does not include
one; `.gitignore` keeps a local copy out of commits.

Without it, tinyBird falls back to built-in stand-ins for the BIOS calls games
make most (memory copies, decompression, division and the like). Many games
boot and play that way, but the stand-ins do not cover every call or how long
each takes, so expect graphical glitches and the occasional game that does not
work. Report a problem only once you have reproduced it with a real BIOS.

## Build & Run

```bash
cargo run --release --
```

You can also pass paths explicitly:

```bash
cargo run --release -- --bios gba_bios.bin roms/game.gba
```

To boot straight into a savestate — useful for reproducing a bug or testing an
addon without replaying to the same screen:

```bash
cargo run --release -- roms/game.gba --state roms/game.state
```

The browser player and add-on tools run from a local server; see [Web](#web).

Startup behavior:

- The BIOS comes from `--bios`, else the file chosen in Settings → Paths, else
  `./gba_bios.bin`. If none is found, the console, the home screen and the
  browser player all say so. A BIOS chosen while a game runs is used from the
  game's next reset.
- If exactly one ROM exists in the ROM folder (`./roms/` unless one is chosen
  in Settings → Paths), it is loaded automatically. `O` opens the picker there.
- Game saves and save states sit beside each ROM unless a folder is chosen for
  them. After you choose one, a game whose save is still beside the ROM loads
  that save, and its next save goes to the new folder.

The browser player keeps its own paths: the server's `--roms` and `--bios`
flags (see [docs/WEB.md](docs/WEB.md)), with saves in the browser.

## Interface

tinyBird has two layers, and they are independent:

- **Classic shell** — the menu bar (`File  Emulation  Video  Audio  Addons  Tools  Help`)
  and the status bar. Everything the emulator can do is reachable here with the
  mouse; the keyboard shortcuts below are all still shortcuts *to* these menus.
- **Stream dashboard** — the pixel-art addon panels (`F6`), unchanged.

Open a menu by clicking its title, or with `Alt` / `F10`. Once one is open,
moving across the bar switches between them without another click, and hovering
a `>` entry opens its submenu. Arrow keys navigate, `Enter` activates, `Esc`
backs out one level.

Hide the shell with `Tools > Menu Bar`:

| Mode | Behaviour |
|---|---|
| `Always` | Menu bar and status bar always visible (default) |
| `Auto-hide` | Appears when the pointer reaches the top edge, or on `Alt` / `F10` |
| `Off` | Never drawn — full-screen and streaming mode |

### Settings

`Ctrl+,`, `Tools > Settings...`, or `Settings...` in the pause menu opens the
Settings screen: General, Video, Audio, Dashboard, and a Controls tab listing
the keyboard layout. Changes apply as you make them. It is keyboard-driven
too: `Tab` changes tab, the arrows move and change values, `Space` toggles,
`Esc` closes.

Preferences are stored as JSON and reloaded at startup:

- Windows: `%APPDATA%\tinyBird\settings.json`
- Linux/macOS: `$XDG_CONFIG_HOME/tinybird/settings.json`, else `~/.config/tinybird/settings.json`

Theme, dashboard layout, panel sizes, window scale, volume, mute, color
correction, fullscreen, wallpaper, and the recent-ROM list all persist. A
missing or damaged file falls back to defaults rather than failing to launch.

## Link cable

The core emulates the GBA link cable, and two consoles can be cabled together in
one process. The trade regression tests do exactly that with FireRed: they
select and exchange the first Pokemon, check both parties and their checksums,
and reboot from the resulting battery saves. They fail if no exchange completes.

They use `roms/pokemon_fire_red.gba`, `TradeTest1.state` and `TradeTest2.state`,
which are only read; outputs go under `target/`.

```sh
cargo test --release -p tinybird-core --test link_trade -- --ignored --nocapture
cargo build -p tinybird-wasm --target wasm32-unknown-unknown --release
node tests/wasm_link_trade.mjs
```

Set `TINYBIRD_TEST_SCENARIO=summary` for the regression that opens Summary on
both consoles, browses pages, returns, and selects Trade with Player 2 acting
137 frames later. This catches a core bug where a bulk BIOS graphics operation
advanced roughly 60,000 cycles in one step, dropping a serial interrupt on the
child console. Bulk BIOS copies and decompression now yield between small pieces
of work. Save-state version 5 preserves unfinished BIOS work; versions 2-4 remain
readable.

The browser player has no two-player mode. The lockstep engine for one,
`assets/link.js`, is tested against two real wasm instances (`node --test
crates/tinybird-web/src/assets/link.test.mjs`).

## Browser play views

Browser fast-forward retains audio and plays it at the accelerated rate, including
the corresponding pitch increase. Unlimited mode estimates its audio rate from
achieved emulation speed.

Under Sound and picture, Fast forward priority selects Smooth display (shorter
work slices, no frame batching) or Faster (frame batching). Smooth display may
achieve a lower speed on busy machines; a single emulated frame cannot be
interrupted by its display budget. Batching skips intermediate image conversion,
not GBA hardware timing or internal PPU rendering. Sound during fast forward can
be switched off independently of normal game sound. Both preferences persist.

Run `node tests/benchmark_fast_forward.mjs` after rebuilding release WASM to
compare individual frames with audio-preserving batches. It also verifies that
batching produces identical audio samples, framebuffer, and save state using the
local FireRed trade-counter fixture.

The `/play` Playroom puts playback controls under the game, with live add-on
details in balanced side rails on desktop. Save & load,
Audio & video, and Cartridge tools expand on demand. The view picker offers
Desk (the complete workspace), Focus (game and live details), and Cinema
(game screens and essential controls). With the game focused, `Tab`
cycles views and `Shift+Tab` cycles backward; `Esc` returns to Desk. The chosen
view is remembered. Tab still navigates buttons, fields, links and dialogs,
and a custom game binding for Tab takes priority.

With a local web server on port 8878 and Chromium remote debugging on 9223,
run `node tests/browser_play_ui.mjs` to check file loading and save downloads,
keyboard playback, tool panels, dialogs, view persistence, and responsive
layouts. This uses the same local ROM/state fixtures as the link-cable tests;
screenshots and downloaded files go to `target/browser-play-ui/`.

### Website styling

The `/console.css` response bundles three source files in order: `console.css`
holds the existing console component primitives, `site.css` owns shared design
tokens, navigation, forms and page layouts, and `playroom.css` owns the
emulator workspace. Scope public content layouts to `.site-page` and play
overrides to `[data-play-view]` so one route cannot change another's navigation.
The OBS overlay keeps its independent `styles.css` for its transparent stream
surface. CSS is embedded in the server binary; rebuild after editing it.

The browser check above also visits the start and add-on pages at widths from
320 to 1440 pixels, checking navigation visibility and horizontal overflow.

## Controls

The desktop app and the browser player start with the same bindings, and both
can be changed: in **Settings → Controls** on the desktop (`Ctrl+,`), and in the
controls panel on `/play`.

| GBA | Keys | Gamepad |
| --- | --- | --- |
| D-pad | Arrow keys | D-pad or left stick |
| A | `Z`, `J` | right face button |
| B | `X`, `K` | bottom face button |
| L / R | `A`, `Q` / `S`, `W` | left / right bumper |
| Start | `Enter` | Start |
| Select | `Right Shift`, `Left Shift`, `Backspace` | Select |
| Fast forward (hold) | `Space` | right trigger |

Face buttons go by position, as on a GBA: A sits to the right of B. A key bound
to the game only reaches the game, so the single-key shortcuts below work only
on keys the game does not use (with the defaults, `W` presses R and does not
open the wallpaper picker; use the Dashboard menu). `Esc`, the F-keys, `Ctrl`
and `Alt` can't be bound.

- `Esc`: open the pause menu / resume gameplay
  The pause menu (Resume, Save state, Load state, Open ROM, Reset, Settings, Quit) takes the arrow keys and `Enter`, or the mouse. `Esc` pauses from any view; the dashboard docks and hides with `F6` and `F3`.
- `Tab`: also holds 4x fast-forward, unless it is bound to the game
- `1` / `2` / `4`: 1x / 2x / 4x speed (`3` still works as a legacy alias for 4x)
  Fast-forward keeps frame pacing stable and mutes output audio intentionally.
- `M`: mute
- `[` or `-`: volume down
- `]` or `=`: volume up
- `C`: toggle color correction
- `R`: reset
- `O`: open ROM picker

### Shortcuts

- `Ctrl+O`: open a ROM
- `Ctrl+R`: reset
- `Ctrl+S`: screenshot (written to `stream-data/screenshots/`)
- `Ctrl+,`: settings

### Function Keys

- `F1`: toggle the emulator HUD, and the developer readouts in addon panels (memory addresses, map ids). Off by default.
- `F2`: show the team panel
- `F3`: hide addon UI
- `F4`: show the encounters panel
- `F5`: open the save-state slot menu
- `F6`: expand or dock the addon dashboard
- `F7`: cycle game/dashboard space: Compact, Balanced, Game Focus
- `F8`: open the load-state slot menu
- `F9`: toggle borderless fullscreen
- `F10`: open the menu bar (same as `Alt`)
- `F11`: cycle dashboard placement: Classic, Left Info, Split Sidebars, Cozy Game
- `F12`: open the dashboard theme menu

Side panel width moved to `Addons > Side Panel Width` when `F10` was reassigned to the menu bar.

Save/load menus use arrow keys or `1`-`5` to choose a slot, `Enter` to confirm, and `Esc` to cancel. Saving over an existing slot asks for confirmation in the menu before overwriting.
The theme menu uses arrow keys or `1`-`4` to choose a theme, `Enter` to apply, `W` to pick a wallpaper, and `Esc` to cancel.

### Dashboard

- `W`: choose a dashboard wallpaper image (`.png`, `.jpg`, `.jpeg`)

## Examples

```bash
cargo run --example headless -- roms/game.gba
cargo run --example late_trace -- --bios gba_bios.bin roms/game.gba
```

Both examples now auto-use `./gba_bios.bin` when present and the only ROM in `./roms/` when there is exactly one.

## Game Addons

The browser add-on manager at `/addons` supports creating and previewing
readers beside a test game, JSON import/export, and enabling or disabling the
built-in ones. See [Web add-ons](docs/WEB_ADDONS.md) for limits and the format.

Addons read live state out of the running game and publish it through one shared
schema, so the dashboard, the web overlay, and any external tool all see the same
data.

| Addon | Game | Reports |
|---|---|---|
| `pokemon_frlg_party` | Pokemon FireRed / LeafGreen | party, area encounters, active battle |
| `ffta_clan` | Final Fantasy Tactics Advance (USA) | full clan with race/job portraits out of battle; deployed party with live fight HP/MP in battle |
| `cartridge` | any ROM | header, region, maker, checksum, boot logo |

The `cartridge` addon claims every ROM and runs last, so an unrecognised game
shows its cartridge details instead of an empty panel. Games without a
hand-written renderer are drawn from the schema's generic table / list /
key-value sections.

`Tools > Addon Status` reports which addons are registered, which claim the
current ROM, and whether the active one has data or is merely idle — which is
the question you actually have when a new game shows nothing.

### Writing an addon

See [`docs/ADDON_DEVELOPMENT.md`](docs/ADDON_DEVELOPMENT.md) and
[`ADDONS.md`](ADDONS.md). The workflow uses `tinybird-probe`:

```bash
cargo build -p tinybird-probe --release

# Advance past an intro and capture where you got to.
./target/release/tinybird-probe game.gba --frames 20000 --mash a,start     --save-state /tmp/s.state --screenshot /tmp/s.png

# Find a value you can see on screen.
./target/release/tinybird-probe game.gba --state /tmp/s.state --find-u16 16

# Find text under an unknown encoding (most GBA games do not store ASCII).
./target/release/tinybird-probe game.gba --state /tmp/s.state --find-relative arche

# Confirm the record size, then read the struct.
./target/release/tinybird-probe game.gba --state /tmp/s.state     --find-bytes 100010000a000a00 --stride 264
./target/release/tinybird-probe game.gba --state /tmp/s.state --dump 0x0200360C:64

# Find what one in-game action changed.
./target/release/tinybird-probe game.gba --state before.state --diff after.state
```

## Addon Export

The desktop frontend writes a structured snapshot to `stream-data/current-game.json`.

- Every ROM exports at least its cartridge identity.
- Fire Red exports a live party snapshot that can be consumed by overlays, bots, or a future web battle client.
- Fire Red can also export current-area encounter data for early routes/caves, including slot rates and catch rates.
- Supported games can render addon data in dedicated in-game panels with `F2` and `F4`, or in the integrated dashboard with `F6`.
- The first time a species appears, the desktop frontend downloads and caches its PNG artwork in `stream-data/pokemon-sprites/` for later offline reuse.
- The dashboard auto-loads a custom wallpaper from `TINYBIRD_WALLPAPER`, `stream-data/wallpaper.png`, `stream-data/wallpaper.jpg`, `stream-data/background.png`, or `wallpaper.png` when present.

## Web

The same core runs in a browser tab, served by a local server that listens on
this machine only. It is for building and testing from a checkout. See
[`docs/WEB.md`](docs/WEB.md).

```bash
# Build the emulator module (one-time target install)
rustup target add wasm32-unknown-unknown
cargo build -p tinybird-wasm --target wasm32-unknown-unknown --release

# Serve the player
cargo run -p tinybird-web
```

| URL | What |
|---|---|
| `http://127.0.0.1:8877/` | Start: whether this checkout is ready to play |
| `http://127.0.0.1:8877/play` | Play a ROM in the browser |
| `http://127.0.0.1:8877/addons` | Add-ons and the Workshop |
| `http://127.0.0.1:8877/overlay/full` | OBS overlay (with `TINYBIRD_WEB_OVERLAY=1`) |

`/play` lists ROMs from your local `roms/` folder, or opens one from disk.
`/play?rom=<url>&name=<label>` boots straight into one. Save states download as
files; an automatic checkpoint is kept in the browser.

## Web Overlay

Run the desktop app first, then start the server:

```bash
cargo run -p tinybird-web
```

Useful URLs:

- Overlay page: `http://127.0.0.1:8877/overlay`
- OBS browser source: `http://127.0.0.1:8877/overlay?transparent=1&layout=column`

Overlay query params:

- `transparent=1`: transparent page background for OBS scenes
- `layout=column|row|stack`: choose how party cards flow
- `align=left|center|right`: dock the overlay on screen
- `compact=1`: use tighter cards for smaller scenes
- `hideHeader=1`: render only the team cards

## Validation

CI runs on every pull request: the Rust test suite, the GBA accuracy ROMs, the
browser-module tests against a real wasm build, a smoke test of the local
server, `cargo fmt` and `cargo clippy -D warnings`, and `cargo audit`. Tests that
need commercial ROMs are `#[ignore]`d there and run locally. Verified running:
Pokemon FireRed, Emerald, Final Fantasy Tactics Advance, The Minish Cap and
Super Mario Advance 4, on the desktop and in a browser at 60 fps.

## Project Structure

```
crates/
  tinybird-addons/   # Addon extension point: schema, MemoryView, GameAddon registry
  tinybird-core/     # Emulator core (CPU, PPU, memory, scheduler)
  tinybird-games/    # The shipped addons: pokemon_frlg, ffta, cartridge
  tinybird-desktop/  # Desktop frontend (windowing, audio, input)
    src/ui/          # Canvas, font, theme, widgets, menu bar
    src/shell.rs     # Classic shell: menu model, command dispatch, chrome
    src/settings.rs  # Persisted settings
  tinybird-wasm/     # The core as a WebAssembly module with a plain C ABI
  tinybird-probe/    # Memory research CLI for writing addons
  tinybird-runtime/  # Headless JSON-lines runtime for scripts and Python
  tinybird-web/      # Local server: browser player, add-on tools, OBS overlays
```

`tinybird-games` sits below both frontends, which is why the browser reports the
same live game data as the desktop app.

## Development Docs

- `docs/ARCHITECTURE.md` — current state, target module shape, and phase status
- `docs/UI_UX_PLAN.md` — the classic-shell design spec and progress log
- `docs/DESIGN.md` — the colours and type both apps share, from `docs/design-tokens.json`
- `docs/ADDON_DEVELOPMENT.md` — how to find game addresses and write an addon
- `docs/WEB.md` — the WebAssembly build, the browser player and the local server
- `ADDONS.md` — the addon contract and shipped addons

## License

MIT
