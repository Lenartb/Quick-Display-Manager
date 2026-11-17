# Quick Display Manager

A small Rust desktop utility that lives in the system tray and switches external monitors
on and off with global keyboard shortcuts — so you never have to open Display Settings for
the "monitor on / monitor off" dance.

Version 0.1.0 · Windows + Linux · MIT

> **This is the complete project document**: full reference documentation plus a snapshot
> of the source code of every file. For the short overview, see [README.md](README.md).

---

## Contents

1. [Why](#why)
2. [Features](#features)
3. [Requirements and build](#requirements-and-build)
4. [Quick start](#quick-start)
5. [Using the tray](#using-the-tray)
6. [Default hotkeys](#default-hotkeys)
7. [Safety rules](#safety-rules)
8. [Configuration](#configuration)
9. [Command line](#command-line)
10. [Platform support](#platform-support)
11. [How it works](#how-it-works)
12. [Project layout](#project-layout)
13. [File locations](#file-locations)
14. [Development](#development)
15. [Verification](#verification)
16. [Troubleshooting](#troubleshooting)
17. [License](#license)
18. [Appendix: full source code](#appendix-full-source-code)

---

## Why

Switching a monitor off in Windows means opening Settings, finding the display layout,
selecting the monitor, choosing "Extend"/"Disconnect", confirming, and closing the window.
Doing that several times a day is tedious. This utility puts the whole action behind one
global hotkey and a tray menu click, remembers each monitor's exact mode and position, and
refuses to do anything that would leave you with a black screen.

## Features

* **System tray only** — no window, no taskbar button, no console.
* **Global hotkeys** — one per monitor plus "turn off other displays" and "turn on all".
* **Tray menu** with checkmarks for every display, hotkey hints, and start-at-login toggle.
* **Safe by design** — never switches off the primary display or the last display that is on.
* **Monitor list straight from Windows** - enumeration uses the Windows display manager
  (CCD), so switched-off monitors are still listed with their name and hotkey. No
  separate bookkeeping is needed.
* **Exact restore** - resolution, refresh rate, orientation (portrait monitors included) and
  desktop position are saved and replayed when a monitor comes back.
* **Monitor names that make sense** - names come from the monitor EDID (CCD on Windows,
  `/sys/class/drm` on Linux), not "Generic PnP Monitor".
* **Stable rules** - hotkeys match monitors by name or device path, so they survive reboots,
  re-plugging and displays that are currently off.
* **Commented config file**, generated automatically for the hardware that is attached.
* **Scriptable** — a small CLI for listing displays and switching them from scripts.
* **No C dependencies** — Win32 API on Windows; existing desktop tools on Linux.
* **Shared logic behind OS traits**, with unit tests for hotkey parsing, menu layout, config
  handling and the safety rules.

## Requirements and build

Rust **1.85** or newer, edition 2021.

```bash
cargo build --release
```

The binary is `target/release/quick-display-manager` (`quick-display-manager.exe` on Windows).
A release build is roughly 600 KB.

Windows needs nothing else: the Win32 API is used directly. Linux needs one of the display
tools your desktop already ships with (see [Platform support](#platform-support)).

## Quick start

```powershell
cargo build --release
.\target\release\quick-display-manager.exe
```

```bash
cargo build --release
./target/release/quick-display-manager
```

The utility detaches from the console, puts an icon in the notification area and starts
listening for the hotkeys. Double-clicking the `.exe` works too.

On first start it writes a configuration file in which every non-primary monitor gets a
hotkey (`Ctrl+Alt+1`, `Ctrl+Alt+2`, …).

## Using the tray

Left or right click the tray icon to open the menu:

```
✓ Q32G2WG3  2560x1440  (primary)
✓ Philips UHDTV  3840x2160        Ctrl+Alt+2
✓ L27q-4A  1440x2560              Ctrl+Alt+1
─────────────────────────────────
  Turn Off Other Displays         Ctrl+Alt+0
  Turn On All Displays            Ctrl+Alt+Shift+0
─────────────────────────────────
  Start at Login
  Reload Configuration
  Edit Configuration
  Open Configuration Folder
─────────────────────────────────
  Quit
```

* Displays show a checkmark while they are on; the resolution and hotkey are shown inline.
* A checked display is clickable to switch it off; an off display is clickable to bring it
  back. The primary display is shown but not clickable.
* **Edit Configuration** opens `config.toml` in your default editor.
* **Open Configuration Folder** opens the folder in Explorer/Finder/file manager and brings
  it to the foreground.
* **Reload Configuration** re-reads the file without restarting. Invalid files keep the
  previous settings and report the problem.
* The tray icon dims when an external display is off, so you can see the state at a glance.
* Errors (a hotkey already taken, a mode Windows refuses, a monitor unplugged) appear as
  desktop notifications and are written to the log.

## Default hotkeys

| Hotkey             | Action                                        |
|--------------------|-----------------------------------------------|
| `Ctrl+Alt+1` … `8` | Toggle that monitor                           |
| `Ctrl+Alt+0`       | Turn off every display except the primary one |
| `Ctrl+Alt+Shift+0` | Turn every connected display back on          |

All of them can be changed or removed in `config.toml`.

## Safety rules

The utility refuses to:

* switch off the **primary display** (make another display primary first),
* switch off the **last display that is on**,
* turn off every display with "Turn Off Other Displays" if the primary is already off.

These checks live in the shared application logic, so they apply to hotkeys, the tray menu
and the CLI equally.

## Configuration

The configuration is TOML with comments. It is created on first run and can be edited by
hand; use **Reload Configuration** afterwards (or restart).

```toml
[general]
# Show a desktop notification after each switch.
notify = true

[hotkeys]
# Turn off every display except the primary one.
turn_off_others = "Ctrl+Alt+0"
# Turn every connected display back on.
turn_on_all = "Ctrl+Alt+Shift+0"

[[display]]
# Case-insensitive substring of the monitor name, its exact name, or its device id.
match = "U2720Q"
hotkey = "Ctrl+Alt+1"
label = "Desk"          # optional: nicer text in the tray menu

[[display]]
# Device paths are stable and unambiguous; a unique fragment is enough. `--list` shows
# the full path, e.g. \\?\DISPLAY#PHL4184#7&83c2faf&0&UID5892#{...}
match = "DISPLAY#PHL4184"
# No hotkey: the next free Ctrl+Alt+<n> is assigned automatically.
```

### Hotkey syntax

`Modifier+Modifier+Key`, case-insensitive.

* Modifiers: `Ctrl`/`Control`, `Alt`/`Option`, `Shift`, `Super`/`Win`/`Cmd`/`Meta`.
* Keys: `A`–`Z`, `0`–`9`, `F1`–`F24`, `Enter`, `Escape`, `Space`, `Tab`, `Backspace`,
  `Insert`, `Delete`, `Home`, `End`, `PageUp`, `PageDown`, `Left`, `Right`, `Up`, `Down`,
  `PrintScreen`.
* At least one of Ctrl, Alt or Super is required; plain letters would shadow normal typing.
* A combination the OS refuses (already owned by another program) is reported and skipped.
* Duplicate combinations are detected; the first binding wins and a warning is shown.

### Matching monitors

`match` is compared, in order, with:

1. the exact device id,
2. the exact monitor name (case-insensitive),
3. a case-insensitive substring of either.

Use the device path when two monitors share a name - it also keeps the rule stable while a
monitor is switched off. `--list` prints both paths and names. A fragment of the device path
works too (for example `DISPLAY#PHL4184`). A rule whose monitor is not connected stays in the
file but is not bound; it binds again when the monitor appears.

### Notes

* Missing `hotkey` values are filled with the next free `Ctrl+Alt+<n>` at runtime.
* `label` overrides the name shown in the tray menu for that rule.
* Rules for the primary display are never generated and never switch it off.
* `notify = false` silences "switched on/off" messages; errors are always reported.

## Command line

```
quick-display-manager                  run in the system tray (default)
quick-display-manager --list           list displays, ids and hotkeys
quick-display-manager --on <MATCH>     switch a display on
quick-display-manager --off <MATCH>    switch a display off
quick-display-manager --toggle <MATCH> toggle a display
quick-display-manager --off-others     switch off everything but the primary display
quick-display-manager --on-all         switch every display on
quick-display-manager --config-path    print the configuration file path
quick-display-manager --open-config    open the configuration folder
quick-display-manager --quit           stop the running tray instance
quick-display-manager --help
quick-display-manager --version
```

`MATCH` follows the same rules as the configuration file:

```bash
quick-display-manager --off dell
quick-display-manager --on "Philips UHDTV"
quick-display-manager --list
```

`--list` prints the backend in use, the config path, every monitor with its id, state,
position and hotkey, plus any configuration warnings.

## Platform support

| Session                   | Switching displays     | Global hotkeys            |
|---------------------------|------------------------|---------------------------|
| Windows                   | yes (Win32 GDI + CCD)  | yes (`RegisterHotKey`)    |
| Linux, X11                | yes (`xrandr`)         | yes (X11 key grabs)       |
| Linux, wlroots Wayland    | yes (`wlr-randr`)      | no                        |
| Linux, KDE Plasma Wayland | yes (`kscreen-doctor`) | no                        |
| Linux, GNOME Wayland      | no                     | no                        |

Wayland deliberately does not let applications grab global keys or switch outputs behind
the compositor's back. On Wayland the tray menu still works, and a notification at startup
says so. Bind keys in the compositor to `quick-display-manager --toggle <display>` if you
want shortcuts there.

Linux tools (install whichever matches your session):

| Distro family        | X11                       | wlroots                     | KDE Plasma             |
|----------------------|---------------------------|-----------------------------|------------------------|
| Debian/Ubuntu        | `x11-xserver-utils`       | `wlr-randr`                 | `kscreen`              |
| Fedora               | `xrandr`                  | `wlr-randr`                 | `kscreen`              |
| Arch                 | `xorg-xrandr`             | `wlr-randr`                 | `kscreen`              |

Notifications use `notify-send` when available; without it they are only logged.

## How it works

### Architecture

```
                 ┌────────────────────────────────────────────┐
                 │ App (src/app.rs)                           │
                 │  menu model · hotkey resolution · guards   │
                 └───────────────┬────────────────────────────┘
                                 │  Command / Notice / UiModel
        ┌────────────────────────┴─────────────────────────┐
        │                                                  │
┌───────▼──────────────┐                       ┌───────────▼────────────┐
│ DisplayControl       │                       │ Shell                  │
│  windows.rs / linux  │                       │  Tray + Hotkeys + Loop │
└──────────────────────┘                       │  windows.rs / linux.rs │
┌──────────────────────┐                       └────────────────────────┘
│ Autostart            │
│  registry / .desktop │
└──────────────────────┘
```

Three traits isolate the OS:

* `display::DisplayControl` — list monitors and switch one on or off.
* `autostart::Autostart` — add/remove the login entry.
* `shell::{Tray, Hotkeys, EventLoop}` (combined as `shell::Shell`) — draw the tray, register
  hotkeys and run the platform event loop.

`app::App` has no OS calls at all, which is why the interesting behaviour can be unit tested
with a fake backend.

### Threads

```
main thread          shell event loop (Win32 message pump / ksni + condvar)
worker thread        App: executes commands, polls displays every 5 s
update pump thread   forwards UiModel/Notify/Bindings/Quit to the shell
```

* Tray and hotkey events become `Command` values on an mpsc channel.
* The worker executes them, refreshes the display list and pushes `UiModel` updates back.
* On Windows, updates are queued in a mutex and the UI thread is woken with a private
  `WM_APP` message, so all Win32 calls that touch windows stay on the UI thread.
* A 5-second poll catches monitors plugged in or switched by another program.

### Windows specifics

* The display list comes directly from the **Windows display manager** (the CCD API,
  `QueryDisplayConfig` with all paths). Every attached monitor is reported there - including
  monitors that are currently switched off - with its EDID name, monitor interface path,
  desktop rectangle and rotation. Enabled/disabled state is the `DISPLAYCONFIG_PATH_ACTIVE`
  flag, so no separate bookkeeping is involved.
* The primary display is the one whose desktop rectangle starts at `(0, 0)`.
* Source modes are reported pre-rotation; the tool swaps width and height for 90°/270°
  monitors so the menu shows the real desktop size (e.g. 1440×2560).
* Switching off removes the monitor's path from the supplied configuration and commits it
  with `SetDisplayConfig`; a GDI zero-mode detach exists only as a fallback.
* Before detaching, the exact source (desktop) and target (signal) mode, rotation, scaling
  and position are captured and stored per monitor target.
* Switching on replays those modes for that monitor's target, choosing a free source. It
  never relies on a `\\.\DISPLAYn` name, which Windows reassigns as the topology changes.
* State files written by older versions (which only stored a GDI `DEVMODE`) are migrated by
  activating the preferred mode and then restoring rotation and position.
* If there is no saved mode at all, the monitor is activated through `SetDisplayConfig` and
  Windows chooses a mode.
* Only the mode/position needed for exact restore is stored, in
  `%LOCALAPPDATA%\quick-display-manager\display-modes.toml`. It is never used to decide
  whether a monitor is on.
* `ShellExecuteW` opens the config file/folder; `AllowSetForegroundWindow` ensures the
  window actually comes to the front after a tray-menu click.
* The tray icon is re-registered when Explorer restarts (`TaskbarCreated` broadcast), with
  delete-then-add and exponential backoff while the shell is unavailable.
* "Start at Login" writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
* A named mutex allows only one tray instance; a second one exits with a message.
* Log file: `%LOCALAPPDATA%\quick-display-manager\quick-display-manager.log`.

### Linux specifics

* X11: `xrandr --query` is parsed for outputs, geometry and the primary flag; switching uses
  `--off` and `--auto --right-of <rightmost>`.
* wlroots Wayland: `wlr-randr` output is parsed (enabled state, model, position, current
  mode); switching uses `--on`/`--off`.
* KDE Plasma: `kscreen-doctor --outputs` is parsed (enabled/connected/priority/geometry);
  switching uses `output.<name>.enable` / `.disable`.
* Monitor names are read from the EDID block in `/sys/class/drm/*/edid` (descriptor `0xFC`),
  falling back to the connector name (`DP-1`, `HDMI-A-1`, …).
* Global hotkeys use X11 key grabs: key symbols are resolved through the keyboard mapping,
  NumLock/CapsLock/ScrollLock variants are grabbed, auto-repeat is debounced.
* The tray is a StatusNotifierItem served over D-Bus by `ksni` — no GTK or
  libappindicator dependency.

### Persistence and recovery

* Config: user-edited, never overwritten after the first creation (a broken file is reported,
  not replaced).
* Saved display modes (Windows): written whenever a monitor is switched off, so it can be
  put back exactly as it was.
* If a monitor comes back at the wrong size/position, delete
  `display-modes.toml` and switch it on again - the display manager/driver default is used.

### Long-running operation

The utility is intended to stay in the tray for weeks, so resources are bounded:

* The log rotates at 1 MiB (on write, not only at startup) and keeps one `.old` segment.
* The shell update queue is capped; only the newest state is kept.
* Worker/hotkey/event-loop threads are fixed in number and joined on quit.
* Helper processes are reaped asynchronously and killed after 10 seconds if they hang, so
  no zombies or stuck threads accumulate (Linux `notify-send`/`xdg-open`).
* The X11 hotkey thread stops with a notification if the X server goes away instead of
  retrying in a tight loop.
* Display state is re-read every 5 seconds; nothing is retained per poll.
* Tray menu objects, icons, GDI bitmaps, registry keys and instance handles are released
  explicitly (verified with handle/GDI/USER counts).
* In Windows state, only the exact source/target mode and position are kept, keyed by the
  monitor target; transient GDI device names are never used to restore a mode.
* Measured on Windows 11 with three monitors: about 2 MB private memory, 13 MB working set,
  under 0.01 % of one core idle, flat handle/GDI/USER counts across 150 menu opens and
  repeated display toggles, and a clean exit.

## Project layout

| Path | Purpose |
|---|---|
| `src/main.rs` | CLI entry point, tray bootstrap, worker loop |
| `src/lib.rs` | crate root, module wiring, constants |
| `src/app.rs` | shared behaviour: menu model, binding resolution, safety rules, tests |
| `src/model.rs` | `Command`, `MenuItem`, `UiModel`, `Notice`, channel messages |
| `src/hotkey.rs` | portable hotkey type, parser, `Display` |
| `src/config.rs` | `config.toml` schema, default generation, commented renderer, tests |
| `src/cli.rs` | argument parsing, help text, tests |
| `src/paths.rs` | config/state/log locations per OS |
| `src/logging.rs` | file logger with rotation and a dependency-free timestamp |
| `src/display/mod.rs` | `Display`, `DisplayError`, `DisplayControl`, matching |
| `src/display/edid.rs` | EDID name/manufacturer parsing (Linux + tests) |
| `src/display/windows.rs` | Win32 backend: CCD enumeration, GDI mode save/replay, CCD activation fallback |
| `src/display/linux.rs` | xrandr / wlr-randr / kscreen-doctor backend |
| `src/autostart/{mod,windows,linux}.rs` | registry and XDG autostart |
| `src/shell/mod.rs` | tray/hotkey/event-loop traits and the update pump |
| `src/shell/icon.rs` | tray icon drawn in code (RGBA) |
| `src/shell/windows.rs` | message window, tray icon, popup menu, hotkeys |
| `src/shell/linux.rs` | StatusNotifierItem tray + X11 hotkey thread |
| `.github/workflows/ci.yml` | fmt, clippy, tests and release build on Windows and Linux |

The complete source of every file follows in the [appendix](#appendix-full-source-code).

## File locations

| What | Windows | Linux |
|---|---|---|
| Config | `%APPDATA%\quick-display-manager\config.toml` | `$XDG_CONFIG_HOME/quick-display-manager/config.toml` (default `~/.config/…`) |
| Saved modes | `%LOCALAPPDATA%\quick-display-manager\display-modes.toml` | — |
| Log | `%LOCALAPPDATA%\quick-display-manager\quick-display-manager.log` | `$XDG_STATE_HOME/quick-display-manager/quick-display-manager.log` (default `~/.local/state/…`) |
| PID (Linux) | — | `$XDG_STATE_HOME/quick-display-manager/quick-display-manager.pid` |

`quick-display-manager --config-path` prints the exact config path on any platform.

## Development

```bash
cargo test                                  # 46 unit tests
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
cargo build --release

# type-check and lint the Linux-only code from another host:
cargo check  --target x86_64-unknown-linux-gnu --all-targets
cargo clippy --target x86_64-unknown-linux-gnu --all-targets -- -D warnings
```

The tests cover:

* hotkey parsing, canonical formatting, rejection of unsafe combinations;
* config generation (including duplicate monitor names), round-tripping through the
  commented renderer, aliases and unknown keys;
* monitor matching precedence (exact id → exact name → substring);
* menu construction: labels, duplicates, primary marker, hotkey accelerators, safety gates;
* primary/last-display refusals, `TurnOffOthers`, `TurnOnAll`, backend failures;
* binding resolution, duplicate hotkeys, invalid hotkeys, missing displays;
* reload behaviour (keeps old config when the new file is broken);
* the Windows target map (primary detection from the desktop origin) and legacy-mode
  detection/migration;
* log rotation decisions and the rotate-and-reopen path;
* EDID parsing and the X11 keysym/modifier tables;
* the generated tray icon's shape/state.

CI runs formatting, clippy with `-D warnings`, tests and a release build on
`windows-latest` and `ubuntu-latest`.

The `Release` workflow (`.github/workflows/release.yml`) is started manually. It reads the
version from `Cargo.toml`, runs the tests, builds a static-CRT Windows executable and a
Linux tarball, writes `SHA256SUMS`, and creates or updates a GitHub release (tag defaults to
`v<version>`; draft/prerelease and a custom tag are optional inputs).

## Verification

Developed and exercised on Windows 11 with three monitors:

* AOC Q32G2WG3, 2560×1440, primary (DisplayPort).
* Lenovo L27q-4A, 1440×2560 **rotated portrait** at (-1440, -701) (DisplayPort).
* Philips UHDTV, 3840×2160 at (-5280, -508) (HDMI).

Checked end-to-end:

* fresh config generation and hotkey assignment;
* tray start/stop, single-instance guard, `--quit`, clean shutdown;
* per-monitor hotkey toggle, including restoring the rotated portrait monitor and the 4K TV
  to their exact modes and positions;
* three full identity cycles toggling each monitor independently and confirming the other
  kept its own resolution, rotation and position (Windows compacts the desktop while a
  monitor is off and restores the layout when it returns);
* "off others"/"on all" via hotkeys and CLI;
* the display list coming from the Windows display manager, including monitors that are
  switched off, with rotation-aware geometry;
* exact restore of the rotated portrait monitor and the 4K TV, across restarts;
* activation through the display manager when no saved mode exists;
* primary-display refusal, "last display" refusal;
* autostart registry write/read/remove;
* menu item delivery (verified by automating a real click on **Open Configuration Folder**),
  and the folder opening in the foreground;
* a 24/7 soak on the release build: 150 tray-menu open/close cycles and multiple display
  toggle cycles, with samples after idle periods. Private memory stayed at ~2 MB, working
  set at ~13 MB, idle CPU under 0.01 % of one core, and handle/GDI/USER counts flat
  (168-171 / 18 / 20-21);
* simulated Explorer restart (broadcast `TaskbarCreated`): the tray icon is re-registered
  without leaks or retry storms;
* 46 unit tests, clippy clean, release build.

Linux: the Linux-only code compiles and passes clippy for `x86_64-unknown-linux-gnu`, but
was not run against a live Linux session in this environment.

## Troubleshooting

| Symptom | Cause / fix |
|---|---|
| A hotkey does nothing | Another program owns it. `--list` shows what is bound; the startup notification/log names conflicts. |
| "Refusing to switch off the primary display" | Make another display primary in Display Settings first. |
| A monitor returns at the wrong size/position | Delete `%LOCALAPPDATA%\quick-display-manager\display-modes.toml`, then switch it on again; Windows picks a default mode. |
| Open Configuration Folder did nothing | Fixed in 0.1.0: the folder is opened through `ShellExecuteW` with foreground permission. Rebuild to pick it up. |
| Linux: "no supported display tool found" | Install `xrandr`, `wlr-randr` or use KDE Plasma's `kscreen-doctor`. GNOME Wayland cannot be driven this way. |
| Linux: hotkeys are ignored | You are on Wayland. Use the tray menu or bind `quick-display-manager --toggle …` in the compositor. |
| Tray icon missing on Linux | Your desktop needs a StatusNotifierItem host (most do). Check the log for D-Bus errors. |
| Second instance exits immediately | By design; a named mutex keeps one tray instance. Use the existing icon or `--quit`. |

Logs are appended to the file listed in [File locations](#file-locations); a debug build
(`cargo build`) logs much more detail than a release build.

## License

MIT.

```
MIT License

Copyright (c) 2026 Quick Display Manager contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

## Appendix: full source code

Every file in the repository (except `target/`, `Cargo.lock` and this document) is reproduced
below, generated directly from disk for version 0.1.0. The files on disk remain the source
of truth; this appendix is a complete snapshot for reading and archiving.

### Source index

| File | Lines |
|---|---:|
| `Cargo.toml` | 47 |
| `src/lib.rs` | 30 |
| `src/main.rs` | 254 |
| `src/model.rs` | 141 |
| `src/hotkey.rs` | 283 |
| `src/config.rs` | 342 |
| `src/paths.rs` | 75 |
| `src/logging.rs` | 219 |
| `src/spawn.rs` | 36 |
| `src/cli.rs` | 189 |
| `src/app.rs` | 1187 |
| `src/display/mod.rs` | 187 |
| `src/display/edid.rs` | 93 |
| `src/display/windows.rs` | 986 |
| `src/display/linux.rs` | 453 |
| `src/autostart/mod.rs` | 34 |
| `src/autostart/windows.rs` | 133 |
| `src/autostart/linux.rs` | 63 |
| `src/shell/mod.rs` | 109 |
| `src/shell/icon.rs` | 94 |
| `src/shell/windows.rs` | 732 |
| `src/shell/linux.rs` | 618 |
| `.github/workflows/ci.yml` | 40 |
| `.github/workflows/release.yml` | 238 |
| `.gitignore` | 1 |
| `LICENSE` | 21 |

Total: **6605 lines** across 26 files.

<details>
<summary><code>Cargo.toml</code> &mdash; 47 lines</summary>

```toml
[package]
name = "quick-display-manager"
version = "0.1.0"
edition = "2021"
rust-version = "1.85"
license = "MIT"
description = "System-tray utility that switches external monitors on and off with global hotkeys"
default-run = "quick-display-manager"

[lib]
name = "quick_display_manager"
path = "src/lib.rs"

[[bin]]
name = "quick-display-manager"
path = "src/main.rs"

[dependencies]
log = { version = "0.4", features = ["std"] }
serde = { version = "1", features = ["derive"] }
toml = "0.8"

[target.'cfg(windows)'.dependencies]
windows = { version = "0.62", features = [
    "Win32_Devices_Display",
    "Win32_Foundation",
    "Win32_Graphics_Gdi",
    "Win32_Security",
    "Win32_System_Console",
    "Win32_System_LibraryLoader",
    "Win32_System_Threading",
    "Win32_System_Registry",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",
] }

[target.'cfg(target_os = "linux")'.dependencies]
ksni = { version = "0.3", default-features = false, features = ["blocking", "async-io"] }
x11rb = "0.14"

[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

</details>

<details>
<summary><code>src/lib.rs</code> &mdash; 30 lines</summary>

```rust
//! Quick Display Manager — a small system-tray utility for switching monitors on and off.
//!
//! The crate is split into an operating-system independent core and thin, OS specific
//! backends:
//!
//! * [`display`] — the [`display::DisplayControl`] trait plus one implementation per OS.
//! * [`autostart`] — the [`autostart::Autostart`] trait plus one implementation per OS.
//! * [`shell`] — the [`shell::Tray`], [`shell::Hotkeys`] and [`shell::EventLoop`] traits
//!   (combined into [`shell::Shell`]) plus one implementation per OS.
//! * [`app`] — all behaviour that is worth testing: menu layout, hotkey resolution and
//!   the guards that stop you from switching off the screen you are looking at.

pub mod app;
pub mod autostart;
pub mod cli;
pub mod config;
pub mod display;
pub mod hotkey;
pub mod logging;
pub mod model;
pub mod paths;
pub mod shell;
pub mod spawn;

/// Directory/configuration name used on disk and in notification titles.
pub const APP_NAME: &str = "quick-display-manager";
/// Human readable product name.
pub const APP_TITLE: &str = "Quick Display Manager";
/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
```

</details>

<details>
<summary><code>src/main.rs</code> &mdash; 254 lines</summary>

```rust
//! Command line entry point and tray bootstrap.

use std::sync::mpsc;
use std::time::Duration;

use quick_display_manager::app::App;
use quick_display_manager::cli::{self, Cli, CliCommand};
use quick_display_manager::display;
use quick_display_manager::logging;
use quick_display_manager::model::{Command, Event, Update};
use quick_display_manager::{autostart, paths, shell, APP_TITLE, VERSION};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{APP_TITLE}: {err}");
            1
        }
    };
    std::process::exit(code);
}

fn run(args: &[String]) -> Result<i32, String> {
    let cli = cli::parse(args)?;

    match cli {
        Cli::Help => {
            print!("{}", cli::help());
            return Ok(0);
        }
        Cli::Version => {
            println!("{APP_TITLE} {VERSION}");
            return Ok(0);
        }
        Cli::ConfigPath => {
            println!("{}", paths::config_path().display());
            return Ok(0);
        }
        Cli::QuitRunning => {
            return match shell::quit_running_instance()? {
                true => {
                    println!("{APP_TITLE} is shutting down");
                    Ok(0)
                }
                false => {
                    println!("{APP_TITLE} is not running");
                    Ok(0)
                }
            };
        }
        _ => {}
    }

    let tray_mode = cli == Cli::Tray;
    if tray_mode {
        // Windows gives console applications a console window; the tray does not need it.
        shell::hide_console();
        // Only the long-running instance keeps a log file. One-shot CLI calls print to
        // the terminal, and avoiding extra writers keeps log rotation simple.
        if let Some(path) = logging::init(None) {
            log::debug!("logging to {}", path.display());
        }
    }

    let mut app = App::load(
        display::backend(),
        autostart::backend(),
        paths::config_path(),
    );

    match cli {
        Cli::List => {
            print_list(&app);
            Ok(0)
        }
        Cli::Run(action) => run_action(&mut app, &action),
        Cli::OpenConfig => {
            println!("Configuration file: {}", app.config_path().display());
            match app.execute(&Command::OpenConfigFolder) {
                Some(notice) if notice.error => {
                    eprintln!("{}", notice.text);
                    Ok(1)
                }
                _ => Ok(0),
            }
        }
        _ => run_tray(app),
    }
}

fn run_tray(app: App) -> Result<i32, String> {
    let (event_tx, event_rx) = mpsc::channel::<Event>();
    let (update_tx, update_rx) = mpsc::channel::<Update>();

    let options = shell::ShellOptions {
        model: app.ui_model(),
        bindings: app.bindings().to_vec(),
        events: event_tx,
    };
    let shell = shell::create(options)?;

    let worker = std::thread::Builder::new()
        .name("app-worker".to_string())
        .spawn(move || worker(app, event_rx, update_tx))
        .map_err(|err| format!("could not start the application thread: {err}"))?;

    let result = shell::run(shell, update_rx);
    let _ = worker.join();
    result.map(|_| 0)
}

/// Owns the application state and applies commands coming from the tray and hotkeys.
fn worker(mut app: App, events: mpsc::Receiver<Event>, updates: mpsc::Sender<Update>) {
    log::info!(
        "running with {} display(s), {} hotkey(s), backend `{}`",
        app.displays().len(),
        app.bindings().len(),
        app.backend_name()
    );
    if let Some(notice) = app.startup_notice() {
        let _ = updates.send(Update::Notify(notice));
    }

    let mut bindings = app.bindings().to_vec();
    loop {
        match events.recv_timeout(Duration::from_secs(5)) {
            Ok(Event::Command(Command::Quit)) => {
                log::info!("quit requested");
                let _ = updates.send(Update::Quit);
                return;
            }
            Ok(Event::Command(command)) => {
                log::debug!("command: {command:?}");
                let notice = app.execute(&command);
                let _ = updates.send(Update::Model(app.ui_model()));
                if app.bindings() != bindings.as_slice() {
                    bindings = app.bindings().to_vec();
                    let _ = updates.send(Update::Bindings(bindings.clone()));
                }
                if let Some(notice) = notice {
                    if notice.error || app.notify_enabled() {
                        let _ = updates.send(Update::Notify(notice));
                    }
                }
            }
            Ok(Event::Notice(notice)) => {
                let _ = updates.send(Update::Notify(notice));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Catches monitors that were plugged in or switched by another program.
                if app.refresh() {
                    let _ = updates.send(Update::Model(app.ui_model()));
                    if app.bindings() != bindings.as_slice() {
                        bindings = app.bindings().to_vec();
                        let _ = updates.send(Update::Bindings(bindings.clone()));
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn run_action(app: &mut App, action: &CliCommand) -> Result<i32, String> {
    let command = match action {
        CliCommand::OffOthers => Command::TurnOffOthers,
        CliCommand::OnAll => Command::TurnOnAll,
        CliCommand::On(matcher) | CliCommand::Off(matcher) | CliCommand::Toggle(matcher) => {
            let display = display::find(app.displays(), matcher)
                .ok_or_else(|| format!("no display matches `{matcher}`; try `--list`"))?;
            let wanted = match action {
                CliCommand::On(_) => Some(true),
                CliCommand::Off(_) => Some(false),
                _ => None,
            };
            if let Some(wanted) = wanted {
                if display.enabled == wanted {
                    println!(
                        "{} is already {}",
                        display.name,
                        if wanted { "on" } else { "off" }
                    );
                    return Ok(0);
                }
            }
            Command::ToggleDisplay(display.id.clone())
        }
    };

    match app.execute(&command) {
        Some(notice) if notice.error => {
            eprintln!("{}", notice.text);
            Ok(1)
        }
        Some(notice) => {
            println!("{}", notice.text);
            Ok(0)
        }
        None => Ok(0),
    }
}

fn print_list(app: &App) {
    println!("Backend: {}", app.backend_name());
    println!("Config:  {}", app.config_path().display());
    println!();

    if app.displays().is_empty() {
        println!("No displays were reported by the backend.");
    }
    for display in app.displays() {
        println!("  {}", display.name);
        println!("    id     {}", display.id);
        println!("    state  {}", display.describe());
        if let Some(binding) = app
            .bindings()
            .iter()
            .find(|binding| binding.command == Command::ToggleDisplay(display.id.clone()))
        {
            println!("    hotkey {}", binding.hotkey);
        }
    }

    println!();
    println!("Hotkeys:");
    if app.bindings().is_empty() {
        println!("  (none)");
    }
    for binding in app.bindings() {
        let action = match &binding.command {
            Command::ToggleDisplay(id) => app
                .displays()
                .iter()
                .find(|display| &display.id == id)
                .map(|display| format!("toggle {}", display.name))
                .unwrap_or_else(|| format!("toggle {id}")),
            Command::TurnOffOthers => "turn off other displays".to_string(),
            Command::TurnOnAll => "turn on all displays".to_string(),
            other => format!("{other:?}"),
        };
        println!("  {:<18} {action}", binding.hotkey.to_string());
    }

    let problems = app.problems();
    if !problems.is_empty() {
        println!();
        println!("Warnings:");
        for problem in problems {
            println!("  - {problem}");
        }
    }
}
```

</details>

<details>
<summary><code>src/model.rs</code> &mdash; 141 lines</summary>

```rust
//! Shared data types for the tray shell and the application logic.

use crate::hotkey::Hotkey;

/// Something the user asked for, either from the tray menu or from a hotkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Flip a single display, identified by [`crate::display::Display::id`].
    ToggleDisplay(String),
    /// Switch every display except the primary one off.
    TurnOffOthers,
    /// Switch every connected display on.
    TurnOnAll,
    /// Re-read the configuration file.
    ReloadConfig,
    /// Flip the "start at login" setting.
    ToggleAutostart,
    /// Open the configuration file in its default editor.
    OpenConfigFile,
    /// Open the folder that holds the configuration file.
    OpenConfigFolder,
    /// Stop the utility.
    Quit,
}

/// One line of a tray menu. A `None` command renders as a separator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    /// Accelerator text, rendered on the right of the label where the platform allows it.
    pub accel: Option<String>,
    pub checked: bool,
    pub enabled: bool,
    pub command: Option<Command>,
}

impl MenuItem {
    pub fn action(label: impl Into<String>, command: Command) -> Self {
        Self {
            label: label.into(),
            accel: None,
            checked: false,
            enabled: true,
            command: Some(command),
        }
    }

    pub fn separator() -> Self {
        Self {
            label: String::new(),
            accel: None,
            checked: false,
            enabled: false,
            command: None,
        }
    }

    pub fn is_separator(&self) -> bool {
        self.command.is_none()
    }

    pub fn with_accel(mut self, accel: Option<String>) -> Self {
        self.accel = accel;
        self
    }

    pub fn with_checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Everything a tray needs to draw itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiModel {
    pub tooltip: String,
    pub items: Vec<MenuItem>,
    /// True when at least one non-primary display is switched off; drives the icon.
    pub externals_off: bool,
}

impl Default for UiModel {
    fn default() -> Self {
        Self {
            tooltip: crate::APP_TITLE.to_string(),
            items: Vec::new(),
            externals_off: false,
        }
    }
}

/// A short message for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: false,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            error: true,
        }
    }
}

/// A hotkey together with the command it triggers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub hotkey: Hotkey,
    pub command: Command,
}

/// Messages sent by the shell (tray/hotkeys) to the application worker.
#[derive(Debug, Clone)]
pub enum Event {
    Command(Command),
    Notice(Notice),
}

/// Messages sent by the application worker to the shell.
#[derive(Debug, Clone)]
pub enum Update {
    Model(UiModel),
    Bindings(Vec<HotkeyBinding>),
    Notify(Notice),
    Quit,
}
```

</details>

<details>
<summary><code>src/hotkey.rs</code> &mdash; 283 lines</summary>

```rust
//! Platform independent hotkey description and parser.
//!
//! A hotkey is written as `Modifier+Modifier+Key`, for example `Ctrl+Alt+2` or
//! `Super+Shift+F9`. The same [`Hotkey`] value is translated to a virtual-key code on
//! Windows and to an X11 key symbol on Linux, so the configuration file is portable.

use std::fmt;
use std::str::FromStr;

/// Modifier keys held together with the actual key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows/Command/Meta key.
    pub sup: bool,
}

impl Modifiers {
    /// True when at least one "real" modifier is set. Shift on its own is not enough:
    /// binding plain letters would shadow normal typing everywhere.
    pub fn is_binding_modifier(&self) -> bool {
        self.ctrl || self.alt || self.sup
    }
}

impl fmt::Display for Modifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.sup {
            parts.push("Super");
        }
        f.write_str(&parts.join("+"))
    }
}

/// Keys that are not a letter, a digit or a function key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedKey {
    Enter,
    Escape,
    Space,
    Tab,
    Backspace,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    PrintScreen,
}

impl NamedKey {
    fn parse(token: &str) -> Option<Self> {
        match token {
            "enter" | "return" => Some(Self::Enter),
            "esc" | "escape" => Some(Self::Escape),
            "space" | "spacebar" => Some(Self::Space),
            "tab" => Some(Self::Tab),
            "backspace" | "bksp" => Some(Self::Backspace),
            "insert" | "ins" => Some(Self::Insert),
            "delete" | "del" => Some(Self::Delete),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            "pageup" | "pgup" | "prior" => Some(Self::PageUp),
            "pagedown" | "pgdn" | "next" => Some(Self::PageDown),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "printscreen" | "prtsc" | "snapshot" => Some(Self::PrintScreen),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enter => "Enter",
            Self::Escape => "Escape",
            Self::Space => "Space",
            Self::Tab => "Tab",
            Self::Backspace => "Backspace",
            Self::Insert => "Insert",
            Self::Delete => "Delete",
            Self::Home => "Home",
            Self::End => "End",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Up => "Up",
            Self::Down => "Down",
            Self::PrintScreen => "PrintScreen",
        }
    }
}

/// The non-modifier part of a hotkey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// `A`–`Z` or `0`–`9`, stored uppercase.
    Char(char),
    /// `F1`–`F24`.
    Function(u8),
    Named(NamedKey),
}

impl Key {
    fn parse(token: &str) -> Option<Self> {
        if token.chars().count() == 1 {
            let c = token.chars().next()?;
            if c.is_ascii_alphanumeric() {
                return Some(Self::Char(c.to_ascii_uppercase()));
            }
        }
        let upper = token.to_ascii_uppercase();
        if let Some(digits) = upper.strip_prefix('F') {
            if let Ok(n) = digits.parse::<u8>() {
                if (1..=24).contains(&n) {
                    return Some(Self::Function(n));
                }
            }
        }
        NamedKey::parse(&token.to_ascii_lowercase()).map(Self::Named)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{c}"),
            Self::Function(n) => write!(f, "F{n}"),
            Self::Named(n) => f.write_str(n.as_str()),
        }
    }
}

/// A complete key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub mods: Modifiers,
    pub key: Key,
}

impl Hotkey {
    pub fn new(mods: Modifiers, key: Key) -> Self {
        Self { mods, key }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.mods.ctrl && !self.mods.alt && !self.mods.shift && !self.mods.sup {
            return write!(f, "{}", self.key);
        }
        write!(f, "{}+{}", self.mods, self.key)
    }
}

impl FromStr for Hotkey {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let raw = s.trim();
        if raw.is_empty() {
            return Err("hotkey is empty".to_string());
        }
        let tokens: Vec<&str> = raw.split('+').map(str::trim).collect();
        if tokens.iter().any(|t| t.is_empty()) {
            return Err(format!(
                "`{raw}` contains an empty key, use e.g. `Ctrl+Alt+1`"
            ));
        }

        let mut mods = Modifiers::default();
        for token in &tokens[..tokens.len() - 1] {
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" | "win" | "windows" | "cmd" | "command" | "meta" => mods.sup = true,
                other => return Err(format!("`{other}` is not a modifier in `{raw}`")),
            }
        }

        let key_token = tokens[tokens.len() - 1];
        let key = Key::parse(key_token)
            .ok_or_else(|| format!("`{key_token}` is not a supported key in `{raw}`"))?;

        if !mods.is_binding_modifier() {
            return Err(format!(
                "`{raw}` needs at least one of Ctrl, Alt or Super so it does not shadow normal typing"
            ));
        }

        Ok(Self { mods, key })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Hotkey {
        s.parse().unwrap()
    }

    #[test]
    fn parses_digits_and_letters() {
        let hk = parse("Ctrl+Alt+2");
        assert!(hk.mods.ctrl && hk.mods.alt && !hk.mods.shift && !hk.mods.sup);
        assert_eq!(hk.key, Key::Char('2'));
        assert_eq!(parse("super+shift+d").key, Key::Char('D'));
    }

    #[test]
    fn parses_function_and_named_keys() {
        assert_eq!(parse("Ctrl+F12").key, Key::Function(12));
        assert_eq!(parse("Alt+PageDown").key, Key::Named(NamedKey::PageDown));
        assert_eq!(
            parse("Ctrl+Alt+PrintScreen").key,
            Key::Named(NamedKey::PrintScreen)
        );
    }

    #[test]
    fn accepts_alternative_modifier_names() {
        let hk = parse("Control+Option+Meta+1");
        assert!(hk.mods.ctrl && hk.mods.alt && hk.mods.sup);
        assert_eq!(format!("{hk}"), "Ctrl+Alt+Super+1");
    }

    #[test]
    fn round_trips_through_display() {
        for text in [
            "Ctrl+Alt+1",
            "Shift+Super+F9",
            "Ctrl+Alt+Shift+0",
            "Alt+PrintScreen",
        ] {
            assert_eq!(parse(text).to_string(), text);
        }
    }

    #[test]
    fn rejects_unsafe_or_nonsense_combinations() {
        assert!("F5".parse::<Hotkey>().is_err());
        assert!("Shift+1".parse::<Hotkey>().is_err());
        assert!("Ctrl+Alt+Nope".parse::<Hotkey>().is_err());
        assert!("Hyper+1".parse::<Hotkey>().is_err());
        assert!("".parse::<Hotkey>().is_err());
        assert!("Ctrl+Alt+F25".parse::<Hotkey>().is_err());
    }

    #[test]
    fn shift_only_is_not_a_binding_modifier() {
        assert!(!Modifiers {
            shift: true,
            ..Default::default()
        }
        .is_binding_modifier());
        assert!(Modifiers {
            alt: true,
            ..Default::default()
        }
        .is_binding_modifier());
    }
}
```

</details>

<details>
<summary><code>src/config.rs</code> &mdash; 342 lines</summary>

```rust
//! Reading, generating and validating `config.toml`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::display::Display;

/// Root of the configuration file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub hotkeys: GlobalHotkeys,
    #[serde(rename = "display", alias = "displays")]
    pub displays: Vec<DisplayRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// Show a desktop notification after each successful switch.
    pub notify: bool,
}

impl Default for General {
    fn default() -> Self {
        Self { notify: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalHotkeys {
    /// Switch every display except the primary one off.
    pub turn_off_others: Option<String>,
    /// Switch every connected display on.
    pub turn_on_all: Option<String>,
}

/// One `[[display]]` table: which monitor a hotkey applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayRule {
    /// Case-insensitive substring of the display name, the exact name, or the device id.
    #[serde(rename = "match", alias = "id", alias = "name")]
    pub matcher: String,
    /// Hotkey written as `Ctrl+Alt+2`. Defaults to the next free `Ctrl+Alt+<n>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    /// Optional label used in the tray menu instead of the detected monitor name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Config {
    /// Build a usable configuration for the monitors that are attached right now.
    ///
    /// External (non-primary) displays get `Ctrl+Alt+1`, `Ctrl+Alt+2`, ... in
    /// enumeration order. The primary display gets no hotkey because it can never be
    /// switched off. The device id is used when two monitors share a name, so the
    /// generated rules always identify exactly one display.
    pub fn generate(displays: &[Display]) -> Self {
        use std::collections::HashMap;

        let mut name_counts: HashMap<&str, usize> = HashMap::new();
        for display in displays {
            *name_counts.entry(display.name.as_str()).or_insert(0) += 1;
        }

        let mut rules = Vec::new();
        for (next_key, display) in (1u8..=8).zip(displays.iter().filter(|display| !display.primary))
        {
            let unique_name = name_counts.get(display.name.as_str()).copied().unwrap_or(0) == 1;
            rules.push(DisplayRule {
                matcher: if unique_name {
                    display.name.clone()
                } else {
                    display.id.clone()
                },
                hotkey: Some(format!("Ctrl+Alt+{next_key}")),
                label: None,
            });
        }
        Self {
            general: General::default(),
            hotkeys: GlobalHotkeys {
                turn_off_others: Some("Ctrl+Alt+0".to_string()),
                turn_on_all: Some("Ctrl+Alt+Shift+0".to_string()),
            },
            displays: rules,
        }
    }

    /// Render a commented configuration file. Used the first time the app starts.
    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("# Quick Display Manager configuration\n");
        out.push_str("#\n");
        out.push_str(
            "# Hotkeys are written as Modifier+Modifier+Key. Modifiers: Ctrl, Alt, Shift,\n",
        );
        out.push_str("# Super (the Windows key). Keys: A-Z, 0-9, F1-F12, Enter, Escape, Space,\n");
        out.push_str("# Tab, Backspace, Insert, Delete, Home, End, PageUp, PageDown, Left,\n");
        out.push_str("# Right, Up, Down, PrintScreen.\n");
        out.push_str("#\n");
        out.push_str("# `match` is matched case-insensitively against the monitor name; a\n");
        out.push_str("# substring is enough. The monitor device id works too and is more stable\n");
        out.push_str(
            "# when two monitors share a name. Run `quick-display-manager --list` to see\n",
        );
        out.push_str("# the ids and names of everything that is currently connected.\n");
        out.push_str("#\n");
        out.push_str("# The primary display is never switched off, so it is not listed here.\n\n");

        out.push_str("[general]\n");
        out.push_str("# Show a desktop notification after each switch.\n");
        out.push_str(&format!("notify = {}\n\n", self.general.notify));

        out.push_str("[hotkeys]\n");
        if let Some(hk) = &self.hotkeys.turn_off_others {
            out.push_str("# Switch every display except the primary one off.\n");
            out.push_str(&format!("turn_off_others = \"{}\"\n", toml_escape(hk)));
        }
        if let Some(hk) = &self.hotkeys.turn_on_all {
            out.push_str("# Switch every connected display back on.\n");
            out.push_str(&format!("turn_on_all = \"{}\"\n", toml_escape(hk)));
        }
        out.push('\n');

        for rule in &self.displays {
            out.push_str("[[display]]\n");
            out.push_str(&format!("match = \"{}\"\n", toml_escape(&rule.matcher)));
            match &rule.hotkey {
                Some(hk) => out.push_str(&format!("hotkey = \"{}\"\n\n", toml_escape(hk))),
                None => out.push_str("# hotkey = \"Ctrl+Alt+1\"\n\n"),
            }
        }
        out
    }

    /// Parse a configuration file from text.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

fn toml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

/// Result of loading the configuration.
pub struct LoadedConfig {
    pub config: Config,
    /// Path that was read (or written when the file did not exist yet).
    pub path: PathBuf,
    /// Non-fatal problems worth telling the user about.
    pub problems: Vec<String>,
}

/// Read `path`, creating it with sensible defaults when it does not exist.
///
/// A broken file is never overwritten: the defaults are used for this session and the
/// problem is reported so the user can fix the file.
pub fn load_or_create(path: &Path, displays: &[Display]) -> LoadedConfig {
    let mut problems = Vec::new();

    match fs::read_to_string(path) {
        Ok(text) => match Config::parse(&text) {
            Ok(config) => LoadedConfig {
                config,
                path: path.to_path_buf(),
                problems,
            },
            Err(err) => {
                problems.push(format!(
                    "{} could not be parsed ({}); using built-in defaults",
                    path.display(),
                    first_line(&err.to_string())
                ));
                LoadedConfig {
                    config: Config::generate(displays),
                    path: path.to_path_buf(),
                    problems,
                }
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let config = Config::generate(displays);
            if let Some(parent) = path.parent() {
                if let Err(err) = fs::create_dir_all(parent) {
                    problems.push(format!("could not create {}: {err}", parent.display()));
                }
            }
            match fs::write(path, config.render()) {
                Ok(()) => problems.push(format!(
                    "created default configuration at {}",
                    path.display()
                )),
                Err(err) => problems.push(format!("could not write {}: {err}", path.display())),
            }
            LoadedConfig {
                config,
                path: path.to_path_buf(),
                problems,
            }
        }
        Err(err) => {
            problems.push(format!(
                "could not read {}: {err}; using built-in defaults",
                path.display()
            ));
            LoadedConfig {
                config: Config::generate(displays),
                path: path.to_path_buf(),
                problems,
            }
        }
    }
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or(text).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::Display;

    fn display(name: &str, primary: bool) -> Display {
        Display {
            id: format!("ID-{name}"),
            name: name.to_string(),
            enabled: true,
            primary,
            width: 1920,
            height: 1080,
            x: 0,
            y: 0,
            device_name: format!("DEV-{name}"),
        }
    }

    #[test]
    fn generated_config_skips_the_primary_display() {
        let displays = vec![
            display("Built-in", true),
            display("Dell", false),
            display("LG", false),
        ];
        let config = Config::generate(&displays);
        assert_eq!(config.displays.len(), 2);
        assert_eq!(config.displays[0].matcher, "Dell");
        assert_eq!(config.displays[0].hotkey.as_deref(), Some("Ctrl+Alt+1"));
        assert_eq!(config.displays[1].hotkey.as_deref(), Some("Ctrl+Alt+2"));
    }

    #[test]
    fn generated_config_round_trips_through_the_renderer() {
        let displays = vec![
            display("Built-in", true),
            display("Dell \"U\" \\ 27", false),
        ];
        let config = Config::generate(&displays);
        let text = config.render();
        let parsed = Config::parse(&text).expect("generated config must parse");
        assert_eq!(parsed, config);
    }

    #[test]
    fn minimal_config_is_filled_with_defaults() {
        let config = Config::parse(
            r#"
            [[display]]
            match = "DP-1"
            "#,
        )
        .unwrap();
        assert!(config.general.notify);
        assert_eq!(config.hotkeys, GlobalHotkeys::default());
        assert_eq!(config.displays.len(), 1);
        assert_eq!(config.displays[0].hotkey, None);
    }

    #[test]
    fn accepts_id_and_displays_aliases() {
        let config = Config::parse(
            r#"
            [[displays]]
            id = "DP-1"
            hotkey = "Ctrl+Alt+3"
            "#,
        )
        .unwrap();
        assert_eq!(config.displays[0].matcher, "DP-1");
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let config = Config::parse(
            r#"
            something_made_up = 4
            [general]
            notify = false
            "#,
        )
        .unwrap();
        assert!(!config.general.notify);
    }

    #[test]
    fn parses_the_global_hotkeys() {
        let config = Config::parse(
            r#"
            [hotkeys]
            turn_off_others = "Ctrl+Alt+0"
            turn_on_all = "Ctrl+Alt+Shift+0"
            "#,
        )
        .unwrap();
        assert_eq!(
            config.hotkeys.turn_off_others.as_deref(),
            Some("Ctrl+Alt+0")
        );
        assert_eq!(
            config.hotkeys.turn_on_all.as_deref(),
            Some("Ctrl+Alt+Shift+0")
        );
    }
}
```

</details>

<details>
<summary><code>src/paths.rs</code> &mdash; 75 lines</summary>

```rust
//! Platform specific file locations.

use std::path::PathBuf;

use crate::APP_NAME;

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(not(windows))]
fn home() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env_path("USERPROFILE")
    }
    #[cfg(not(windows))]
    {
        env_path("HOME")
    }
}

/// Directory that holds `config.toml`.
pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = env_path("APPDATA") {
            return appdata.join(APP_NAME);
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = env_path("XDG_CONFIG_HOME") {
            return xdg.join(APP_NAME);
        }
        if let Some(home) = home() {
            return home.join(".config").join(APP_NAME);
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(APP_NAME)
}

/// Directory that holds the log file.
pub fn state_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = env_path("LOCALAPPDATA") {
            return local.join(APP_NAME);
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = env_path("XDG_STATE_HOME") {
            return xdg.join(APP_NAME);
        }
        if let Some(home) = home() {
            return home.join(".local").join("state").join(APP_NAME);
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(APP_NAME)
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn log_path() -> PathBuf {
    state_dir().join("quick-display-manager.log")
}
```

</details>

<details>
<summary><code>src/logging.rs</code> &mdash; 219 lines</summary>

```rust
//! Minimal file logger with size-based rotation.
//!
//! The utility usually runs without a console and is meant to keep running for weeks, so
//! the log is capped at 1 MiB: when it is full it is moved to `<name>.log.old` and a fresh
//! file is started. Rotation happens on write, not only at startup, so a long-running
//! instance cannot grow the file without bound.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::paths;

/// Rotate when the file would grow past this size.
const MAX_BYTES: u64 = 1024 * 1024;

struct LogFile {
    file: Option<File>,
    path: PathBuf,
    size: u64,
}

struct FileLogger {
    inner: Mutex<LogFile>,
}

fn open_append(path: &Path) -> (Option<File>, u64) {
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(file) => {
            let size = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
            (Some(file), size)
        }
        Err(_) => (None, 0),
    }
}

/// Would appending `incoming` bytes push the file past the limit?
fn should_rotate(size: u64, incoming: u64) -> bool {
    size.saturating_add(incoming) > MAX_BYTES
}

/// Close the current file, move it aside and start a new one.
fn rotate(inner: &mut LogFile) {
    inner.file = None;
    let Some(name) = inner.path.file_name() else {
        return;
    };
    let backup = inner
        .path
        .with_file_name(format!("{}.old", name.to_string_lossy()));
    let _ = fs::remove_file(&backup);
    let _ = fs::rename(&inner.path, &backup);
    let (file, size) = open_append(&inner.path);
    inner.file = file;
    inner.size = size;
}

impl Log for FileLogger {
    fn enabled(&self, _metadata: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            Level::Error => "ERROR",
            Level::Warn => "WARN ",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        };
        let line = format!(
            "{} {level} {}: {}\n",
            timestamp_now(),
            record.target(),
            record.args()
        );

        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.file.is_none() {
            let (file, size) = open_append(&inner.path);
            inner.file = file;
            inner.size = size;
        }
        if should_rotate(inner.size, line.len() as u64) {
            rotate(&mut inner);
        }
        if let Some(file) = inner.file.as_mut() {
            if file.write_all(line.as_bytes()).is_ok() {
                let _ = file.flush();
                inner.size = inner.size.saturating_add(line.len() as u64);
            }
        }
    }

    fn flush(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(file) = inner.file.as_mut() {
                let _ = file.flush();
            }
        }
    }
}

/// Install the logger, writing to `path`. Returns the path on success.
pub fn init(path: Option<&Path>) -> Option<PathBuf> {
    let path = path.map(PathBuf::from).unwrap_or_else(paths::log_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let (file, size) = open_append(&path);
    let file = file?;

    let logger = Box::new(FileLogger {
        inner: Mutex::new(LogFile {
            file: Some(file),
            path: path.clone(),
            size,
        }),
    });
    if log::set_boxed_logger(logger).is_err() {
        return None;
    }
    // Debug build keeps a verbose log; release builds stay quiet.
    log::set_max_level(if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    });
    log::info!(
        "--- {} {} starting ({}) ---",
        crate::APP_TITLE,
        crate::VERSION,
        std::env::consts::OS
    );
    Some(path)
}

/// `2026-11-16 09:41:12 UTC`, without pulling in a date library.
fn timestamp_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0) as i64;
    let (year, month, day) = civil_from_days(secs / 86_400);
    let rem = secs % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Howard Hinnant's days-to-civil conversion.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
        assert_eq!(civil_from_days(19_725), (2024, 1, 3));
    }

    #[test]
    fn rotation_decision_uses_the_file_size() {
        assert!(!should_rotate(MAX_BYTES - 10, 5));
        assert!(should_rotate(MAX_BYTES - 10, 11));
        assert!(should_rotate(MAX_BYTES + 1, 1));
        assert!(should_rotate(u64::MAX, 1), "overflow-safe");
    }

    #[test]
    fn rotation_moves_the_file_and_starts_a_new_one() {
        let dir = std::env::temp_dir().join(format!("qdm-log-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.log");
        fs::write(&path, vec![b'x'; 2048]).unwrap();

        let (file, size) = open_append(&path);
        let mut inner = LogFile {
            file,
            path: path.clone(),
            size,
        };
        rotate(&mut inner);

        let backup = dir.join("test.log.old");
        assert!(backup.is_file(), "old log exists");
        assert_eq!(fs::metadata(&backup).unwrap().len(), 2048);
        assert!(path.is_file(), "a new log was created");
        assert_eq!(inner.size, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
```

</details>

<details>
<summary><code>src/spawn.rs</code> &mdash; 36 lines</summary>

```rust
//! Launching short-lived helper processes.
//!
//! `notify-send`, `xdg-open` and friends exit on their own, but on Unix a child that is
//! dropped without `wait()` stays a zombie until the parent exits. This utility is meant
//! to run for weeks, so every helper is reaped on a small detached thread, and a helper
//! that hangs is killed after a timeout.

use std::process::Command;
use std::time::{Duration, Instant};

const HELPER_TIMEOUT: Duration = Duration::from_secs(10);

/// Spawn `command` and reap it asynchronously.
pub fn detached(command: &mut Command) -> std::io::Result<()> {
    let mut child = command.spawn()?;
    let _ = std::thread::Builder::new()
        .name("helper-reaper".to_string())
        .spawn(move || {
            let deadline = Instant::now() + HELPER_TIMEOUT;
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => return,
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    _ => {
                        // The helper is stuck; do not keep a thread and process around.
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                }
            }
        });
    Ok(())
}
```

</details>

<details>
<summary><code>src/cli.rs</code> &mdash; 189 lines</summary>

```rust
//! Command line handling. The tray is the default mode; the flags are for scripting and
//! for figuring out which monitor id to put in the configuration file.

use crate::model::Command;
use crate::{APP_TITLE, VERSION};

/// What the user asked for on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    /// No arguments: run the tray utility.
    Tray,
    Help,
    Version,
    /// Print the monitors, their ids and the resolved hotkeys.
    List,
    /// Print the configuration file path.
    ConfigPath,
    /// Open the configuration folder and print the file path.
    OpenConfig,
    /// Ask a running tray instance to exit.
    QuitRunning,
    /// Perform one action and exit.
    Run(CliCommand),
}

/// One-shot display action requested from the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    On(String),
    Off(String),
    Toggle(String),
    OffOthers,
    OnAll,
}

pub fn help() -> String {
    format!(
        "{APP_TITLE} {VERSION} — switch monitors on and off without opening display settings\n\
         \n\
         USAGE:\n\
         \x20   quick-display-manager                  run in the system tray (default)\n\
         \x20   quick-display-manager --list           list displays, ids and hotkeys\n\
         \x20   quick-display-manager --on <MATCH>     switch a display on\n\
         \x20   quick-display-manager --off <MATCH>    switch a display off\n\
         \x20   quick-display-manager --toggle <MATCH> toggle a display\n\
         \x20   quick-display-manager --off-others     switch off every display but the primary\n\
         \x20   quick-display-manager --on-all         switch every display on\n\
         \x20   quick-display-manager --config-path    print the configuration file path\n\
         \x20   quick-display-manager --open-config    open the configuration folder\n\
         \x20   quick-display-manager --quit           stop the tray instance that is running\n\
         \x20   quick-display-manager --help           show this help\n\
         \x20   quick-display-manager --version        show the version\n\
         \n\
         MATCH is compared case-insensitively with a display name or id; a substring is\n\
         enough, for example `--off dell`. Quoting keeps names with spaces together.\n\
         \n\
         In tray mode, use the tray menu or the global hotkeys from the configuration\n\
         file. `--list` shows which hotkey is bound to which display.\n"
    )
}

/// Parse the command line (without the program name).
pub fn parse(args: &[String]) -> Result<Cli, String> {
    if args.is_empty() {
        return Ok(Cli::Tray);
    }

    // A single informational flag is enough to leave tray mode.
    if let Some(first) = args.first() {
        match first.as_str() {
            "-h" | "--help" | "help" => return precedence(&args[1..], Cli::Help),
            "-V" | "--version" | "version" => return precedence(&args[1..], Cli::Version),
            "-l" | "--list" => return precedence(&args[1..], Cli::List),
            "--config-path" => return precedence(&args[1..], Cli::ConfigPath),
            "--open-config" => return precedence(&args[1..], Cli::OpenConfig),
            "--quit" => return precedence(&args[1..], Cli::QuitRunning),
            _ => {}
        }
    }

    let (flag, rest) = match args.split_first() {
        Some(pair) => pair,
        None => return Ok(Cli::Tray),
    };
    let one_arg = |rest: &[String]| -> Result<String, String> {
        match rest {
            [value] => Ok(value.clone()),
            [] => Err(format!(
                "`{flag}` needs a monitor name or id, e.g. `{flag} dell`"
            )),
            _ => Err(format!(
                "`{flag}` accepts exactly one monitor name or id (quote names with spaces)"
            )),
        }
    };

    let command = match flag.as_str() {
        "--on" => CliCommand::On(one_arg(rest)?),
        "--off" => CliCommand::Off(one_arg(rest)?),
        "--toggle" => CliCommand::Toggle(one_arg(rest)?),
        "--off-others" => CliCommand::OffOthers,
        "--on-all" => CliCommand::OnAll,
        other => return Err(format!("unknown argument `{other}`; try `--help`")),
    };
    if !rest.is_empty() && matches!(command, CliCommand::OffOthers | CliCommand::OnAll) {
        return Err(format!("`{flag}` does not take an argument"));
    }
    Ok(Cli::Run(command))
}

/// Informational flags win, but a stray argument is still an error.
fn precedence(rest: &[String], cli: Cli) -> Result<Cli, String> {
    match rest.first() {
        None => Ok(cli),
        Some(extra) => Err(format!("unexpected argument `{extra}`")),
    }
}

/// Turn a CLI action into a [`Command`] once the displays are known.
pub fn command_for(
    action: &CliCommand,
    displays: &[crate::display::Display],
) -> Result<Command, String> {
    match action {
        CliCommand::OffOthers => Ok(Command::TurnOffOthers),
        CliCommand::OnAll => Ok(Command::TurnOnAll),
        CliCommand::On(matcher) | CliCommand::Off(matcher) | CliCommand::Toggle(matcher) => {
            let display = crate::display::find(displays, matcher)
                .ok_or_else(|| format!("no display matches `{matcher}`; try `--list`"))?;
            // `On`/`Off` are expressed as a toggle only when a change is needed, so be
            // explicit here and let the caller decide.
            Ok(Command::ToggleDisplay(display.id.clone()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn no_arguments_means_tray_mode() {
        assert_eq!(parse(&[]).unwrap(), Cli::Tray);
    }

    #[test]
    fn parses_display_actions() {
        assert_eq!(
            parse(&args(&["--off", "dell"])).unwrap(),
            Cli::Run(CliCommand::Off("dell".into()))
        );
        assert_eq!(
            parse(&args(&["--on-all"])).unwrap(),
            Cli::Run(CliCommand::OnAll)
        );
        assert_eq!(parse(&args(&["--list"])).unwrap(), Cli::List);
    }

    #[test]
    fn rejects_missing_arguments_and_unknown_flags() {
        assert!(parse(&args(&["--off"])).is_err());
        assert!(parse(&args(&["--off", "a", "b"])).is_err());
        assert!(parse(&args(&["--frobnicate"])).is_err());
        assert!(parse(&args(&["--list", "extra"])).is_err());
        assert!(parse(&args(&["--on-all", "extra"])).is_err());
    }

    #[test]
    fn help_mentions_every_flag() {
        let text = help();
        for flag in [
            "--list",
            "--on",
            "--off",
            "--toggle",
            "--off-others",
            "--on-all",
            "--config-path",
            "--open-config",
            "--quit",
        ] {
            assert!(text.contains(flag), "help is missing {flag}");
        }
    }
}
```

</details>

<details>
<summary><code>src/app.rs</code> &mdash; 1187 lines</summary>

```rust
//! Application logic shared by every platform.
//!
//! Everything that is worth testing lives here: which displays a hotkey maps to, what
//! the tray menu looks like, and the safety rules that stop the user from switching off
//! the only screen that is on.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::autostart::Autostart;
use crate::config::{self, Config};
use crate::display::{self, Display, DisplayControl};
use crate::hotkey::Hotkey;
use crate::model::{Command, HotkeyBinding, MenuItem, Notice, UiModel};
use crate::APP_TITLE;

pub struct App {
    control: Box<dyn DisplayControl>,
    autostart: Box<dyn Autostart>,
    config: Config,
    config_path: PathBuf,
    displays: Vec<Display>,
    bindings: Vec<HotkeyBinding>,
    autostart_enabled: bool,
    config_problems: Vec<String>,
    binding_problems: Vec<String>,
}

impl App {
    /// Load the configuration, enumerate the monitors and resolve the hotkeys.
    ///
    /// This never fails: problems are collected and reported through [`App::problems`].
    pub fn load(
        control: Box<dyn DisplayControl>,
        autostart: Box<dyn Autostart>,
        config_path: PathBuf,
    ) -> Self {
        let mut config_problems = Vec::new();
        let displays = match control.list() {
            Ok(list) => list,
            Err(err) => {
                config_problems.push(format!("could not enumerate displays: {err}"));
                Vec::new()
            }
        };

        let loaded = config::load_or_create(&config_path, &displays);
        config_problems.extend(loaded.problems);

        let autostart_enabled = match autostart.enabled() {
            Ok(value) => value,
            Err(err) => {
                log::warn!("could not read the autostart setting: {err}");
                false
            }
        };

        let mut app = Self {
            control,
            autostart,
            config: loaded.config,
            config_path: loaded.path,
            displays,
            bindings: Vec::new(),
            autostart_enabled,
            config_problems,
            binding_problems: Vec::new(),
        };
        app.rebuild_bindings();
        app
    }

    pub fn backend_name(&self) -> &'static str {
        self.control.backend_name()
    }

    pub fn displays(&self) -> &[Display] {
        &self.displays
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn notify_enabled(&self) -> bool {
        self.config.general.notify
    }

    pub fn autostart_enabled(&self) -> bool {
        self.autostart_enabled
    }

    pub fn bindings(&self) -> &[HotkeyBinding] {
        &self.bindings
    }

    /// Every non-fatal problem collected so far, ready to be shown to the user.
    pub fn problems(&self) -> Vec<String> {
        let mut all = self.config_problems.clone();
        all.extend(self.binding_problems.iter().cloned());
        all
    }

    /// A single notification describing startup problems, if there are any.
    ///
    /// Creating the default configuration is intentionally not reported: it happens on
    /// the first run and is not an error.
    pub fn startup_notice(&self) -> Option<Notice> {
        let relevant: Vec<String> = self
            .problems()
            .into_iter()
            .filter(|problem| !problem.starts_with("created default configuration"))
            .collect();
        if relevant.is_empty() {
            None
        } else {
            Some(Notice::error(relevant.join("; ")))
        }
    }

    /// Re-enumerate the displays. Returns true when the set changed.
    pub fn refresh(&mut self) -> bool {
        match self.control.list() {
            Ok(list) => {
                if list == self.displays {
                    return false;
                }
                log::info!("display configuration changed ({} displays)", list.len());
                self.displays = list;
                self.rebuild_bindings();
                true
            }
            Err(err) => {
                log::warn!("could not enumerate displays: {err}");
                false
            }
        }
    }

    /// The tray menu for the current state.
    pub fn ui_model(&self) -> UiModel {
        let displays = &self.displays;
        let enabled_count = displays.iter().filter(|display| display.enabled).count();
        let mut items: Vec<MenuItem> = Vec::new();
        let mut used_labels: Vec<String> = Vec::new();

        for display in displays {
            let mut label = self.label_for(display);
            let duplicates = used_labels
                .iter()
                .filter(|existing| **existing == label)
                .count();
            used_labels.push(label.clone());
            if duplicates > 0 {
                label = format!("{label} ({})", duplicates + 1);
            }
            if let Some(resolution) = display.resolution() {
                label = format!("{label}  {resolution}");
            }
            if display.primary {
                label = format!("{label}  (primary)");
            }
            let only_display = display.enabled && enabled_count <= 1 && !display.primary;
            if only_display {
                label = format!("{label}  (only display)");
            }

            let command = Command::ToggleDisplay(display.id.clone());
            let accel = self.accel_for(&command);
            items.push(
                MenuItem::action(label, command)
                    .with_checked(display.enabled)
                    .with_enabled(!display.primary && !only_display)
                    .with_accel(accel),
            );
        }

        if !items.is_empty() {
            items.push(MenuItem::separator());
        }

        let others_on = displays.iter().filter(|d| d.enabled && !d.primary).count();
        items.push(
            MenuItem::action("Turn Off Other Displays", Command::TurnOffOthers)
                .with_enabled(others_on > 0 && enabled_count > others_on)
                .with_accel(self.accel_for(&Command::TurnOffOthers)),
        );
        items.push(
            MenuItem::action("Turn On All Displays", Command::TurnOnAll)
                .with_enabled(displays.iter().any(|d| !d.enabled))
                .with_accel(self.accel_for(&Command::TurnOnAll)),
        );
        items.push(MenuItem::separator());
        items.push(
            MenuItem::action("Start at Login", Command::ToggleAutostart)
                .with_checked(self.autostart_enabled),
        );
        items.push(MenuItem::action(
            "Reload Configuration",
            Command::ReloadConfig,
        ));
        items.push(MenuItem::action(
            "Edit Configuration",
            Command::OpenConfigFile,
        ));
        items.push(MenuItem::action(
            "Open Configuration Folder",
            Command::OpenConfigFolder,
        ));
        items.push(MenuItem::separator());
        items.push(MenuItem::action("Quit", Command::Quit));

        let mut tooltip = format!(
            "{APP_TITLE}\n{enabled_count} of {} displays on",
            displays.len()
        );
        if !self.problems().is_empty() {
            tooltip.push_str(" — configuration has warnings");
        }

        UiModel {
            tooltip,
            items,
            externals_off: displays.iter().any(|d| !d.enabled && !d.primary),
        }
    }

    /// Run a command. Returns a message for the user when there is something to say.
    pub fn execute(&mut self, command: &Command) -> Option<Notice> {
        match command {
            Command::ToggleDisplay(id) => self.toggle_display(id),
            Command::TurnOffOthers => self.turn_off_others(),
            Command::TurnOnAll => self.turn_on_all(),
            Command::ReloadConfig => Some(self.reload_config()),
            Command::ToggleAutostart => Some(self.toggle_autostart()),
            Command::OpenConfigFolder => {
                if let Some(dir) = self.config_path.parent() {
                    log::info!("opening configuration folder {}", dir.display());
                    if let Err(err) = open_in_file_manager(dir) {
                        return Some(Notice::error(err));
                    }
                }
                None
            }
            Command::OpenConfigFile => {
                let path = self.config_path.clone();
                log::info!("opening configuration file {}", path.display());
                if let Err(err) = open_in_file_manager(&path) {
                    return Some(Notice::error(err));
                }
                None
            }
            Command::Quit => None,
        }
    }

    fn enabled_count(&self) -> usize {
        self.displays.iter().filter(|d| d.enabled).count()
    }

    fn label_for(&self, display: &Display) -> String {
        self.config
            .displays
            .iter()
            .find(|rule| {
                rule.label.is_some()
                    && display::find(std::slice::from_ref(display), &rule.matcher).is_some()
            })
            .and_then(|rule| rule.label.clone())
            .unwrap_or_else(|| display.name.clone())
    }

    fn accel_for(&self, command: &Command) -> Option<String> {
        self.bindings
            .iter()
            .find(|binding| &binding.command == command)
            .map(|binding| binding.hotkey.to_string())
    }

    fn find_display(&self, id: &str) -> Option<Display> {
        self.displays
            .iter()
            .find(|display| display.id == id)
            .cloned()
    }

    fn toggle_display(&mut self, id: &str) -> Option<Notice> {
        let Some(display) = self.find_display(id) else {
            return Some(Notice::error("That display is no longer connected"));
        };
        let name = display.name.clone();
        let wanted = !display.enabled;

        if !wanted {
            if display.primary {
                return Some(Notice::error(format!(
                    "Not switching off {name}: it is the primary display. Make another display primary first."
                )));
            }
            if self.enabled_count() <= 1 {
                return Some(Notice::error(
                    "Not switching off the only display that is on.",
                ));
            }
        }

        let mut result = self.control.set_enabled(id, wanted);
        // A monitor node can take a moment to reappear after another display was
        // switched off, so retry before giving up.
        if result.is_err() && wanted {
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(300));
                self.refresh();
                result = self.control.set_enabled(id, wanted);
                if result.is_ok() {
                    break;
                }
            }
        }

        match result {
            Ok(()) => {
                log::info!("{name}: switched {}", if wanted { "on" } else { "off" });
                self.refresh();
                Some(Notice::info(format!(
                    "{name} switched {}",
                    if wanted { "on" } else { "off" }
                )))
            }
            Err(err) => {
                log::error!("{name}: switch failed: {err}");
                self.refresh();
                Some(Notice::error(format!("Could not switch {name}: {err}")))
            }
        }
    }

    fn turn_off_others(&mut self) -> Option<Notice> {
        let targets: Vec<Display> = self
            .displays
            .iter()
            .filter(|display| display.enabled && !display.primary)
            .cloned()
            .collect();

        if targets.is_empty() {
            return Some(Notice::info("No other displays are on"));
        }
        if self.enabled_count() <= targets.len() {
            return Some(Notice::error(
                "Not switching off every display — at least one must stay on.",
            ));
        }

        let mut switched = 0usize;
        let mut failures = Vec::new();
        for target in &targets {
            match self.control.set_enabled(&target.id, false) {
                Ok(()) => switched += 1,
                Err(err) => {
                    log::error!("{}: switch off failed: {err}", target.name);
                    failures.push(format!("{}: {err}", target.name));
                }
            }
        }
        self.refresh();

        if failures.is_empty() {
            Some(Notice::info(format!(
                "Switched off {switched} display{}",
                if switched == 1 { "" } else { "s" }
            )))
        } else {
            Some(Notice::error(format!(
                "Could not switch off {}",
                failures.join("; ")
            )))
        }
    }

    fn turn_on_all(&mut self) -> Option<Notice> {
        if self.displays.iter().all(|display| display.enabled) {
            return Some(Notice::info("Every display is already on"));
        }

        let mut switched: Vec<String> = Vec::new();
        let mut errors: Vec<(String, String)> = Vec::new();

        // Windows can hide a monitor for a moment while the topology changes, so
        // repeat the pass until nothing new shows up.
        for round in 0..3 {
            if round > 0 {
                std::thread::sleep(Duration::from_millis(400));
                self.refresh();
            }
            let targets: Vec<Display> = self
                .displays
                .iter()
                .filter(|display| !display.enabled)
                .cloned()
                .collect();
            if targets.is_empty() {
                break;
            }

            let mut progressed = false;
            for target in &targets {
                match self.control.set_enabled(&target.id, true) {
                    Ok(()) => {
                        log::info!("{}: switched on", target.name);
                        if !switched.contains(&target.id) {
                            switched.push(target.id.clone());
                        }
                        progressed = true;
                    }
                    Err(err) => {
                        log::error!("{}: switch on failed: {err}", target.name);
                        errors.retain(|(id, _)| id != &target.id);
                        errors.push((target.id.clone(), format!("{}: {err}", target.name)));
                    }
                }
            }
            self.refresh();
            if !progressed {
                break;
            }
        }

        if errors.is_empty() {
            Some(Notice::info(format!(
                "Switched on {} display{}",
                switched.len(),
                if switched.len() == 1 { "" } else { "s" }
            )))
        } else {
            Some(Notice::error(format!(
                "Could not switch on {}",
                errors
                    .iter()
                    .map(|(_, message)| message.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            )))
        }
    }

    fn reload_config(&mut self) -> Notice {
        let path = self.config_path.clone();
        let parsed = std::fs::read_to_string(&path)
            .map_err(|err| format!("could not read {}: {err}", path.display()))
            .and_then(|text| {
                Config::parse(&text)
                    .map_err(|err| format!("{} is not valid TOML: {err}", path.display()))
            });

        match parsed {
            Ok(config) => {
                self.config = config;
                self.config_problems.clear();
                self.rebuild_bindings();
                log::info!("configuration reloaded from {}", path.display());
                let problems = self.problems();
                if problems.is_empty() {
                    Notice::info("Configuration reloaded")
                } else {
                    Notice::error(format!(
                        "Configuration reloaded with warnings: {}",
                        problems.join("; ")
                    ))
                }
            }
            Err(err) => {
                log::error!("configuration reload failed: {err}");
                self.config_problems = vec![err.clone()];
                self.rebuild_bindings();
                Notice::error(format!("{err}. Keeping the previous settings."))
            }
        }
    }

    fn toggle_autostart(&mut self) -> Notice {
        let wanted = !self.autostart_enabled;
        match self.autostart.set(wanted) {
            Ok(()) => {
                self.autostart_enabled = wanted;
                Notice::info(if wanted {
                    "Will start at login"
                } else {
                    "Will no longer start at login"
                })
            }
            Err(err) => {
                log::error!("could not change the autostart setting: {err}");
                Notice::error(format!("Could not change the autostart setting: {err}"))
            }
        }
    }

    /// Turn the configuration into concrete hotkey → display bindings.
    ///
    /// Rules whose display is not connected are kept in the file but left unbound, and
    /// missing hotkeys are filled in with the next free `Ctrl+Alt+<n>`.
    fn rebuild_bindings(&mut self) {
        let mut bindings: Vec<HotkeyBinding> = Vec::new();
        let mut problems: Vec<String> = Vec::new();
        let mut used: Vec<Hotkey> = Vec::new();
        let displays = self.displays.clone();

        for rule in &self.config.displays {
            let source = format!("display `{}`", rule.matcher);
            let hotkey = match rule.hotkey.as_deref() {
                Some(text) => match text.trim().parse::<Hotkey>() {
                    Ok(hotkey) => hotkey,
                    Err(err) => {
                        problems.push(format!("{source}: {err}"));
                        continue;
                    }
                },
                None => match next_free_hotkey(&used) {
                    Some(hotkey) => hotkey,
                    None => {
                        problems.push(format!("{source}: no free Ctrl+Alt+<n> shortcut left"));
                        continue;
                    }
                },
            };

            let Some(display) = display::find(&displays, &rule.matcher) else {
                log::debug!("{source}: no matching display is connected");
                continue;
            };
            let matching = displays
                .iter()
                .filter(|candidate| display::matches(candidate, &rule.matcher))
                .count();
            if matching > 1 {
                problems.push(format!(
                    "{source}: `{}` matches {matching} displays, using `{}` — use the device id to be precise",
                    rule.matcher, display.name
                ));
            }

            push_binding(
                &mut bindings,
                &mut problems,
                &mut used,
                hotkey,
                Command::ToggleDisplay(display.id.clone()),
                &source,
            );
        }

        let globals = [
            (
                &self.config.hotkeys.turn_off_others,
                Command::TurnOffOthers,
                "turn_off_others",
            ),
            (
                &self.config.hotkeys.turn_on_all,
                Command::TurnOnAll,
                "turn_on_all",
            ),
        ];
        for (text, command, name) in globals {
            let Some(text) = text else { continue };
            match text.trim().parse::<Hotkey>() {
                Ok(hotkey) => push_binding(
                    &mut bindings,
                    &mut problems,
                    &mut used,
                    hotkey,
                    command,
                    &format!("`{name}`"),
                ),
                Err(err) => problems.push(format!("`{name}`: {err}")),
            }
        }

        for problem in &problems {
            log::warn!("{problem}");
        }
        self.bindings = bindings;
        self.binding_problems = problems;
    }
}

fn push_binding(
    bindings: &mut Vec<HotkeyBinding>,
    problems: &mut Vec<String>,
    used: &mut Vec<Hotkey>,
    hotkey: Hotkey,
    command: Command,
    source: &str,
) {
    if used.contains(&hotkey) {
        problems.push(format!(
            "{source}: `{hotkey}` is already bound to another action; ignored"
        ));
        return;
    }
    used.push(hotkey);
    bindings.push(HotkeyBinding { hotkey, command });
}

fn next_free_hotkey(used: &[Hotkey]) -> Option<Hotkey> {
    (1..=9).find_map(|n| {
        format!("Ctrl+Alt+{n}")
            .parse::<Hotkey>()
            .ok()
            .filter(|hotkey| !used.contains(hotkey))
    })
}

#[cfg(windows)]
fn open_in_file_manager(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};

    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        // The tray menu currently owns the foreground. Without this, the shell opens
        // the folder behind the active window and it looks like nothing happened.
        let _ = AllowSetForegroundWindow(u32::MAX); // ASFW_ANY
    }

    // ShellExecute is the documented way to hand a path to the shell. Spawning
    // explorer.exe directly can fail silently, especially from a windowless process.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code > 32 {
        log::info!("opened {} with the default handler", path.display());
        return Ok(());
    }

    log::warn!(
        "ShellExecuteW could not open {} (code {code}); trying explorer.exe",
        path.display()
    );
    let mut command = std::process::Command::new("explorer.exe");
    command.arg(path);
    crate::spawn::detached(&mut command)
        .map_err(|err| format!("could not open {}: {err}", path.display()))
}

#[cfg(target_os = "linux")]
fn open_in_file_manager(path: &Path) -> Result<(), String> {
    let mut last_error = String::new();
    for (program, prefix) in [("xdg-open", Vec::new()), ("gio", vec!["open"])] {
        let mut command = std::process::Command::new(program);
        command.args(&prefix).arg(path);
        match crate::spawn::detached(&mut command) {
            Ok(()) => return Ok(()),
            Err(err) => last_error = format!("{program}: {err}"),
        }
    }
    Err(format!("could not open {} ({last_error})", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autostart::Autostart;
    use crate::display::{Display, DisplayControl, DisplayError, Result as DisplayResult};
    use std::sync::{Arc, Mutex};

    struct FakeDisplays {
        displays: Arc<Mutex<Vec<Display>>>,
        fail_switch: bool,
    }

    impl DisplayControl for FakeDisplays {
        fn list(&self) -> DisplayResult<Vec<Display>> {
            Ok(self.displays.lock().unwrap().clone())
        }

        fn set_enabled(&self, id: &str, enabled: bool) -> DisplayResult<()> {
            if self.fail_switch {
                return Err(DisplayError::new("backend said no"));
            }
            let mut displays = self.displays.lock().unwrap();
            let display = displays
                .iter_mut()
                .find(|d| d.id == id)
                .ok_or_else(|| DisplayError::new("unknown display"))?;
            display.enabled = enabled;
            if enabled {
                display.width = 1920;
                display.height = 1080;
            } else {
                display.width = 0;
                display.height = 0;
            }
            Ok(())
        }

        fn backend_name(&self) -> &'static str {
            "fake"
        }
    }

    struct FakeAutostart {
        enabled: Arc<Mutex<bool>>,
    }

    impl Autostart for FakeAutostart {
        fn enabled(&self) -> Result<bool, String> {
            Ok(*self.enabled.lock().unwrap())
        }

        fn set(&self, enabled: bool) -> Result<(), String> {
            *self.enabled.lock().unwrap() = enabled;
            Ok(())
        }
    }

    fn display(id: &str, name: &str, enabled: bool, primary: bool) -> Display {
        Display {
            id: id.to_string(),
            name: name.to_string(),
            enabled,
            primary,
            width: if enabled { 1920 } else { 0 },
            height: if enabled { 1080 } else { 0 },
            x: 0,
            y: 0,
            device_name: id.to_string(),
        }
    }

    struct Fixture {
        app: App,
        displays: Arc<Mutex<Vec<Display>>>,
        autostart: Arc<Mutex<bool>>,
        dir: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn fixture(config: &str, displays: Vec<Display>, fail_switch: bool) -> Fixture {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "qdm-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        if !config.is_empty() {
            std::fs::write(&path, config).unwrap();
        }

        let displays = Arc::new(Mutex::new(displays));
        let autostart = Arc::new(Mutex::new(false));
        let app = App::load(
            Box::new(FakeDisplays {
                displays: displays.clone(),
                fail_switch,
            }),
            Box::new(FakeAutostart {
                enabled: autostart.clone(),
            }),
            path,
        );
        Fixture {
            app,
            displays,
            autostart,
            dir,
        }
    }

    fn labels(app: &App) -> Vec<String> {
        app.ui_model()
            .items
            .iter()
            .filter(|i| !i.is_separator())
            .map(|i| i.label.clone())
            .collect()
    }

    #[test]
    fn creates_a_config_file_on_first_run() {
        let f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        assert!(f.app.config_path().exists());
        let config = std::fs::read_to_string(f.app.config_path()).unwrap();
        assert!(config.contains("[[display]]"));
        assert!(config.contains("match = \"Dell\""));
        assert_eq!(
            f.app.bindings().len(),
            3,
            "one display plus two global hotkeys"
        );
        assert!(f
            .app
            .bindings()
            .iter()
            .any(|b| b.command == Command::ToggleDisplay("2".into())));
    }

    #[test]
    fn menu_lists_displays_and_actions() {
        let f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell U2720Q", true, false),
                display("3", "Dell U2720Q", false, false),
            ],
            false,
        );
        let model = f.app.ui_model();
        assert!(
            model.tooltip.contains("2 of 3 displays on"),
            "{}",
            model.tooltip
        );
        assert!(model.externals_off);
        let labels = labels(&f.app);
        assert!(
            labels.iter().any(|l| l.contains("Dell U2720Q (2)")),
            "duplicate names are numbered: {labels:?}"
        );
        assert!(labels
            .iter()
            .any(|l| l.contains("Built-in") && l.contains("primary")));
        assert!(labels.iter().any(|l| l == "Turn Off Other Displays"));
        assert!(labels.iter().any(|l| l == "Reload Configuration"));
        assert!(labels.iter().any(|l| l == "Edit Configuration"));
        assert!(labels.iter().any(|l| l == "Open Configuration Folder"));
        assert!(labels.iter().any(|l| l == "Quit"));
    }

    #[test]
    fn primary_display_cannot_be_switched_off() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        let notice = f.app.execute(&Command::ToggleDisplay("1".into())).unwrap();
        assert!(notice.error);
        assert!(notice.text.contains("primary"), "{}", notice.text);
        assert!(f.displays.lock().unwrap()[0].enabled);
    }

    #[test]
    fn toggling_an_external_display_updates_the_backend() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        let notice = f.app.execute(&Command::ToggleDisplay("2".into())).unwrap();
        assert!(!notice.error);
        assert!(!f.displays.lock().unwrap()[1].enabled);
        assert!(f.app.ui_model().externals_off);

        f.app.execute(&Command::ToggleDisplay("2".into()));
        assert!(f.displays.lock().unwrap()[1].enabled);
        assert!(!f.app.ui_model().externals_off);
    }

    #[test]
    fn last_display_cannot_be_switched_off() {
        let mut f = fixture("", vec![display("1", "Built-in", true, true)], false);
        let notice = f.app.execute(&Command::TurnOffOthers).unwrap();
        assert!(notice.text.contains("No other displays"), "{}", notice.text);
        assert!(f
            .app
            .ui_model()
            .items
            .iter()
            .any(|i| i.label == "Turn Off Other Displays" && !i.enabled));
    }

    #[test]
    fn turn_off_others_keeps_the_primary_but_refuses_to_leave_nothing_on() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        f.app.execute(&Command::TurnOffOthers);
        let displays = f.displays.lock().unwrap();
        assert!(displays[0].enabled, "primary stays on");
        assert!(!displays[1].enabled);
        drop(displays);

        // Primary switched off behind our back: refuse to also turn off the last screen.
        {
            let mut displays = f.displays.lock().unwrap();
            displays[0].enabled = false;
            displays[1].enabled = true;
        }
        f.app.refresh();
        let notice = f.app.execute(&Command::TurnOffOthers).unwrap();
        assert!(notice.error);
        assert!(
            f.displays.lock().unwrap()[1].enabled,
            "the last screen stays on"
        );
    }

    #[test]
    fn turn_on_all_switches_everything_back_on() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", false, false),
                display("3", "LG", false, false),
            ],
            false,
        );
        let notice = f.app.execute(&Command::TurnOnAll).unwrap();
        assert!(!notice.error);
        assert!(f.displays.lock().unwrap().iter().all(|d| d.enabled));
    }

    #[test]
    fn reports_backend_failures() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            true,
        );
        let notice = f.app.execute(&Command::ToggleDisplay("2".into())).unwrap();
        assert!(notice.error);
        assert!(notice.text.contains("backend said no"), "{}", notice.text);
    }

    #[test]
    fn hotkeys_are_matched_by_substring_and_unmatched_rules_are_unbound() {
        let config = r#"
            [[display]]
            match = "dell"
            hotkey = "Ctrl+Alt+7"

            [[display]]
            match = "Projector"
            hotkey = "Ctrl+Alt+8"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "DELL U2720Q", true, false),
            ],
            false,
        );
        let bindings = f.app.bindings();
        assert!(bindings
            .iter()
            .any(|b| b.command == Command::ToggleDisplay("2".into())
                && b.hotkey.to_string() == "Ctrl+Alt+7"));
        assert!(
            !bindings
                .iter()
                .any(|b| matches!(b.command, Command::ToggleDisplay(ref id) if id == "1")),
            "the primary display never gets a hotkey"
        );
    }

    #[test]
    fn missing_hotkeys_get_the_next_free_combination() {
        let config = r#"
            [[display]]
            match = "Dell"
            hotkey = "Ctrl+Alt+2"

            [[display]]
            match = "LG"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
                display("3", "LG", true, false),
            ],
            false,
        );
        let lg = f
            .app
            .bindings()
            .iter()
            .find(|b| b.command == Command::ToggleDisplay("3".into()))
            .expect("LG binding");
        assert_eq!(lg.hotkey.to_string(), "Ctrl+Alt+1", "first free slot");
    }

    #[test]
    fn duplicate_hotkeys_are_reported_and_only_bound_once() {
        let config = r#"
            [hotkeys]
            turn_off_others = "Ctrl+Alt+1"

            [[display]]
            match = "Dell"
            hotkey = "Ctrl+Alt+1"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        assert_eq!(f.app.bindings().len(), 1);
        assert!(
            f.app.problems().iter().any(|p| p.contains("already bound")),
            "{:?}",
            f.app.problems()
        );
    }

    #[test]
    fn invalid_hotkeys_are_reported_without_breaking_the_rest() {
        let config = r#"
            [[display]]
            match = "Dell"
            hotkey = "Ctrl+Alt+Nope"

            [[display]]
            match = "LG"
            hotkey = "Ctrl+Alt+4"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
                display("3", "LG", true, false),
            ],
            false,
        );
        assert!(
            f.app
                .problems()
                .iter()
                .any(|p| p.contains("not a supported key")),
            "{:?}",
            f.app.problems()
        );
        assert!(f
            .app
            .bindings()
            .iter()
            .any(|b| b.command == Command::ToggleDisplay("3".into())));
    }

    #[test]
    fn invalid_config_is_not_overwritten() {
        let f = fixture(
            "this is not toml",
            vec![display("1", "Built-in", true, true)],
            false,
        );
        assert_eq!(
            std::fs::read_to_string(f.app.config_path()).unwrap(),
            "this is not toml"
        );
        assert!(
            f.app
                .problems()
                .iter()
                .any(|p| p.contains("could not be parsed")),
            "{:?}",
            f.app.problems()
        );
    }

    #[test]
    fn autostart_toggle_is_reflected_in_the_menu() {
        let mut f = fixture("", vec![display("1", "Built-in", true, true)], false);
        assert!(!f.app.autostart_enabled());
        let notice = f.app.execute(&Command::ToggleAutostart).unwrap();
        assert!(!notice.error);
        assert!(*f.autostart.lock().unwrap());
        assert!(f
            .app
            .ui_model()
            .items
            .iter()
            .any(|i| i.label == "Start at Login" && i.checked));
    }

    #[test]
    fn custom_labels_replace_the_detected_name() {
        let config = r#"
            [[display]]
            match = "Dell"
            label = "Desk monitor"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "DELL U2720Q", true, false),
            ],
            false,
        );
        assert!(labels(&f.app).iter().any(|l| l.starts_with("Desk monitor")));
    }

    #[test]
    fn reload_picks_up_edits_and_keeps_the_old_config_when_broken() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        std::fs::write(f.app.config_path(), "[general]\nnotify = false\n").unwrap();
        let notice = f.app.execute(&Command::ReloadConfig).unwrap();
        assert!(!notice.error, "{}", notice.text);
        assert!(!f.app.notify_enabled());

        std::fs::write(f.app.config_path(), "not toml at all").unwrap();
        let notice = f.app.execute(&Command::ReloadConfig).unwrap();
        assert!(notice.error);
        assert!(
            !f.app.notify_enabled(),
            "previous settings survive a broken reload"
        );
    }

    #[test]
    fn display_events_are_picked_up_by_refresh() {
        let mut f = fixture("", vec![display("1", "Built-in", true, true)], false);
        assert!(!f.app.refresh());
        f.displays
            .lock()
            .unwrap()
            .push(display("2", "Dell", true, false));
        assert!(f.app.refresh());
        assert_eq!(f.app.displays().len(), 2);
    }
}
```

</details>

<details>
<summary><code>src/display/mod.rs</code> &mdash; 187 lines</summary>

```rust
//! Monitor discovery and switching, behind a small cross-platform trait.

use std::fmt;

#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod linux;

/// EDID parsing, used to turn "DP-1" into a monitor name on Linux.
pub mod edid;

/// A monitor as reported by the operating system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// Stable identifier, suitable for storing in the configuration file.
    ///
    /// * Windows: the monitor device interface path (`\\?\DISPLAY#...`), which survives
    ///   reboots and re-plugging as long as the monitor stays on the same port.
    /// * Linux: the RandR/Wayland connector name (`DP-1`, `HDMI-A-2`, ...).
    pub id: String,
    /// Friendly name shown in the tray menu.
    pub name: String,
    /// True when this display currently has a desktop on it.
    pub enabled: bool,
    /// True for the primary display. The utility never switches the primary off.
    pub primary: bool,
    /// Current width in pixels (0 when the display is off).
    pub width: u32,
    /// Current height in pixels (0 when the display is off).
    pub height: u32,
    /// Horizontal position of the top-left corner in the virtual desktop.
    pub x: i32,
    /// Vertical position of the top-left corner in the virtual desktop.
    pub y: i32,
    /// Backend specific name used when switching this display.
    pub device_name: String,
}

impl Display {
    /// `2560x1440` when the display is on, `None` otherwise.
    pub fn resolution(&self) -> Option<String> {
        if self.enabled && self.width > 0 && self.height > 0 {
            Some(format!("{}x{}", self.width, self.height))
        } else {
            None
        }
    }

    /// One-line human readable description, used by `--list`.
    pub fn describe(&self) -> String {
        let mut parts = vec![if self.enabled {
            "on".to_string()
        } else {
            "off".to_string()
        }];
        if self.primary {
            parts.push("primary".to_string());
        }
        match self.resolution() {
            Some(res) => parts.push(format!("{res} at {}+{}", self.x, self.y)),
            None => parts.push("no mode".to_string()),
        }
        parts.join(", ")
    }
}

/// Something the display backend could not do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayError(pub String);

impl DisplayError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for DisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DisplayError {}

pub type Result<T> = std::result::Result<T, DisplayError>;

/// The OS specific half of the utility.
///
/// Implementations must be safe to call from any thread and cheap enough to poll a few
/// times per minute (`list` is called on every menu update).
pub trait DisplayControl: Send + Sync {
    /// Enumerate connected monitors, including switched-off ones.
    fn list(&self) -> Result<Vec<Display>>;

    /// Switch one monitor on or off.
    fn set_enabled(&self, id: &str, enabled: bool) -> Result<()>;

    /// Short name of the underlying mechanism, shown in logs and `--list`.
    fn backend_name(&self) -> &'static str;
}

/// Create the backend for the current operating system.
#[cfg(windows)]
pub fn backend() -> Box<dyn DisplayControl> {
    Box::new(windows::WindowsDisplays::new())
}

/// Create the backend for the current operating system.
#[cfg(target_os = "linux")]
pub fn backend() -> Box<dyn DisplayControl> {
    Box::new(linux::LinuxDisplays::new())
}

/// Does this display match the given [`crate::config::DisplayRule`] matcher?
///
/// An exact id or name wins; otherwise a case-insensitive substring is accepted so that
/// `match = "dell"` finds `DELL U2720Q`.
pub fn matches(display: &Display, matcher: &str) -> bool {
    let needle = matcher.trim();
    if needle.is_empty() {
        return false;
    }
    if display.id == needle || display.name.eq_ignore_ascii_case(needle) {
        return true;
    }
    let needle_lower = needle.to_ascii_lowercase();
    display.id.to_ascii_lowercase().contains(&needle_lower)
        || display.name.to_ascii_lowercase().contains(&needle_lower)
}

/// Find a display by exact id, exact name, or case-insensitive substring.
///
/// This is the matching rule used both by the configuration file and the CLI.
pub fn find<'a>(displays: &'a [Display], matcher: &str) -> Option<&'a Display> {
    let needle = matcher.trim();
    if needle.is_empty() {
        return None;
    }
    displays
        .iter()
        .find(|display| display.id == needle || display.name.eq_ignore_ascii_case(needle))
        .or_else(|| displays.iter().find(|display| matches(display, needle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(id: &str, name: &str, enabled: bool, primary: bool) -> Display {
        Display {
            id: id.to_string(),
            name: name.to_string(),
            enabled,
            primary,
            width: if enabled { 1920 } else { 0 },
            height: if enabled { 1080 } else { 0 },
            x: 0,
            y: 0,
            device_name: id.to_string(),
        }
    }

    #[test]
    fn finds_exact_ids_before_substrings() {
        let displays = vec![
            display("DP-1", "Dell U2720Q", true, false),
            display("DP-2", "Dell U2720Q", false, false),
            display("eDP-1", "BOE Panel", true, true),
        ];
        assert_eq!(find(&displays, "DP-2").unwrap().id, "DP-2");
        assert_eq!(find(&displays, "dell u2720q").unwrap().id, "DP-1");
        assert_eq!(find(&displays, "panel").unwrap().id, "eDP-1");
        assert!(find(&displays, "projector").is_none());
        assert!(find(&displays, "   ").is_none());
    }

    #[test]
    fn resolution_is_only_reported_for_enabled_displays() {
        assert_eq!(
            display("x", "y", true, false).resolution().as_deref(),
            Some("1920x1080")
        );
        assert_eq!(display("x", "y", false, false).resolution(), None);
    }
}
```

</details>

<details>
<summary><code>src/display/edid.rs</code> &mdash; 93 lines</summary>

```rust
//! Reading monitor names out of an EDID block.
//!
//! Linux exposes the raw EDID of every connected monitor in
//! `/sys/class/drm/*/edid`, which is where the friendly name comes from. (Windows gets
//! the same information through the CCD API instead.)

/// The `0xFC` descriptor holds the monitor name, e.g. `DELL U2720Q`.
pub fn monitor_name(edid: &[u8]) -> Option<String> {
    for offset in [54usize, 72, 90, 108] {
        let descriptor = edid.get(offset..offset + 18)?;
        if descriptor[0..3] != [0, 0, 0] || descriptor[3] != 0xFC {
            continue;
        }
        let text: String = descriptor[5..18]
            .iter()
            .take_while(|byte| **byte != 0x0A && **byte != 0)
            .map(|byte| *byte as char)
            .collect();
        let text = text.trim().to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

/// `AOC 3202` from the manufacturer id and product code, when there is no name descriptor.
pub fn manufacturer_model(edid: &[u8]) -> Option<String> {
    let manufacturer = u16::from_be_bytes([*edid.get(8)?, *edid.get(9)?]);
    let letters = [
        (manufacturer >> 10) & 0x1F,
        (manufacturer >> 5) & 0x1F,
        manufacturer & 0x1F,
    ];
    if letters.iter().any(|value| !(1..=26).contains(value)) {
        return None;
    }
    let brand: String = letters
        .iter()
        .map(|value| (b'A' + (*value as u8) - 1) as char)
        .collect();
    let product = u16::from_le_bytes([*edid.get(10)?, *edid.get(11)?]);
    Some(format!("{brand} {product:04X}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edid_with_name(name: &str) -> Vec<u8> {
        let mut edid = vec![0u8; 128];
        edid[8] = 0x04;
        edid[9] = 0x69;
        let mut descriptor = [0u8; 18];
        descriptor[3] = 0xFC;
        let bytes = name.as_bytes();
        let length = bytes.len().min(13);
        descriptor[5..5 + length].copy_from_slice(&bytes[..length]);
        descriptor[5 + length] = 0x0A;
        edid[54..72].copy_from_slice(&descriptor);
        edid
    }

    #[test]
    fn reads_the_monitor_name_descriptor() {
        assert_eq!(
            monitor_name(&edid_with_name("DELL U2720Q")).as_deref(),
            Some("DELL U2720Q")
        );
        assert_eq!(
            monitor_name(&edid_with_name("L27q-4A")).as_deref(),
            Some("L27q-4A")
        );
    }

    #[test]
    fn falls_back_to_manufacturer_and_product_code() {
        let mut edid = vec![0u8; 128];
        edid[8] = 0x04;
        edid[9] = 0x69;
        edid[10] = 0x02;
        edid[11] = 0x32;
        assert_eq!(manufacturer_model(&edid).as_deref(), Some("ACI 3202"));
        assert_eq!(monitor_name(&edid), None);
    }

    #[test]
    fn ignores_short_or_blank_blocks() {
        assert_eq!(monitor_name(&[0u8; 20]), None);
        assert_eq!(monitor_name(&edid_with_name("   ")), None);
        assert_eq!(manufacturer_model(&[0u8; 4]), None);
    }
}
```

</details>

<details>
<summary><code>src/display/windows.rs</code> &mdash; 986 lines</summary>

```rust
//! Windows monitor control.
//!
//! The display list comes straight from the Windows display manager (the CCD API,
//! `QueryDisplayConfig`). That is the authoritative view of the desktop: every attached
//! monitor appears, whether it is currently switched on or not, with its EDID name,
//! desktop rectangle and rotation.
//!
//! Switching is target based as well:
//!
//! * switching off removes the monitor's path from the supplied configuration
//!   (`SetDisplayConfig`), with a GDI fallback for reluctant drivers;
//! * before that, the exact source/target mode is stored, so switching on replays the
//!   same mode, rotation and position for that specific monitor.
//!
//! Nothing identifies a monitor by its transient `\\.\DISPLAYn` name when switching back
//! on: Windows reassigns those names as the topology changes, and replaying a mode on a
//! reused name can put the wrong mode on the wrong monitor.

use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::core::PCWSTR;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, QueryDisplayConfig, SetDisplayConfig, DISPLAYCONFIG_2DREGION,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_PIXELFORMAT, DISPLAYCONFIG_RATIONAL, DISPLAYCONFIG_ROTATION,
    DISPLAYCONFIG_SCALING, DISPLAYCONFIG_SCANLINE_ORDERING, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_SOURCE_MODE, DISPLAYCONFIG_TARGET_DEVICE_NAME, DISPLAYCONFIG_TARGET_MODE,
    DISPLAYCONFIG_VIDEO_SIGNAL_INFO, QDC_ALL_PATHS, SDC_ALLOW_CHANGES, SDC_APPLY,
    SDC_SAVE_TO_DATABASE, SDC_USE_SUPPLIED_DISPLAY_CONFIG,
};
use windows::Win32::Foundation::POINTL;
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, CDS_NORESET, CDS_TYPE, CDS_UPDATEREGISTRY, DEVMODEW, DM_PELSHEIGHT,
    DM_PELSWIDTH, DM_POSITION,
};

use super::{Display, DisplayControl, DisplayError, Result};

const DISP_CHANGE_SUCCESSFUL: i32 = 0;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
/// `DISPLAYCONFIG_PATH_ACTIVE`
const PATH_ACTIVE: u32 = 0x1;
/// `DISPLAYCONFIG_PATH_MODE_IDX_INVALID`
const MODE_IDX_INVALID: u32 = 0xFFFF_FFFF;
/// How long Windows gets to make a display change visible.
const CHANGE_TIMEOUT: Duration = Duration::from_secs(3);

pub struct WindowsDisplays {
    /// The exact mode a monitor was using when it was last switched off.
    saved: Mutex<HashMap<String, SavedMode>>,
}

/// One physical monitor, as reported by the Windows display manager.
#[derive(Debug, Clone)]
struct CcdTarget {
    key: TargetKey,
    /// Monitor interface path; stable and unique, used as [`Display::id`].
    id: String,
    name: String,
    available: bool,
    active: bool,
    /// GDI device name of the active source (e.g. `\\.\DISPLAY2`), empty while off.
    source: String,
    /// Visible desktop rectangle (rotation already applied).
    width: u32,
    height: u32,
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TargetKey {
    adapter_low: u32,
    adapter_high: i32,
    id: u32,
}

impl CcdTarget {
    /// The primary display is the one whose desktop rectangle starts at (0, 0).
    fn is_primary(&self) -> bool {
        self.active && self.x == 0 && self.y == 0
    }
}

/// The exact mode and desktop position a monitor had when it was last switched off.
///
/// The first group of fields is the CCD mode (source desktop rectangle and target signal).
/// The last group only exists in state files written before the CCD switch and is used to
/// migrate them: such an entry has no signal information (`active_cx == 0`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedMode {
    id: String,
    #[serde(default)]
    name: String,
    /// Desktop rectangle (source mode).
    #[serde(default)]
    source_width: u32,
    #[serde(default)]
    source_height: u32,
    #[serde(default)]
    pixel_format: i32,
    /// Path settings.
    #[serde(default)]
    rotation: i32,
    #[serde(default)]
    scaling: i32,
    /// Signal (target mode).
    #[serde(default)]
    pixel_rate: u64,
    #[serde(default)]
    hsync_num: u32,
    #[serde(default)]
    hsync_den: u32,
    #[serde(default)]
    vsync_num: u32,
    #[serde(default)]
    vsync_den: u32,
    #[serde(default)]
    active_cx: u32,
    #[serde(default)]
    active_cy: u32,
    #[serde(default)]
    total_cx: u32,
    #[serde(default)]
    total_cy: u32,
    #[serde(default)]
    video_standard: u32,
    #[serde(default)]
    scanline: i32,
    /// Legacy fields from the GDI-based versions.
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    orientation: u32,
    #[serde(default)]
    device: String,
}

impl SavedMode {
    fn is_legacy(&self) -> bool {
        self.active_cx == 0 || self.source_width == 0
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SavedModesFile {
    #[serde(default, rename = "display", alias = "displays")]
    displays: Vec<SavedMode>,
}

impl WindowsDisplays {
    pub fn new() -> Self {
        Self {
            saved: Mutex::new(load_saved_modes()),
        }
    }

    fn saved_mode(&self, id: &str, name: &str) -> Option<SavedMode> {
        let map = self.saved.lock().ok()?;
        if let Some(mode) = map.get(id) {
            return Some(mode.clone());
        }
        // Migrate entries written by older versions, which used different ids.
        let mut matches = map
            .values()
            .filter(|mode| mode.name.eq_ignore_ascii_case(name));
        let first = matches.next()?;
        if matches.next().is_none() {
            Some(first.clone())
        } else {
            None
        }
    }

    fn remember_mode(&self, saved: SavedMode) {
        if let Ok(mut map) = self.saved.lock() {
            // Keep one entry per monitor name: drop the migrated/older id variant.
            map.retain(|existing_id, existing| {
                existing_id == &saved.id || !existing.name.eq_ignore_ascii_case(&saved.name)
            });
            map.insert(saved.id.clone(), saved);
            persist_saved_modes(&map);
        }
    }

    /// Every attached monitor, as the Windows display manager sees it.
    fn snapshot(&self) -> Result<Vec<CcdTarget>> {
        let (paths, modes) = query_all_paths()?;
        let mut targets: Vec<CcdTarget> = Vec::new();

        for path in &paths {
            let name = target_name(path);
            if name.trim().is_empty() {
                continue; // pseudo targets such as "WinDisc"
            }
            let key = TargetKey {
                adapter_low: path.targetInfo.adapterId.LowPart,
                adapter_high: path.targetInfo.adapterId.HighPart,
                id: path.targetInfo.id,
            };
            let index = match targets.iter().position(|entry| entry.key == key) {
                Some(index) => index,
                None => {
                    targets.push(CcdTarget {
                        key,
                        id: target_path(path),
                        name: name.trim().to_string(),
                        available: false,
                        active: false,
                        source: String::new(),
                        width: 0,
                        height: 0,
                        x: 0,
                        y: 0,
                    });
                    targets.len() - 1
                }
            };
            let target = &mut targets[index];
            target.available |= path.targetInfo.targetAvailable.as_bool();

            if path.flags & PATH_ACTIVE == 0 {
                continue;
            }
            target.active = true;
            let source = source_name(path);
            if !source.is_empty() {
                target.source = source;
            }
            if let Some((width, height, x, y)) = source_geometry(path, &modes) {
                // Source modes are pre-rotation; the desktop rectangle is what the user sees.
                let rotated = matches!(path.targetInfo.rotation.0, 2 | 4);
                target.width = if rotated { height } else { width };
                target.height = if rotated { width } else { height };
                target.x = x;
                target.y = y;
            }
        }

        targets.retain(|target| target.available);
        targets.sort_by_key(|target| (!target.is_primary(), target.x, target.y));
        Ok(targets)
    }

    fn target(&self, id: &str) -> Option<CcdTarget> {
        self.snapshot()
            .ok()?
            .into_iter()
            .find(|target| target.id == id)
    }

    fn is_on(&self, id: &str) -> bool {
        self.snapshot()
            .map(|targets| {
                targets
                    .iter()
                    .any(|target| target.id == id && target.active)
            })
            .unwrap_or(false)
    }

    fn wait_for_state(&self, id: &str, enabled: bool) -> bool {
        let deadline = Instant::now() + CHANGE_TIMEOUT;
        loop {
            if self.is_on(id) == enabled {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            sleep(Duration::from_millis(120));
        }
    }

    /// Read the active mode of a monitor from the display manager.
    fn capture_mode(&self, id: &str, name: &str) -> Option<SavedMode> {
        let (paths, modes) = query_all_paths().ok()?;
        let path = paths
            .iter()
            .find(|path| path.flags & PATH_ACTIVE != 0 && target_path(path) == id)?;
        let source = source_mode(path, &modes)?;
        let signal = target_mode(path, &modes)?;

        Some(SavedMode {
            id: id.to_string(),
            name: name.to_string(),
            source_width: source.width,
            source_height: source.height,
            pixel_format: source.pixelFormat.0,
            rotation: path.targetInfo.rotation.0,
            scaling: path.targetInfo.scaling.0,
            pixel_rate: signal.pixelRate,
            hsync_num: signal.hSyncFreq.Numerator,
            hsync_den: signal.hSyncFreq.Denominator,
            vsync_num: signal.vSyncFreq.Numerator,
            vsync_den: signal.vSyncFreq.Denominator,
            active_cx: signal.activeSize.cx,
            active_cy: signal.activeSize.cy,
            total_cx: signal.totalSize.cx,
            total_cy: signal.totalSize.cy,
            video_standard: unsafe { signal.Anonymous.videoStandard },
            scanline: signal.scanLineOrdering.0,
            width: source.width,
            height: source.height,
            x: source.position.x,
            y: source.position.y,
            orientation: 0,
            device: String::new(),
        })
    }

    /// Detach a monitor by removing its path from the supplied configuration.
    fn disable_ccd(&self, id: &str) -> Result<()> {
        let (paths, modes) = query_all_paths()?;
        let mut supplied: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut active_source = String::new();
        let mut found = false;

        for path in &paths {
            if path.flags & PATH_ACTIVE == 0 {
                continue;
            }
            if target_path(path) == id {
                found = true;
                active_source = source_name(path);
                continue;
            }
            supplied.push(*path);
        }
        if !found {
            return Ok(()); // already off
        }

        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_APPLY | SDC_SAVE_TO_DATABASE,
            )
        };
        if status == 0 && self.wait_for_state(id, false) {
            return Ok(());
        }

        // Fallback for drivers that insist on the legacy detach: the monitor is active,
        // so its source name is unambiguous right now.
        log::debug!("SetDisplayConfig could not disable the display (error {status}); using GDI");
        self.disable_gdi(&active_source)
    }

    fn disable_gdi(&self, source: &str) -> Result<()> {
        if source.is_empty() {
            return Err(DisplayError::new("could not determine the display device"));
        }
        let name = wide(source);
        let mut mode: DEVMODEW = unsafe { zeroed() };
        mode.dmSize = size_of::<DEVMODEW>() as u16;
        mode.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT;
        mode.dmPelsWidth = 0;
        mode.dmPelsHeight = 0;
        let status = unsafe {
            ChangeDisplaySettingsExW(
                PCWSTR(name.as_ptr()),
                Some(&mode),
                None,
                CDS_UPDATEREGISTRY | CDS_NORESET,
                None,
            )
        }
        .0;
        if status != DISP_CHANGE_SUCCESSFUL {
            return Err(DisplayError::new(format!(
                "Windows refused to switch the display off ({})",
                describe(status)
            )));
        }
        apply()
    }

    /// Switch a monitor on by replaying its saved CCD mode for that specific target.
    fn enable_ccd_exact(&self, id: &str, saved: &SavedMode) -> Result<()> {
        let (paths, mut modes) = query_all_paths()?;
        let mut supplied: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut active_sources: Vec<(u32, i32, u32)> = Vec::new();
        let mut candidate: Option<DISPLAYCONFIG_PATH_INFO> = None;

        for path in &paths {
            let source_key = (
                path.sourceInfo.adapterId.LowPart,
                path.sourceInfo.adapterId.HighPart,
                path.sourceInfo.id,
            );
            if path.flags & PATH_ACTIVE != 0 {
                supplied.push(*path);
                active_sources.push(source_key);
                continue;
            }
            if target_path(path) == id && path.targetInfo.targetAvailable.as_bool() {
                candidate = choose_candidate(candidate, *path, &active_sources);
            }
        }
        let Some(mut chosen) = candidate else {
            return Err(DisplayError::new(
                "the display manager does not offer a free source for this monitor",
            ));
        };

        // Source (desktop) mode.
        let mut source_entry: DISPLAYCONFIG_MODE_INFO = unsafe { zeroed() };
        source_entry.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
        source_entry.id = chosen.sourceInfo.id;
        source_entry.adapterId = chosen.sourceInfo.adapterId;
        source_entry.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE {
            width: saved.source_width,
            height: saved.source_height,
            pixelFormat: DISPLAYCONFIG_PIXELFORMAT(saved.pixel_format),
            position: POINTL {
                x: saved.x,
                y: saved.y,
            },
        };
        modes.push(source_entry);
        let source_index = (modes.len() - 1) as u32;

        // Target (signal) mode.
        let mut target_entry: DISPLAYCONFIG_MODE_INFO = unsafe { zeroed() };
        target_entry.infoType =
            windows::Win32::Devices::Display::DISPLAYCONFIG_MODE_INFO_TYPE_TARGET;
        target_entry.id = chosen.targetInfo.id;
        target_entry.adapterId = chosen.targetInfo.adapterId;
        let mut signal: DISPLAYCONFIG_VIDEO_SIGNAL_INFO = unsafe { zeroed() };
        signal.pixelRate = saved.pixel_rate;
        signal.hSyncFreq = DISPLAYCONFIG_RATIONAL {
            Numerator: saved.hsync_num,
            Denominator: saved.hsync_den,
        };
        signal.vSyncFreq = DISPLAYCONFIG_RATIONAL {
            Numerator: saved.vsync_num,
            Denominator: saved.vsync_den,
        };
        signal.activeSize = DISPLAYCONFIG_2DREGION {
            cx: saved.active_cx,
            cy: saved.active_cy,
        };
        signal.totalSize = DISPLAYCONFIG_2DREGION {
            cx: saved.total_cx,
            cy: saved.total_cy,
        };
        signal.Anonymous.videoStandard = saved.video_standard;
        signal.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING(saved.scanline);
        target_entry.Anonymous.targetMode = DISPLAYCONFIG_TARGET_MODE {
            targetVideoSignalInfo: signal,
        };
        modes.push(target_entry);
        let target_index = (modes.len() - 1) as u32;

        chosen.flags |= PATH_ACTIVE;
        chosen.sourceInfo.Anonymous.modeInfoIdx = source_index;
        chosen.targetInfo.Anonymous.modeInfoIdx = target_index;
        if saved.rotation != 0 {
            chosen.targetInfo.rotation = DISPLAYCONFIG_ROTATION(saved.rotation);
        }
        if saved.scaling != 0 {
            chosen.targetInfo.scaling = DISPLAYCONFIG_SCALING(saved.scaling);
        }
        supplied.push(chosen);

        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_APPLY
                    | SDC_SAVE_TO_DATABASE,
            )
        };
        if status != 0 {
            return Err(DisplayError::new(format!(
                "the display manager could not restore the saved mode (error {status})"
            )));
        }
        Ok(())
    }

    /// Switch a monitor on and let Windows pick a preferred mode.
    fn enable_ccd_preferred(&self, id: &str) -> Result<()> {
        let (paths, modes) = query_all_paths()?;
        let mut supplied: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut active_sources: Vec<(u32, i32, u32)> = Vec::new();
        let mut candidate: Option<DISPLAYCONFIG_PATH_INFO> = None;

        for path in &paths {
            let source_key = (
                path.sourceInfo.adapterId.LowPart,
                path.sourceInfo.adapterId.HighPart,
                path.sourceInfo.id,
            );
            if path.flags & PATH_ACTIVE != 0 {
                supplied.push(*path);
                active_sources.push(source_key);
                continue;
            }
            if target_path(path) == id && path.targetInfo.targetAvailable.as_bool() {
                candidate = choose_candidate(candidate, *path, &active_sources);
            }
        }

        let Some(mut chosen) = candidate else {
            return Err(DisplayError::new(
                "the display manager does not offer a free source for this monitor",
            ));
        };
        chosen.flags |= PATH_ACTIVE;
        chosen.sourceInfo.Anonymous.modeInfoIdx = MODE_IDX_INVALID;
        chosen.targetInfo.Anonymous.modeInfoIdx = MODE_IDX_INVALID;
        supplied.push(chosen);

        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_APPLY
                    | SDC_SAVE_TO_DATABASE,
            )
        };
        if status != 0 {
            return Err(DisplayError::new(format!(
                "the display manager could not switch the display on (error {status})"
            )));
        }
        Ok(())
    }

    /// After activating a monitor with a legacy state entry, restore its rotation and
    /// position. The signal mode is left at the driver preferred mode.
    fn apply_legacy_geometry(&self, id: &str, saved: &SavedMode) -> Result<()> {
        let (mut paths, mut modes) = query_all_paths()?;
        let Some(index) = paths
            .iter()
            .position(|path| path.flags & PATH_ACTIVE != 0 && target_path(path) == id)
        else {
            return Err(DisplayError::new("the display did not become active"));
        };

        let Some(source) = source_mode(&paths[index], &modes) else {
            return Err(DisplayError::new("the display has no source mode"));
        };
        let mut entry: DISPLAYCONFIG_MODE_INFO = unsafe { zeroed() };
        entry.infoType = DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE;
        entry.id = paths[index].sourceInfo.id;
        entry.adapterId = paths[index].sourceInfo.adapterId;
        entry.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE {
            width: source.width,
            height: source.height,
            pixelFormat: source.pixelFormat,
            position: POINTL {
                x: saved.x,
                y: saved.y,
            },
        };
        modes.push(entry);
        paths[index].sourceInfo.Anonymous.modeInfoIdx = (modes.len() - 1) as u32;
        paths[index].targetInfo.rotation =
            DISPLAYCONFIG_ROTATION(rotation_from_orientation(saved.orientation));

        let supplied: Vec<DISPLAYCONFIG_PATH_INFO> = paths
            .iter()
            .filter(|path| path.flags & PATH_ACTIVE != 0)
            .cloned()
            .collect();
        let status = unsafe {
            SetDisplayConfig(
                Some(&supplied),
                Some(&modes),
                SDC_USE_SUPPLIED_DISPLAY_CONFIG
                    | SDC_ALLOW_CHANGES
                    | SDC_APPLY
                    | SDC_SAVE_TO_DATABASE,
            )
        };
        if status != 0 {
            return Err(DisplayError::new(format!(
                "the display manager could not restore the position (error {status})"
            )));
        }
        Ok(())
    }
}

fn rotation_from_orientation(orientation: u32) -> i32 {
    match orientation {
        1 => 2, // 90°
        2 => 3, // 180°
        3 => 4, // 270°
        _ => 1, // identity
    }
}

fn choose_candidate(
    current: Option<DISPLAYCONFIG_PATH_INFO>,
    candidate: DISPLAYCONFIG_PATH_INFO,
    active_sources: &[(u32, i32, u32)],
) -> Option<DISPLAYCONFIG_PATH_INFO> {
    let key = (
        candidate.sourceInfo.adapterId.LowPart,
        candidate.sourceInfo.adapterId.HighPart,
        candidate.sourceInfo.id,
    );
    // Prefer a path whose source is not already driving another display.
    if !active_sources.contains(&key) {
        return Some(candidate);
    }
    current.or(Some(candidate))
}

/// Query the full display configuration (active and inactive paths).
fn query_all_paths() -> Result<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    let mut capacity = 32u32;
    for _ in 0..4 {
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); capacity as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); capacity as usize];
        let mut path_count = capacity;
        let mut mode_count = capacity;
        let status = unsafe {
            QueryDisplayConfig(
                QDC_ALL_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            )
        };
        if status.0 == 0 {
            paths.truncate(path_count as usize);
            modes.truncate(mode_count as usize);
            return Ok((paths, modes));
        }
        if status.0 != ERROR_INSUFFICIENT_BUFFER {
            return Err(DisplayError::new(format!(
                "the Windows display manager could not be queried (error {})",
                status.0
            )));
        }
        capacity *= 4;
    }
    Err(DisplayError::new(
        "the Windows display manager returned too many display paths",
    ))
}

fn target_name(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = unsafe { zeroed() };
    target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    target.header.adapterId = path.targetInfo.adapterId;
    target.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } != 0 {
        return String::new();
    }
    utf16(&target.monitorFriendlyDeviceName)
}

fn target_path(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut target: DISPLAYCONFIG_TARGET_DEVICE_NAME = unsafe { zeroed() };
    target.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
    target.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
    target.header.adapterId = path.targetInfo.adapterId;
    target.header.id = path.targetInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut target.header) } == 0 {
        let path = utf16(&target.monitorDevicePath);
        if !path.trim().is_empty() {
            return path.trim().to_string();
        }
    }
    format!(
        "display:{}-{}",
        path.targetInfo.adapterId.LowPart, path.targetInfo.id
    )
}

fn source_name(path: &DISPLAYCONFIG_PATH_INFO) -> String {
    let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = unsafe { zeroed() };
    source.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
    source.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
    source.header.adapterId = path.sourceInfo.adapterId;
    source.header.id = path.sourceInfo.id;
    if unsafe { DisplayConfigGetDeviceInfo(&mut source.header) } != 0 {
        return String::new();
    }
    utf16(&source.viewGdiDeviceName)
}

fn mode_index(raw: u32) -> Option<usize> {
    if raw == MODE_IDX_INVALID {
        return None;
    }
    // Virtual-mode aware indexes keep flags in the high bits; the index is in the low 16.
    Some((raw & 0xFFFF) as usize)
}

fn source_mode(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Option<DISPLAYCONFIG_SOURCE_MODE> {
    let index = mode_index(unsafe { path.sourceInfo.Anonymous.modeInfoIdx })?;
    let mode = modes.get(index)?;
    if mode.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
        return None;
    }
    Some(unsafe { mode.Anonymous.sourceMode })
}

fn target_mode(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Option<DISPLAYCONFIG_VIDEO_SIGNAL_INFO> {
    let index = mode_index(unsafe { path.targetInfo.Anonymous.modeInfoIdx })?;
    let mode = modes.get(index)?;
    if mode.infoType != windows::Win32::Devices::Display::DISPLAYCONFIG_MODE_INFO_TYPE_TARGET {
        return None;
    }
    Some(unsafe { mode.Anonymous.targetMode }.targetVideoSignalInfo)
}

/// Width, height and position of the desktop rectangle driven by this path.
fn source_geometry(
    path: &DISPLAYCONFIG_PATH_INFO,
    modes: &[DISPLAYCONFIG_MODE_INFO],
) -> Option<(u32, u32, i32, i32)> {
    let mode = source_mode(path, modes)?;
    Some((mode.width, mode.height, mode.position.x, mode.position.y))
}

fn apply() -> Result<()> {
    let status = unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) };
    if status.0 == DISP_CHANGE_SUCCESSFUL {
        Ok(())
    } else {
        Err(DisplayError::new(format!(
            "Windows could not apply the display change ({})",
            describe(status.0)
        )))
    }
}

fn describe(status: i32) -> String {
    let text = match status {
        1 => "the change will take effect after a restart",
        -1 => "general failure",
        -2 => "the graphics mode is not supported",
        -3 => "the display driver could not update the registry",
        -4 => "invalid flags",
        -5 => "invalid parameters",
        -6 => "the change is not compatible with a DualView configuration",
        -7 => "the requested mode is not available",
        _ => "unknown error",
    };
    format!("code {status}: {text}")
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn utf16(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn state_path() -> std::path::PathBuf {
    crate::paths::state_dir().join("display-modes.toml")
}

fn load_saved_modes() -> HashMap<String, SavedMode> {
    let path = state_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    match toml::from_str::<SavedModesFile>(&text) {
        Ok(file) => file
            .displays
            .into_iter()
            .map(|mode| (mode.id.clone(), mode))
            .collect(),
        Err(err) => {
            log::warn!("could not parse {}: {err}", path.display());
            HashMap::new()
        }
    }
}

fn persist_saved_modes(modes: &HashMap<String, SavedMode>) {
    let path = state_path();
    if let Some(parent) = path.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            log::warn!("could not create {}: {err}", parent.display());
            return;
        }
    }
    let file = SavedModesFile {
        displays: modes.values().cloned().collect(),
    };
    match toml::to_string(&file) {
        Ok(text) => {
            if let Err(err) = std::fs::write(&path, text) {
                log::warn!("could not write {}: {err}", path.display());
            }
        }
        Err(err) => log::warn!("could not serialise the saved display modes: {err}"),
    }
}

impl DisplayControl for WindowsDisplays {
    fn list(&self) -> Result<Vec<Display>> {
        Ok(self
            .snapshot()?
            .into_iter()
            .map(|target| {
                let saved_device = self
                    .saved_mode(&target.id, &target.name)
                    .map(|mode| mode.device)
                    .unwrap_or_default();
                Display {
                    id: target.id.clone(),
                    name: target.name.clone(),
                    enabled: target.active,
                    primary: target.is_primary(),
                    width: target.width,
                    height: target.height,
                    x: target.x,
                    y: target.y,
                    device_name: if target.active {
                        target.source.clone()
                    } else {
                        saved_device
                    },
                }
            })
            .collect())
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        let Some(target) = self.target(id) else {
            return Err(DisplayError::new("that display is no longer connected"));
        };
        if target.active == enabled {
            return Ok(());
        }
        if !enabled && target.is_primary() {
            return Err(DisplayError::new(
                "refusing to switch off the primary display",
            ));
        }

        if enabled {
            if let Some(saved) = self.saved_mode(id, &target.name) {
                if !saved.is_legacy() {
                    match self.enable_ccd_exact(id, &saved) {
                        Ok(()) if self.wait_for_state(id, true) => {
                            log::info!("{}: switched on at its saved mode", target.name);
                            return Ok(());
                        }
                        Ok(()) => {
                            log::warn!(
                                "{}: saved mode applied but display is not active",
                                target.name
                            )
                        }
                        Err(err) => log::warn!(
                            "{}: saved mode failed ({err}); using the preferred mode",
                            target.name
                        ),
                    }
                }
            }

            self.enable_ccd_preferred(id)?;
            if !self.wait_for_state(id, true) {
                return Err(DisplayError::new("Windows did not switch the display on"));
            }

            // Old state files have no signal mode; restore rotation/position at least.
            if let Some(saved) = self.saved_mode(id, &target.name) {
                if saved.is_legacy() {
                    if let Err(err) = self.apply_legacy_geometry(id, &saved) {
                        log::warn!(
                            "{}: could not restore the old position ({err})",
                            target.name
                        );
                    }
                }
            }
            Ok(())
        } else {
            if let Some(saved) = self.capture_mode(id, &target.name) {
                self.remember_mode(saved);
            }
            self.disable_ccd(id)?;
            if self.wait_for_state(id, false) {
                Ok(())
            } else {
                Err(DisplayError::new("Windows did not switch the display off"))
            }
        }
    }

    fn backend_name(&self) -> &'static str {
        "Windows display manager (CCD)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(x: i32, y: i32, active: bool) -> CcdTarget {
        CcdTarget {
            key: TargetKey {
                adapter_low: 0,
                adapter_high: 0,
                id: 1,
            },
            id: "display:0-1".to_string(),
            name: "Test".to_string(),
            available: true,
            active,
            source: String::new(),
            width: 2560,
            height: 1440,
            x,
            y,
        }
    }

    #[test]
    fn the_display_at_the_origin_is_primary() {
        assert!(target(0, 0, true).is_primary());
        assert!(!target(-1440, -701, true).is_primary());
        assert!(
            !target(0, 0, false).is_primary(),
            "an off target is not primary"
        );
    }

    #[test]
    fn legacy_orientations_map_to_ccd_rotations() {
        assert_eq!(rotation_from_orientation(0), 1);
        assert_eq!(rotation_from_orientation(1), 2);
        assert_eq!(rotation_from_orientation(2), 3);
        assert_eq!(rotation_from_orientation(3), 4);
        assert_eq!(rotation_from_orientation(99), 1);
    }

    #[test]
    fn legacy_entries_are_detected() {
        let legacy: SavedMode = toml::from_str(
            r#"
            id = "MONITOR\\OLD\\0001"
            width = 1440
            height = 2560
            x = -1440
            y = -701
            orientation = 1
            "#,
        )
        .unwrap();
        assert!(legacy.is_legacy());
        assert_eq!(legacy.width, 1440);
    }
}
```

</details>

<details>
<summary><code>src/display/linux.rs</code> &mdash; 453 lines</summary>

```rust
//! Linux monitor control.
//!
//! Everything goes through the tools the desktop already ships with, which keeps the
//! binary free of C dependencies and display-server specific libraries:
//!
//! | Session                | Tool            |
//! |------------------------|-----------------|
//! | X11 (and Xorg)         | `xrandr`        |
//! | wlroots Wayland        | `wlr-randr`     |
//! | KDE Plasma Wayland     | `kscreen-doctor`|
//!
//! GNOME Wayland has no command line way to switch outputs, so the backend reports a
//! clear error there instead of pretending.

use std::process::Command;

use super::edid;
use super::{Display, DisplayControl, DisplayError, Result};

pub struct LinuxDisplays {
    backend: Option<Backend>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Xrandr,
    WlrRandr,
    Kscreen,
}

impl LinuxDisplays {
    pub fn new() -> Self {
        Self {
            backend: detect_backend(),
        }
    }

    fn backend(&self) -> Result<Backend> {
        self.backend.ok_or_else(|| {
            DisplayError::new(
                "no supported display tool found — install `xrandr` (X11), `wlr-randr` (wlroots Wayland) \
                 or use KDE Plasma, whose `kscreen-doctor` is supported",
            )
        })
    }
}

fn detect_backend() -> Option<Backend> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false);
    if wayland {
        // Under XWayland `xrandr` only sees fake outputs, so it is deliberately ignored.
        if have("wlr-randr") {
            return Some(Backend::WlrRandr);
        }
        if have("kscreen-doctor") {
            return Some(Backend::Kscreen);
        }
        return None;
    }
    if have("xrandr") {
        return Some(Backend::Xrandr);
    }
    if have("wlr-randr") {
        return Some(Backend::WlrRandr);
    }
    if have("kscreen-doctor") {
        return Some(Backend::Kscreen);
    }
    None
}

fn have(program: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|directory| {
        let candidate = directory.join(program);
        candidate.is_file()
    })
}

fn run(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|err| DisplayError::new(format!("could not run {program}: {err}")))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(DisplayError::new(if stderr.is_empty() {
            format!("{program} exited with {}", output.status)
        } else {
            stderr
        }))
    }
}

/// Friendly name from the kernel's EDID copy, falling back to the connector name.
fn friendly_name(connector: &str) -> Option<String> {
    let entries = std::fs::read_dir("/sys/class/drm").ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !file_name.ends_with(&format!("-{connector}")) {
            continue;
        }
        let Ok(raw) = std::fs::read(path.join("edid")) else {
            continue;
        };
        if let Some(name) = edid::monitor_name(&raw).or_else(|| edid::manufacturer_model(&raw)) {
            return Some(name);
        }
    }
    None
}

fn display(
    id: &str,
    name: Option<String>,
    enabled: bool,
    primary: bool,
    geometry: (u32, u32, i32, i32),
) -> Display {
    let (width, height, x, y) = geometry;
    Display {
        id: id.to_string(),
        name: name.unwrap_or_else(|| id.to_string()),
        enabled,
        primary,
        width,
        height,
        x,
        y,
        device_name: id.to_string(),
    }
}

/// `1920x1080+1920+0` (xrandr geometry).
fn parse_geometry(text: &str) -> Option<(u32, u32, i32, i32)> {
    let (size, position) = text.split_once('+')?;
    let (width, height) = size.split_once('x')?;
    let (x, y) = position.split_once('+')?;
    Some((
        width.parse().ok()?,
        height.parse().ok()?,
        x.parse().ok()?,
        y.parse().ok()?,
    ))
}

fn list_xrandr() -> Result<Vec<Display>> {
    let output = run("xrandr", &["--query"])?;
    let mut displays = Vec::new();

    for line in output.lines() {
        if line.starts_with(char::is_whitespace) || line.trim().is_empty() {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let Some(name) = tokens.next() else { continue };
        let rest: Vec<&str> = tokens.collect();
        if !rest.contains(&"connected") {
            // Unplugged outputs are noise in the menu.
            continue;
        }
        let primary = rest.contains(&"primary");
        let geometry = rest.iter().find_map(|token| parse_geometry(token));
        let (enabled, width, height, x, y) = match geometry {
            Some((width, height, x, y)) => (true, width, height, x, y),
            None => (false, 0, 0, 0, 0),
        };
        displays.push(display(
            name,
            friendly_name(name),
            enabled,
            primary,
            (width, height, x, y),
        ));
    }

    Ok(displays)
}

fn list_wlr_randr() -> Result<Vec<Display>> {
    let output = run("wlr-randr", &[])?;
    let mut displays = Vec::new();

    #[derive(Default)]
    struct Block {
        name: String,
        enabled: bool,
        model: Option<String>,
        width: u32,
        height: u32,
        x: i32,
        y: i32,
    }

    let mut current: Option<Block> = None;
    let finish = |block: Option<Block>, into: &mut Vec<Display>| {
        if let Some(block) = block {
            let name = friendly_name(&block.name).or(block.model);
            into.push(display(
                &block.name,
                name,
                block.enabled,
                false,
                (block.width, block.height, block.x, block.y),
            ));
        }
    };

    for line in output.lines() {
        if !line.starts_with(' ') && !line.trim().is_empty() {
            finish(current.take(), &mut displays);
            let name = line
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string();
            current = Some(Block {
                name,
                ..Default::default()
            });
            continue;
        }
        let Some(block) = current.as_mut() else {
            continue;
        };
        let trimmed = line.trim();
        if let Some(value) = trimmed.strip_prefix("Enabled:") {
            block.enabled = value.trim().eq_ignore_ascii_case("yes");
        } else if let Some(value) = trimmed.strip_prefix("Model:") {
            let value = value.trim();
            if !value.is_empty() {
                block.model = Some(value.to_string());
            }
        } else if let Some(value) = trimmed.strip_prefix("Position:") {
            if let Some((x, y)) = value.trim().split_once(',') {
                block.x = x.trim().parse().unwrap_or(0);
                block.y = y.trim().parse().unwrap_or(0);
            }
        } else if trimmed.contains("current") {
            // `2560x1440 px, 59.951 Hz (preferred, current)`
            if let Some(token) = trimmed.split_whitespace().next() {
                if let Some((width, height)) = token.split_once('x') {
                    block.width = width.parse().unwrap_or(0);
                    block.height = height.parse().unwrap_or(0);
                }
            }
        }
    }
    finish(current.take(), &mut displays);
    Ok(displays)
}

fn list_kscreen() -> Result<Vec<Display>> {
    let output = run("kscreen-doctor", &["--outputs"])?;
    let mut displays = Vec::new();

    #[derive(Default)]
    struct Block {
        name: String,
        enabled: bool,
        connected: bool,
        priority: Option<u32>,
        width: u32,
        height: u32,
        x: i32,
        y: i32,
    }

    let mut current: Option<Block> = None;
    let finish = |block: Option<Block>, into: &mut Vec<Display>| {
        if let Some(block) = block {
            if !block.connected {
                return;
            }
            let primary = block.priority == Some(1);
            let name = friendly_name(&block.name);
            into.push(display(
                &block.name,
                name,
                block.enabled,
                primary,
                (block.width, block.height, block.x, block.y),
            ));
        }
    };

    for line in output.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Output:") {
            finish(current.take(), &mut displays);
            // `Output: 1 eDP-1`
            let mut tokens = rest.split_whitespace();
            let _index = tokens.next();
            let name = tokens.next().unwrap_or_default().to_string();
            current = Some(Block {
                name,
                ..Default::default()
            });
            continue;
        }
        let Some(block) = current.as_mut() else {
            continue;
        };
        if trimmed == "enabled" {
            block.enabled = true;
        } else if trimmed == "disabled" {
            block.enabled = false;
        } else if trimmed == "connected" {
            block.connected = true;
        } else if let Some(value) = trimmed.strip_prefix("priority") {
            block.priority = value.trim().parse().ok();
        } else if let Some(value) = trimmed.strip_prefix("Geometry:") {
            // `0,0 1920x1080`
            if let Some((position, size)) = value.trim().split_once(' ') {
                if let Some((x, y)) = position.split_once(',') {
                    block.x = x.trim().parse().unwrap_or(0);
                    block.y = y.trim().parse().unwrap_or(0);
                }
                if let Some((width, height)) = size.split_once('x') {
                    let width = width.split('/').next().unwrap_or(width);
                    let height = height.split('/').next().unwrap_or(height);
                    block.width = width.trim().parse().unwrap_or(0);
                    block.height = height.trim().parse().unwrap_or(0);
                }
            }
        }
    }
    finish(current.take(), &mut displays);
    Ok(displays)
}

fn enable_xrandr(name: &str) -> Result<()> {
    let others = list_xrandr()?;
    let rightmost = others
        .iter()
        .filter(|display| display.enabled && display.id != name)
        .max_by_key(|display| display.x + display.width as i32);

    let mut args = vec!["--output", name, "--auto"];
    if let Some(other) = rightmost {
        args.push("--right-of");
        args.push(&other.id);
    }
    run("xrandr", &args).map(|_| ())
}

impl DisplayControl for LinuxDisplays {
    fn list(&self) -> Result<Vec<Display>> {
        match self.backend()? {
            Backend::Xrandr => list_xrandr(),
            Backend::WlrRandr => list_wlr_randr(),
            Backend::Kscreen => list_kscreen(),
        }
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        match self.backend()? {
            Backend::Xrandr => {
                if enabled {
                    enable_xrandr(id)
                } else {
                    run("xrandr", &["--output", id, "--off"]).map(|_| ())
                }
            }
            Backend::WlrRandr => run(
                "wlr-randr",
                &["--output", id, if enabled { "--on" } else { "--off" }],
            )
            .map(|_| ()),
            Backend::Kscreen => {
                let action = format!("output.{id}.{}", if enabled { "enable" } else { "disable" });
                run("kscreen-doctor", &[&action]).map(|_| ())
            }
        }
    }

    fn backend_name(&self) -> &'static str {
        match self.backend {
            Some(Backend::Xrandr) => "xrandr",
            Some(Backend::WlrRandr) => "wlr-randr",
            Some(Backend::Kscreen) => "kscreen-doctor",
            None => "unavailable",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xrandr_geometry() {
        assert_eq!(
            parse_geometry("2560x1440+1920+0"),
            Some((2560, 1440, 1920, 0))
        );
        assert_eq!(parse_geometry("1920x1080+0+0"), Some((1920, 1080, 0, 0)));
        assert_eq!(parse_geometry("primary"), None);
        assert_eq!(parse_geometry("1920x1080"), None);
    }

    #[test]
    fn parses_xrandr_query_output() {
        // Kept as data so the parser can be checked without a display server.
        let query = "\
Screen 0: minimum 320 x 200, current 5560 x 1440, maximum 16384 x 16384
eDP-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 309mm x 174mm
   1920x1080     60.00*+
DP-1 connected 2560x1440+1920+0 (normal left inverted right x axis y axis) 597mm x 336mm
   2560x1440     59.95*+
HDMI-1 connected (normal left inverted right x axis y axis)
   1920x1080     60.00 +
DP-2 disconnected (normal left inverted right x axis y axis)
";
        let mut displays = Vec::new();
        for line in query.lines() {
            if line.starts_with(char::is_whitespace) || line.trim().is_empty() {
                continue;
            }
            let mut tokens = line.split_whitespace();
            let Some(name) = tokens.next() else { continue };
            let rest: Vec<&str> = tokens.collect();
            if !rest.contains(&"connected") {
                continue;
            }
            let primary = rest.contains(&"primary");
            let geometry = rest.iter().find_map(|token| parse_geometry(token));
            let (enabled, width, height, x, y) = match geometry {
                Some((width, height, x, y)) => (true, width, height, x, y),
                None => (false, 0, 0, 0, 0),
            };
            displays.push(display(name, None, enabled, primary, (width, height, x, y)));
        }

        assert_eq!(displays.len(), 3);
        assert!(displays[0].primary);
        assert_eq!(displays[1].x, 1920);
        assert!(
            !displays[2].enabled,
            "a connected output without a geometry is off"
        );
    }
}
```

</details>

<details>
<summary><code>src/autostart/mod.rs</code> &mdash; 34 lines</summary>

```rust
//! Keeping the utility running when the user logs in.

use std::path::PathBuf;

#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod linux;

/// The OS specific half of "start at login".
pub trait Autostart: Send + Sync {
    /// Is the program currently configured to start at login?
    fn enabled(&self) -> Result<bool, String>;
    /// Add or remove the login entry.
    fn set(&self, enabled: bool) -> Result<(), String>;
}

/// Create the autostart backend for the current operating system.
#[cfg(windows)]
pub fn backend() -> Box<dyn Autostart> {
    Box::new(windows::WindowsAutostart::new())
}

/// Create the autostart backend for the current operating system.
#[cfg(target_os = "linux")]
pub fn backend() -> Box<dyn Autostart> {
    Box::new(linux::LinuxAutostart::new())
}

/// Absolute path of the running executable, used for the login entry.
fn program_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|err| format!("could not determine the program path: {err}"))
}
```

</details>

<details>
<summary><code>src/autostart/windows.rs</code> &mdash; 133 lines</summary>

```rust
//! Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

use super::Autostart;
use crate::APP_NAME;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "QuickDisplayManager";

pub struct WindowsAutostart;

impl WindowsAutostart {
    pub fn new() -> Self {
        Self
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_key(access: u32) -> Result<HKEY, String> {
    let subkey = wide(RUN_KEY);
    let mut key = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            None,
            windows::Win32::System::Registry::REG_SAM_FLAGS(access),
            &mut key,
        )
    };
    if status.is_err() {
        return Err(format!(
            "could not open the Run registry key ({})",
            status.0
        ));
    }
    Ok(key)
}

impl Autostart for WindowsAutostart {
    fn enabled(&self) -> Result<bool, String> {
        let key = open_key(KEY_QUERY_VALUE.0)?;
        let name = wide(VALUE_NAME);
        let mut kind = REG_SZ;
        let mut size = 0u32;
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut size),
            )
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status.is_err() {
            // ERROR_FILE_NOT_FOUND simply means "not enabled".
            return Ok(false);
        }
        if size == 0 {
            return Ok(true);
        }

        let key = open_key(KEY_QUERY_VALUE.0)?;
        let mut buffer = vec![0u8; size as usize];
        let mut kind = REG_SZ;
        let status = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(buffer.as_mut_ptr()),
                Some(&mut size),
            )
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status.is_err() {
            return Ok(false);
        }
        buffer.truncate(size as usize);
        let text = String::from_utf16_lossy(
            &buffer
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<u16>>(),
        );
        Ok(!text.trim_end_matches('\0').is_empty())
    }

    fn set(&self, enabled: bool) -> Result<(), String> {
        let key = open_key(KEY_QUERY_VALUE.0 | KEY_SET_VALUE.0)?;
        let name = wide(VALUE_NAME);
        let status = if enabled {
            let exe = super::program_path()?;
            let command = format!("\"{}\"", exe.display());
            let data = wide(&command);
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    data.as_ptr() as *const u8,
                    data.len() * std::mem::size_of::<u16>(),
                )
            };
            unsafe { RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes)) }
        } else {
            unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) }
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if status.is_err() && enabled {
            return Err(format!(
                "could not update the Run registry key ({})",
                status.0
            ));
        }
        let _ = APP_NAME;
        Ok(())
    }
}
```

</details>

<details>
<summary><code>src/autostart/linux.rs</code> &mdash; 63 lines</summary>

```rust
//! Linux: an XDG autostart `.desktop` entry.

use std::fs;
use std::path::PathBuf;

use super::Autostart;
use crate::APP_NAME;

pub struct LinuxAutostart;

impl LinuxAutostart {
    pub fn new() -> Self {
        Self
    }

    fn entry_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            })
            .unwrap_or_else(|| PathBuf::from(".config"));
        base.join("autostart").join(format!("{APP_NAME}.desktop"))
    }
}

impl Autostart for LinuxAutostart {
    fn enabled(&self) -> Result<bool, String> {
        Ok(Self::entry_path().is_file())
    }

    fn set(&self, enabled: bool) -> Result<(), String> {
        let path = Self::entry_path();
        if enabled {
            let exe = super::program_path()?;
            let contents = format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name=Quick Display Manager\n\
                 Comment=Switch external monitors on and off\n\
                 Exec=\"{}\"\n\
                 Terminal=false\n\
                 X-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("could not create {}: {err}", parent.display()))?;
            }
            fs::write(&path, contents)
                .map_err(|err| format!("could not write {}: {err}", path.display()))
        } else {
            match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(format!("could not remove {}: {err}", path.display())),
            }
        }
    }
}
```

</details>

<details>
<summary><code>src/shell/mod.rs</code> &mdash; 109 lines</summary>

```rust
//! The tray, global hotkeys and the event loop, behind a platform neutral interface.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub mod icon;

use crate::model::{Event, HotkeyBinding, Notice, UiModel, Update};

/// Drawing the tray icon and its menu.
pub trait Tray: Send + Sync {
    /// Replace everything the tray shows.
    fn set_model(&self, model: &UiModel);
    /// Show a short desktop notification.
    fn notify(&self, notice: &Notice);
    /// Remove the tray icon and stop the event loop.
    fn quit(&self);
}

/// Registering (and re-registering) system-wide hotkeys.
pub trait Hotkeys: Send + Sync {
    /// Replace the current set of hotkeys. Implementations must silently drop keys the
    /// OS refuses and report them with [`Event::Notice`].
    fn set_bindings(&self, bindings: &[HotkeyBinding]);
}

/// The platform event loop. Runs on the main thread and blocks until [`Tray::quit`].
pub trait EventLoop: Send + Sync {
    fn run(&self) -> Result<(), String>;
}

/// Everything a platform has to provide, in one object.
pub trait Shell: Tray + Hotkeys + EventLoop {}
impl<T: Tray + Hotkeys + EventLoop> Shell for T {}

/// Inputs needed to start the platform shell.
pub struct ShellOptions {
    pub model: UiModel,
    pub bindings: Vec<HotkeyBinding>,
    /// Shell → application worker.
    pub events: Sender<Event>,
}

/// Create the shell for the current platform (Windows tray or a Linux status notifier).
pub fn create(options: ShellOptions) -> Result<Arc<dyn Shell>, String> {
    #[cfg(windows)]
    {
        Ok(Arc::new(windows::WindowsShell::new(options)?))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Arc::new(linux::LinuxShell::new(options)?))
    }
}

/// Apply updates from the application worker, then run the platform event loop.
///
/// The update pump lives on its own thread so that the platform event loop can stay on
/// the main thread, where Win32 and GTK-style toolkits expect it.
pub fn run(shell: Arc<dyn Shell>, updates: Receiver<Update>) -> Result<(), String> {
    let pump_shell = shell.clone();
    let pump = std::thread::Builder::new()
        .name("shell-updates".to_string())
        .spawn(move || {
            while let Ok(update) = updates.recv() {
                match update {
                    Update::Model(model) => pump_shell.set_model(&model),
                    Update::Bindings(bindings) => pump_shell.set_bindings(&bindings),
                    Update::Notify(notice) => pump_shell.notify(&notice),
                    Update::Quit => {
                        pump_shell.quit();
                        break;
                    }
                }
            }
        })
        .map_err(|err| format!("could not start the update thread: {err}"))?;

    let result = shell.run();
    let _ = pump.join();
    result
}

/// Ask a running tray instance to exit. Returns false when none is running.
pub fn quit_running_instance() -> Result<bool, String> {
    #[cfg(windows)]
    {
        windows::quit_running_instance()
    }
    #[cfg(target_os = "linux")]
    {
        linux::quit_running_instance()
    }
}

/// Hide the console window that Windows opens for console applications.
#[cfg(windows)]
pub fn hide_console() {
    windows::hide_console();
}

/// Nothing to hide on Linux.
#[cfg(target_os = "linux")]
pub fn hide_console() {}
```

</details>

<details>
<summary><code>src/shell/icon.rs</code> &mdash; 94 lines</summary>

```rust
//! The tray icon, drawn in code so the binary has no assets.
//!
//! The picture is two monitors: the left one is always "on", the right one is blue while
//! every display is enabled and grey once an external display is switched off.

/// Square icon edge length. Windows and most Linux trays scale this down as needed.
pub const ICON_SIZE: u32 = 32;

const OUTLINE: [u8; 4] = [26, 30, 38, 255];
const PANEL: [u8; 4] = [238, 241, 246, 255];
const PANEL_OFF: [u8; 4] = [206, 210, 216, 255];
const SCREEN: [u8; 4] = [58, 132, 255, 255];
const SCREEN_OFF: [u8; 4] = [140, 144, 151, 255];

/// RGBA, top-down, `ICON_SIZE` × `ICON_SIZE`.
pub fn monitor_icon(externals_off: bool) -> Vec<u8> {
    let mut canvas = Canvas::new(ICON_SIZE);

    // Left monitor (always shown as on).
    canvas.rect(1, 5, 19, 19, OUTLINE);
    canvas.rect(2, 6, 18, 18, PANEL);
    canvas.rect(4, 8, 16, 16, SCREEN);
    canvas.rect(8, 19, 12, 24, OUTLINE);
    canvas.rect(5, 24, 15, 26, OUTLINE);

    // Right monitor, overlapping, reflecting the state of the external displays.
    let (panel, screen) = if externals_off {
        (PANEL_OFF, SCREEN_OFF)
    } else {
        (PANEL, SCREEN)
    };
    canvas.rect(12, 10, 31, 25, OUTLINE);
    canvas.rect(13, 11, 30, 24, panel);
    canvas.rect(15, 13, 28, 22, screen);
    canvas.rect(20, 25, 24, 29, OUTLINE);
    canvas.rect(17, 29, 28, 31, OUTLINE);

    canvas.into_rgba()
}

struct Canvas {
    size: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(size: u32) -> Self {
        Self {
            size,
            pixels: vec![0; (size * size * 4) as usize],
        }
    }

    /// Filled rectangle in `x0..x1`, `y0..y1`, clipped to the icon.
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
        for y in y0.max(0)..y1.min(self.size as i32) {
            for x in x0.max(0)..x1.min(self.size as i32) {
                let offset = ((y as u32 * self.size + x as u32) * 4) as usize;
                self.pixels[offset..offset + 4].copy_from_slice(&color);
            }
        }
    }

    fn into_rgba(self) -> Vec<u8> {
        self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_the_right_shape_and_transparent_corners() {
        let icon = monitor_icon(false);
        assert_eq!(icon.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert_eq!(&icon[0..4], &[0, 0, 0, 0], "top-left corner is transparent");
        let centre = ((16 * ICON_SIZE + 20) * 4) as usize;
        assert_eq!(
            &icon[centre..centre + 4],
            &SCREEN,
            "the right screen is lit"
        );
    }

    #[test]
    fn the_icon_changes_when_externals_are_off() {
        let on = monitor_icon(false);
        let off = monitor_icon(true);
        assert_ne!(on, off);
        let pixel = ((18 * ICON_SIZE + 15) * 4) as usize;
        assert_eq!(&off[pixel..pixel + 4], &SCREEN_OFF);
    }
}
```

</details>

<details>
<summary><code>src/shell/windows.rs</code> &mdash; 732 lines</summary>

```rust
//! Windows tray shell: a hidden message window, a notification-area icon and global
//! hotkeys registered with `RegisterHotKey`.
//!
//! The application worker runs on its own thread; tray/hotkey events go out through the
//! `Event` channel and updates come back through a queue that is drained on the UI
//! thread whenever `WM_WAKE` arrives (see [`WindowsShell::post`]).

use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::System::Console::FreeConsole;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW,
    KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetTimer, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON,
    ICONINFO, IDC_ARROW, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TRACK_POPUP_MENU_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
    WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use super::icon;
use super::{EventLoop, Hotkeys, ShellOptions, Tray};
use crate::hotkey::{Hotkey, Key, NamedKey};
use crate::model::{Command, Event, HotkeyBinding, Notice, UiModel, Update};
use crate::{APP_NAME, APP_TITLE};

const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
const HOTKEY_ID_BASE: i32 = 0x1000;
const TRAY_ID: u32 = 1;
const WINDOW_CLASS: &str = "QuickDisplayManagerTrayWindow";

static CTX: OnceLock<Arc<Ctx>> = OnceLock::new();
/// Window message posted when Explorer (re)creates the taskbar.
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
const TRAY_RETRY_TIMER: usize = 1;
const TRAY_RETRY_INITIAL_MS: u32 = 2000;
const TRAY_RETRY_MAX_MS: u32 = 60_000;

struct Ctx {
    hwnd: isize,
    events: Sender<Event>,
    model: Mutex<UiModel>,
    queue: Mutex<VecDeque<Update>>,
    bindings: Mutex<Vec<HotkeyBinding>>,
    /// Handles of the lit and dimmed tray icons.
    icons: Mutex<(isize, isize)>,
    /// Held for the lifetime of the process to keep other instances out.
    instance_mutex: isize,
    /// Whether the tray icon is currently registered with the shell.
    tray_added: AtomicBool,
    /// Next delay for re-registering a failed tray icon.
    tray_retry_ms: AtomicU32,
}

impl Ctx {
    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    fn send(&self, command: Command) {
        let _ = self.events.send(Event::Command(command));
    }
}

/// Windows implementation of the [`super::Shell`] interface.
pub struct WindowsShell {
    ctx: Arc<Ctx>,
}

impl WindowsShell {
    pub fn new(options: ShellOptions) -> Result<Self, String> {
        let instance_mutex = acquire_instance_mutex()?;
        let hwnd = create_message_window()?;
        let icons = (
            create_tray_icon(false)
                .map_err(|err| format!("could not draw the tray icon: {err}"))?,
            create_tray_icon(true).map_err(|err| format!("could not draw the tray icon: {err}"))?,
        );

        let ctx = Arc::new(Ctx {
            hwnd: hwnd.0 as isize,
            events: options.events,
            model: Mutex::new(options.model.clone()),
            queue: Mutex::new(VecDeque::new()),
            bindings: Mutex::new(Vec::new()),
            icons: Mutex::new(icons),
            instance_mutex,
            tray_added: AtomicBool::new(false),
            tray_retry_ms: AtomicU32::new(TRAY_RETRY_INITIAL_MS),
        });
        CTX.set(ctx.clone())
            .map_err(|_| "the tray shell was created twice".to_string())?;

        // Explorer recreates the notification area when it restarts. Registering for its
        // broadcast message lets the icon come back instead of vanishing for good.
        let taskbar = unsafe { RegisterWindowMessageW(PCWSTR(wide("TaskbarCreated").as_ptr())) };
        if taskbar != 0 {
            let _ = TASKBAR_CREATED.set(taskbar);
        }

        add_tray_icon(&ctx, &options.model);
        register_hotkeys(&ctx, &options.bindings);

        log::info!("tray icon created (window {:?})", hwnd);
        Ok(Self { ctx })
    }

    fn post(&self, update: Update) {
        if let Ok(mut queue) = self.ctx.queue.lock() {
            if matches!(&update, Update::Quit) {
                queue.clear();
            } else if queue.len() >= 64 {
                // Never let a stalled UI thread grow the queue without bound; the newest
                // state is the one that matters.
                queue.pop_front();
            }
            queue.push_back(update);
        }
        unsafe {
            let _ = PostMessageW(Some(self.ctx.hwnd()), WM_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

impl Tray for WindowsShell {
    fn set_model(&self, model: &UiModel) {
        self.post(Update::Model(model.clone()));
    }

    fn notify(&self, notice: &Notice) {
        self.post(Update::Notify(notice.clone()));
    }

    fn quit(&self) {
        self.post(Update::Quit);
    }
}

impl Hotkeys for WindowsShell {
    fn set_bindings(&self, bindings: &[HotkeyBinding]) {
        self.post(Update::Bindings(bindings.to_vec()));
    }
}

impl EventLoop for WindowsShell {
    fn run(&self) -> Result<(), String> {
        // Drain updates that arrived before the loop started.
        drain_updates(&self.ctx);

        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
            if result.0 <= 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        remove_tray_icon(&self.ctx);
        unregister_all_hotkeys(&self.ctx);
        destroy_icons(&self.ctx);
        // Tell the application worker that the loop is over, even when the exit was
        // triggered from outside (for example by `--quit`).
        let _ = self.ctx.events.send(Event::Command(Command::Quit));
        unsafe {
            let _ = DestroyWindow(self.ctx.hwnd());
            if self.ctx.instance_mutex != 0 {
                let _ = CloseHandle(HANDLE(self.ctx.instance_mutex as *mut c_void));
            }
        }
        log::info!("tray shell stopped");
        Ok(())
    }
}

impl Drop for WindowsShell {
    fn drop(&mut self) {
        // `run` normally cleans up; this covers a shell that was created but never run.
        if self.ctx.tray_added.load(Ordering::SeqCst) {
            remove_tray_icon(&self.ctx);
        }
    }
}

// ---------------------------------------------------------------- window plumbing

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(ctx) = CTX.get() else {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };

    // Explorer restarted: re-register the icon with the new notification area.
    if TASKBAR_CREATED.get().is_some_and(|id| *id == message) {
        log::info!("Explorer restarted; re-adding the tray icon");
        // Drop the stale registration first; adding over an existing icon can fail.
        remove_tray_icon(ctx);
        let model = ctx
            .model
            .lock()
            .map(|model| model.clone())
            .unwrap_or_default();
        add_tray_icon(ctx, &model);
        return LRESULT(0);
    }
    if message == WM_TIMER && wparam.0 == TRAY_RETRY_TIMER {
        if !ctx.tray_added.load(Ordering::SeqCst) {
            let model = ctx
                .model
                .lock()
                .map(|model| model.clone())
                .unwrap_or_default();
            add_tray_icon(ctx, &model);
        }
        return LRESULT(0);
    }

    match message {
        WM_TRAY => {
            match lparam.0 as u32 {
                WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(ctx),
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32 - HOTKEY_ID_BASE;
            if id >= 0 {
                let command = ctx.bindings.lock().ok().and_then(|bindings| {
                    bindings
                        .get(id as usize)
                        .map(|binding| binding.command.clone())
                });
                if let Some(command) = command {
                    log::debug!("hotkey triggered: {command:?}");
                    ctx.send(command);
                }
            }
            LRESULT(0)
        }
        WM_WAKE => {
            drain_updates(ctx);
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn create_message_window() -> Result<HWND, String> {
    unsafe {
        let instance =
            GetModuleHandleW(None).map_err(|err| format!("GetModuleHandleW failed: {err}"))?;
        let class_name = wide(WINDOW_CLASS);
        let cursor =
            LoadCursorW(None, IDC_ARROW).map_err(|err| format!("LoadCursorW failed: {err}"))?;

        let class = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE(instance.0),
            hIcon: HICON::default(),
            hCursor: cursor,
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
        };
        if RegisterClassW(&class) == 0 {
            // A second instance registering the same class is acceptable; only fail if
            // window creation below fails.
            log::debug!("RegisterClassW returned 0 (class may already exist)");
        }

        let window_name = wide(APP_TITLE);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_name.as_ptr()),
            WINDOW_STYLE(0),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            None,
        )
        .map_err(|err| format!("could not create the tray window: {err}"))
    }
}

fn drain_updates(ctx: &Arc<Ctx>) {
    loop {
        let update = ctx
            .queue
            .lock()
            .ok()
            .and_then(|mut queue| queue.pop_front());
        match update {
            Some(Update::Model(model)) => apply_model(ctx, &model),
            Some(Update::Bindings(bindings)) => register_hotkeys(ctx, &bindings),
            Some(Update::Notify(notice)) => show_balloon(ctx, &notice),
            Some(Update::Quit) => {
                unsafe {
                    let _ = DestroyWindow(ctx.hwnd());
                }
                break;
            }
            None => break,
        }
    }
}

fn apply_model(ctx: &Arc<Ctx>, model: &UiModel) {
    if !ctx.tray_added.load(Ordering::SeqCst) {
        // The icon may have failed to register (for example at login); try again.
        add_tray_icon(ctx, model);
    }

    let icon = {
        let icons = ctx
            .icons
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if model.externals_off {
            icons.1
        } else {
            icons.0
        }
    };

    let mut data = base_icon_data(ctx);
    data.uFlags = NIF_TIP | NIF_ICON;
    data.hIcon = HICON(icon as *mut c_void);
    copy_wide(&mut data.szTip, &model.tooltip);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }

    if let Ok(mut stored) = ctx.model.lock() {
        *stored = model.clone();
    }
}

#[allow(clippy::field_reassign_with_default)]
fn base_icon_data(ctx: &Arc<Ctx>) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = ctx.hwnd();
    data.uID = TRAY_ID;
    data
}

fn add_tray_icon(ctx: &Arc<Ctx>, model: &UiModel) {
    let icon = {
        let icons = ctx
            .icons
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if model.externals_off {
            icons.1
        } else {
            icons.0
        }
    };
    let mut data = base_icon_data(ctx);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = HICON(icon as *mut c_void);
    copy_wide(&mut data.szTip, &model.tooltip);
    let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
    if ok.as_bool() {
        ctx.tray_added.store(true, Ordering::SeqCst);
        ctx.tray_retry_ms
            .store(TRAY_RETRY_INITIAL_MS, Ordering::SeqCst);
        unsafe {
            let _ = KillTimer(Some(ctx.hwnd()), TRAY_RETRY_TIMER);
        }
    } else {
        let delay = ctx
            .tray_retry_ms
            .load(Ordering::SeqCst)
            .min(TRAY_RETRY_MAX_MS);
        log::warn!("Shell_NotifyIconW(NIM_ADD) failed; retrying in {delay} ms");
        unsafe {
            let _ = SetTimer(Some(ctx.hwnd()), TRAY_RETRY_TIMER, delay, None);
        }
        ctx.tray_retry_ms.store(
            delay.saturating_mul(2).min(TRAY_RETRY_MAX_MS),
            Ordering::SeqCst,
        );
    }
}

fn remove_tray_icon(ctx: &Arc<Ctx>) {
    ctx.tray_added.store(false, Ordering::SeqCst);
    unsafe {
        let _ = KillTimer(Some(ctx.hwnd()), TRAY_RETRY_TIMER);
    }
    let data = base_icon_data(ctx);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

fn show_balloon(ctx: &Arc<Ctx>, notice: &Notice) {
    let mut data = base_icon_data(ctx);
    data.uFlags = NIF_INFO;
    copy_wide(&mut data.szInfoTitle, APP_TITLE);
    copy_wide(&mut data.szInfo, &notice.text);
    data.dwInfoFlags = if notice.error { NIIF_ERROR } else { NIIF_INFO };
    data.Anonymous.uTimeout = 8000;
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn show_menu(ctx: &Arc<Ctx>) {
    let model = match ctx.model.lock() {
        Ok(model) => model.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };

    let menu = match unsafe { CreatePopupMenu() } {
        Ok(menu) => menu,
        Err(err) => {
            log::error!("could not create the tray menu: {err}");
            return;
        }
    };

    let mut commands: Vec<Option<Command>> = Vec::new();
    let mut id: u16 = 1;
    log::debug!("building tray menu with {} items", model.items.len());
    for item in &model.items {
        if item.is_separator() {
            if let Err(err) = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) } {
                log::warn!("could not add a separator to the tray menu: {err}");
            }
            continue;
        }
        let mut flags: MENU_ITEM_FLAGS = MF_STRING;
        if item.checked {
            flags |= MF_CHECKED;
        }
        if !item.enabled {
            flags |= MF_GRAYED;
        }
        let text = match &item.accel {
            Some(accel) => format!("{}\t{}", item.label, accel),
            None => item.label.clone(),
        };
        let text = wide(&text);
        match unsafe { AppendMenuW(menu, flags, id as usize, PCWSTR(text.as_ptr())) } {
            Ok(()) => log::debug!("  menu item {id}: `{}`", item.label),
            Err(err) => log::warn!("could not add `{}` to the tray menu: {err}", item.label),
        }
        commands.push(item.command.clone());
        id = id.wrapping_add(1);
    }

    let mut point = Default::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(ctx.hwnd());
    }

    let flags: TRACK_POPUP_MENU_FLAGS =
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_LEFTALIGN;
    let selected =
        unsafe { TrackPopupMenu(menu, flags, point.x, point.y, None, ctx.hwnd(), None).0 as u16 };
    unsafe {
        let _ = DestroyMenu(menu);
        // Required so the menu closes when clicking elsewhere (classic Shell_NotifyIcon quirk).
        let _ = PostMessageW(Some(ctx.hwnd()), WM_NULL, WPARAM(0), LPARAM(0));
    }

    if selected > 0 {
        if let Some(Some(command)) = commands.get((selected - 1) as usize) {
            ctx.send(command.clone());
        }
    }
}

// ------------------------------------------------------------------------- hotkeys

fn register_hotkeys(ctx: &Arc<Ctx>, bindings: &[HotkeyBinding]) {
    let previous = {
        let mut stored = ctx
            .bindings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = stored.len();
        *stored = bindings.to_vec();
        previous
    };

    unsafe {
        for index in 0..previous {
            let _ = UnregisterHotKey(Some(ctx.hwnd()), HOTKEY_ID_BASE + index as i32);
        }
    }

    let mut failures = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        let id = HOTKEY_ID_BASE + index as i32;
        let Some((modifiers, virtual_key)) = to_win(&binding.hotkey) else {
            failures.push(format!("{}: key not supported on Windows", binding.hotkey));
            continue;
        };
        let result =
            unsafe { RegisterHotKey(Some(ctx.hwnd()), id, modifiers | MOD_NOREPEAT, virtual_key) };
        if let Err(err) = result {
            failures.push(format!("{}: {err}", binding.hotkey));
        }
    }

    if !failures.is_empty() {
        let text = format!("Some hotkeys are unavailable: {}", failures.join("; "));
        log::warn!("{text}");
        let _ = ctx.events.send(Event::Notice(Notice::error(text)));
    }
}

fn unregister_all_hotkeys(ctx: &Arc<Ctx>) {
    let count = ctx
        .bindings
        .lock()
        .map(|bindings| bindings.len())
        .unwrap_or(0);
    unsafe {
        for index in 0..count {
            let _ = UnregisterHotKey(Some(ctx.hwnd()), HOTKEY_ID_BASE + index as i32);
        }
    }
}

/// Translate a portable hotkey into Win32 modifiers and a virtual-key code.
fn to_win(hotkey: &Hotkey) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = HOT_KEY_MODIFIERS(0);
    if hotkey.mods.ctrl {
        modifiers |= MOD_CONTROL;
    }
    if hotkey.mods.alt {
        modifiers |= MOD_ALT;
    }
    if hotkey.mods.shift {
        modifiers |= MOD_SHIFT;
    }
    if hotkey.mods.sup {
        modifiers |= MOD_WIN;
    }

    let key = match hotkey.key {
        Key::Char(c) if c.is_ascii_uppercase() => c as u32,
        Key::Char(c) if c.is_ascii_digit() => c as u32,
        Key::Function(n) => 0x70 + (n as u32 - 1), // VK_F1
        Key::Named(named) => match named {
            NamedKey::Enter => 0x0D,
            NamedKey::Escape => 0x1B,
            NamedKey::Space => 0x20,
            NamedKey::Tab => 0x09,
            NamedKey::Backspace => 0x08,
            NamedKey::Insert => 0x2D,
            NamedKey::Delete => 0x2E,
            NamedKey::Home => 0x24,
            NamedKey::End => 0x23,
            NamedKey::PageUp => 0x21,
            NamedKey::PageDown => 0x22,
            NamedKey::Left => 0x25,
            NamedKey::Up => 0x26,
            NamedKey::Right => 0x27,
            NamedKey::Down => 0x28,
            NamedKey::PrintScreen => 0x2C,
        },
        _ => return None,
    };
    Some((modifiers, key))
}

// --------------------------------------------------------------------------- icons

fn create_tray_icon(externals_off: bool) -> Result<isize, String> {
    let size = icon::ICON_SIZE as i32;
    let rgba = icon::monitor_icon(externals_off);

    // 32bpp DIBs store the pixels as BGRA.
    let mut pixels = vec![0u8; rgba.len()];
    for (source, target) in rgba.chunks_exact(4).zip(pixels.chunks_exact_mut(4)) {
        target[0] = source[2];
        target[1] = source[1];
        target[2] = source[0];
        target[3] = source[3];
    }

    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };

        let mut bits: *mut c_void = null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|err| format!("CreateDIBSection failed: {err}"))?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

        let mask = CreateBitmap(size, size, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..std::mem::zeroed()
        };
        let handle = CreateIconIndirect(&icon_info)
            .map_err(|err| format!("CreateIconIndirect failed: {err}"))?;
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        Ok(handle.0 as isize)
    }
}

fn destroy_icons(ctx: &Arc<Ctx>) {
    if let Ok(icons) = ctx.icons.lock() {
        unsafe {
            let _ = DestroyIcon(HICON(icons.0 as *mut c_void));
            let _ = DestroyIcon(HICON(icons.1 as *mut c_void));
        }
    }
}

// ------------------------------------------------------------------------- helpers

fn acquire_instance_mutex() -> Result<isize, String> {
    let name = wide(&format!("Local\\{APP_NAME}-tray"));
    unsafe {
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr()))
            .map_err(|err| format!("could not create the single-instance mutex: {err}"))?;
        if GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Err(
                "Quick Display Manager is already running (look for its tray icon)".to_string(),
            );
        }
        Ok(handle.0 as isize)
    }
}

fn copy_wide(destination: &mut [u16], text: &str) {
    let encoded: Vec<u16> = text
        .encode_utf16()
        .take(destination.len().saturating_sub(1))
        .collect();
    destination[..encoded.len()].copy_from_slice(&encoded);
    for slot in destination.iter_mut().skip(encoded.len()) {
        *slot = 0;
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Detach from the console window Windows created for this console-subsystem binary.
pub fn hide_console() {
    unsafe {
        let _ = FreeConsole();
    }
}

/// Ask the running tray instance to close by posting `WM_CLOSE` to its hidden window.
pub fn quit_running_instance() -> Result<bool, String> {
    let class = wide(WINDOW_CLASS);
    unsafe {
        // FindWindowW returns an error when no window matches.
        let Ok(window) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) else {
            return Ok(false);
        };
        let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    Ok(true)
}
```

</details>

<details>
<summary><code>src/shell/linux.rs</code> &mdash; 618 lines</summary>

```rust
//! Linux tray shell: a StatusNotifierItem (via `ksni`) plus global hotkeys grabbed on
//! X11 with `x11rb`.
//!
//! On Wayland there is no portable way for an application to register global hotkeys,
//! so the tray menu is the only trigger there. That limitation is reported once at
//! startup instead of silently doing nothing.

use std::collections::HashMap;
use std::process::Command as ProcessCommand;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, Disposition, StandardItem};
use ksni::{menu::MenuItem as KsniMenuItem, Icon, ToolTip};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, Keycode, ModMask, Window};

use super::{icon, EventLoop, Hotkeys, ShellOptions, Tray};
use crate::hotkey::{Hotkey, Key, NamedKey};
use crate::model::{Command, Event, HotkeyBinding, Notice, UiModel};
use crate::{paths, APP_NAME, APP_TITLE};

/// The tray item. `ksni` asks for its properties and menu on demand.
struct KsniTray {
    model: UiModel,
    events: Sender<Event>,
}

impl ksni::Tray for KsniTray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        APP_NAME.to_string()
    }

    fn title(&self) -> String {
        APP_TITLE.to_string()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![Icon {
            width: icon::ICON_SIZE as i32,
            height: icon::ICON_SIZE as i32,
            data: argb(icon::monitor_icon(self.model.externals_off)),
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: APP_TITLE.to_string(),
            description: self.model.tooltip.clone(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<KsniMenuItem<Self>> {
        self.model
            .items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    return KsniMenuItem::Separator;
                }
                let label = match &item.accel {
                    Some(accel) => format!("{}  ({accel})", item.label),
                    None => item.label.clone(),
                };
                let events = self.events.clone();
                let command = item.command.clone();
                let activate = Box::new(move |_: &mut Self| {
                    if let Some(command) = &command {
                        let _ = events.send(Event::Command(command.clone()));
                    }
                });
                if item.checked {
                    KsniMenuItem::Checkmark(CheckmarkItem {
                        label,
                        enabled: item.enabled,
                        visible: true,
                        checked: item.checked,
                        icon_name: String::new(),
                        icon_data: Vec::new(),
                        shortcut: Vec::new(),
                        disposition: Disposition::Normal,
                        activate,
                    })
                } else {
                    KsniMenuItem::Standard(StandardItem {
                        label,
                        enabled: item.enabled,
                        visible: true,
                        icon_name: String::new(),
                        icon_data: Vec::new(),
                        shortcut: Vec::new(),
                        disposition: Disposition::Normal,
                        activate,
                    })
                }
            })
            .collect()
    }
}

/// Convert RGBA to the ARGB32 (network byte order) the specification asks for.
fn argb(rgba: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        out.push(pixel[3]);
        out.push(pixel[0]);
        out.push(pixel[1]);
        out.push(pixel[2]);
    }
    out
}

pub struct LinuxShell {
    handle: ksni::blocking::Handle<KsniTray>,
    hotkeys: X11Hotkeys,
    events: Sender<Event>,
    quit: Arc<(Mutex<bool>, Condvar)>,
    pid_file: std::path::PathBuf,
}

impl LinuxShell {
    pub fn new(options: ShellOptions) -> Result<Self, String> {
        let tray = KsniTray {
            model: options.model.clone(),
            events: options.events.clone(),
        };
        let handle = tray
            .assume_sni_available(true)
            .spawn()
            .map_err(|err| format!("could not create the system tray item: {err}"))?;

        if is_wayland() {
            let _ = options.events.send(Event::Notice(Notice::error(
                "Wayland does not allow global hotkeys. Use the tray menu, or bind \
                 `quick-display-manager --toggle <display>` in your compositor.",
            )));
        }

        let pid_file = paths::state_dir().join("quick-display-manager.pid");
        write_pid_file(&pid_file);

        let hotkeys = X11Hotkeys::start(options.events.clone(), &options.bindings);
        log::info!("tray item registered ({})", APP_NAME);

        Ok(Self {
            handle,
            hotkeys,
            events: options.events,
            quit: Arc::new((Mutex::new(false), Condvar::new())),
            pid_file,
        })
    }
}

impl Tray for LinuxShell {
    fn set_model(&self, model: &UiModel) {
        let model = model.clone();
        self.handle.update(move |tray| tray.model = model);
    }

    fn notify(&self, notice: &Notice) {
        // `notify-send` is part of every common desktop; silently fall back to the log.
        let urgency = if notice.error { "critical" } else { "normal" };
        let mut command = ProcessCommand::new("notify-send");
        command
            .arg("--app-name")
            .arg(APP_TITLE)
            .arg("--urgency")
            .arg(urgency)
            .arg(notice.text.clone());
        if let Err(err) = crate::spawn::detached(&mut command) {
            log::debug!("could not show a notification: {err}");
        }
    }

    fn quit(&self) {
        let (lock, condvar) = &*self.quit;
        if let Ok(mut done) = lock.lock() {
            *done = true;
            condvar.notify_all();
        }
    }
}

impl Hotkeys for LinuxShell {
    fn set_bindings(&self, bindings: &[HotkeyBinding]) {
        self.hotkeys.set_bindings(bindings);
    }
}

impl EventLoop for LinuxShell {
    fn run(&self) -> Result<(), String> {
        // Keep the tray alive until someone asks us to stop.
        let (lock, condvar) = &*self.quit;
        let mut done = lock
            .lock()
            .map_err(|_| "the quit flag was poisoned".to_string())?;
        while !*done {
            done = condvar
                .wait_timeout(done, Duration::from_secs(5))
                .map_err(|_| "the quit flag was poisoned".to_string())?
                .0;
        }
        drop(done);

        self.hotkeys.stop();
        let _ = self.handle.shutdown();
        let _ = std::fs::remove_file(&self.pid_file);
        let _ = self.events.send(Event::Command(Command::Quit));
        log::info!("tray shell stopped");
        Ok(())
    }
}

fn write_pid_file(path: &std::path::Path) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, std::process::id().to_string());
}

/// Ask the running tray instance to exit by signalling the pid it wrote at startup.
pub fn quit_running_instance() -> Result<bool, String> {
    let path = paths::state_dir().join("quick-display-manager.pid");
    let Ok(pid) = std::fs::read_to_string(&path) else {
        return Ok(false);
    };
    let pid = pid.trim();
    if pid.is_empty() {
        return Ok(false);
    }
    // Only signal a process that still exists and is actually this program: a stale pid
    // file must not kill an unrelated process that recycled the number.
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    if cmdline.is_empty() || !String::from_utf8_lossy(&cmdline).contains("quick-display-manager") {
        let _ = std::fs::remove_file(&path);
        return Ok(false);
    }
    let status = ProcessCommand::new("kill")
        .arg("-TERM")
        .arg(pid)
        .status()
        .map_err(|err| format!("could not signal process {pid}: {err}"))?;
    if !status.success() {
        return Err(format!("could not signal process {pid}"));
    }
    Ok(true)
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

// --------------------------------------------------------------------- X11 hotkeys

struct X11Hotkeys {
    bindings: Sender<Vec<HotkeyBinding>>,
    shutdown: Arc<AtomicBool>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl X11Hotkeys {
    fn start(events: Sender<Event>, initial: &[HotkeyBinding]) -> Self {
        let (bindings, receiver) = std::sync::mpsc::channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let thread_shutdown = shutdown.clone();
        let thread_events = events.clone();
        let thread_bindings = initial.to_vec();

        let thread = std::thread::Builder::new()
            .name("x11-hotkeys".to_string())
            .spawn(move || hotkey_thread(thread_events, receiver, thread_shutdown, thread_bindings))
            .ok();

        if thread.is_none() {
            let _ = events.send(Event::Notice(Notice::error(
                "could not start the hotkey thread",
            )));
        }

        Self {
            bindings,
            shutdown,
            thread: Mutex::new(thread),
        }
    }

    fn set_bindings(&self, bindings: &[HotkeyBinding]) {
        let _ = self.bindings.send(bindings.to_vec());
    }

    fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.thread.lock() {
            if let Some(thread) = guard.take() {
                let _ = thread.join();
            }
        }
    }
}

#[derive(Clone)]
struct ActiveBinding {
    keycode: u8,
    modifiers: u16,
    command: Command,
    hotkey: Hotkey,
}

fn hotkey_thread(
    events: Sender<Event>,
    updates: Receiver<Vec<HotkeyBinding>>,
    shutdown: Arc<AtomicBool>,
    initial: Vec<HotkeyBinding>,
) {
    if is_wayland() {
        log::info!("Wayland session: global hotkeys are handled by the tray menu only");
        return;
    }

    let (connection, screen) = match x11rb::connect(None) {
        Ok(pair) => pair,
        Err(err) => {
            let _ = events.send(Event::Notice(Notice::error(format!(
                "Could not connect to the X server, so global hotkeys are off: {err}"
            ))));
            return;
        }
    };
    let root = connection.setup().roots[screen].root;

    let keymap = match keyboard_map(&connection) {
        Ok(map) => map,
        Err(err) => {
            let _ = events.send(Event::Notice(Notice::error(format!(
                "Could not read the keyboard map, so global hotkeys are off: {err}"
            ))));
            return;
        }
    };
    let ignore = lock_modifier_mask(&connection);

    let mut grabbed: Vec<(u8, u16)> = Vec::new();
    let mut active: Vec<ActiveBinding> = Vec::new();
    let mut last_trigger: HashMap<u8, Instant> = HashMap::new();

    let apply = |bindings: &[HotkeyBinding],
                 active: &mut Vec<ActiveBinding>,
                 grabbed: &mut Vec<(u8, u16)>| {
        release_grabs(&connection, root, grabbed);
        active.clear();
        for binding in bindings {
            let Some(keycode) = keymap.get(&keysym(binding.hotkey.key)).copied() else {
                log::warn!("{}: the key is not on this keyboard layout", binding.hotkey);
                continue;
            };
            let modifiers = modifiers(&binding.hotkey);
            for variant in grab_variants(&ignore) {
                let mask = x11rb::protocol::xproto::ModMask::from(modifiers | variant);
                if connection
                    .grab_key(true, root, mask, keycode, GrabMode::ASYNC, GrabMode::ASYNC)
                    .is_ok()
                {
                    grabbed.push((keycode, modifiers | variant));
                }
            }
            active.push(ActiveBinding {
                keycode,
                modifiers,
                command: binding.command.clone(),
                hotkey: binding.hotkey,
            });
        }
        let _ = connection.flush();
    };

    apply(&initial, &mut active, &mut grabbed);

    loop {
        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        if let Ok(bindings) = updates.try_recv() {
            apply(&bindings, &mut active, &mut grabbed);
        }

        loop {
            match connection.poll_for_event() {
                Ok(Some(event)) => match event {
                    x11rb::protocol::Event::KeyPress(press) => {
                        let state: u16 = u16::from(press.state) & !ignore;
                        let Some(binding) = active
                            .iter()
                            .find(|binding| {
                                binding.keycode == press.detail && binding.modifiers == state
                            })
                            .cloned()
                        else {
                            continue;
                        };
                        let now = Instant::now();
                        let recent = last_trigger
                            .get(&binding.keycode)
                            .map(|last| now.duration_since(*last) < Duration::from_millis(300))
                            .unwrap_or(false);
                        if recent {
                            // Auto-repeat while the key is held down.
                            continue;
                        }
                        last_trigger.insert(binding.keycode, now);
                        log::debug!("hotkey `{}` triggered", binding.hotkey);
                        let _ = events.send(Event::Command(binding.command));
                    }
                    x11rb::protocol::Event::Error(error) => {
                        log::warn!("X11 error while grabbing hotkeys: {error:?}");
                    }
                    _ => {}
                },
                Ok(None) => break,
                Err(err) => {
                    // A dead X server must not turn into a 50-times-per-second log and
                    // CPU loop. Report it once and stop the hotkey thread.
                    let message = format!("Lost the X11 connection; global hotkeys are off: {err}");
                    log::warn!("{message}");
                    let _ = events.send(Event::Notice(Notice::error(message)));
                    release_grabs(&connection, root, &mut grabbed);
                    return;
                }
            }
        }

        if let Err(err) = connection.flush() {
            let message = format!("Lost the X11 connection; global hotkeys are off: {err}");
            log::warn!("{message}");
            let _ = events.send(Event::Notice(Notice::error(message)));
            release_grabs(&connection, root, &mut grabbed);
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    release_grabs(&connection, root, &mut grabbed);
    let _ = connection.flush();
}

fn release_grabs(
    connection: &x11rb::rust_connection::RustConnection,
    root: Window,
    grabbed: &mut Vec<(u8, u16)>,
) {
    for (keycode, mask) in grabbed.drain(..) {
        let _ = connection.ungrab_key(Keycode::from(keycode), root, ModMask::from(mask));
    }
}

/// Map every key symbol the keyboard produces to its keycode.
fn keyboard_map(
    connection: &x11rb::rust_connection::RustConnection,
) -> Result<HashMap<u32, u8>, String> {
    let setup = connection.setup();
    let min = setup.min_keycode;
    let count = setup.max_keycode - min + 1;
    let reply = connection
        .get_keyboard_mapping(min, count)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;

    let mut map = HashMap::new();
    for (index, symbols) in reply.keysyms.chunks(4).enumerate() {
        let keycode = min + index as u8;
        for symbol in symbols.iter().take(4) {
            if *symbol != 0 {
                map.entry(*symbol).or_insert(keycode);
            }
        }
    }
    Ok(map)
}

/// Modifier bits that should be ignored when matching a key press (NumLock, CapsLock,
/// ScrollLock). Their exact mask depends on the keyboard map.
fn lock_modifier_mask(connection: &x11rb::rust_connection::RustConnection) -> u16 {
    let modifier_reply = match connection.get_modifier_mapping() {
        Ok(cookie) => match cookie.reply() {
            Ok(reply) => reply,
            Err(_) => return 0,
        },
        Err(_) => return 0,
    };

    let setup = connection.setup();
    let keymap_reply = match connection
        .get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)
    {
        Ok(cookie) => match cookie.reply() {
            Ok(reply) => reply,
            Err(_) => return 0,
        },
        Err(_) => return 0,
    };

    // Key symbols: Num_Lock, Caps_Lock, Scroll_Lock.
    let targets = [0xff7f_u32, 0xffe5, 0xff14];
    let mut mask = 0u16;
    for (modifier_index, keycodes) in modifier_reply.keycodes.chunks(8).enumerate() {
        for keycode in keycodes {
            if *keycode == 0 {
                continue;
            }
            let offset = (*keycode - setup.min_keycode) as usize * 4;
            let is_lock = keymap_reply
                .keysyms
                .get(offset..offset + 4)
                .map(|symbols| symbols.iter().any(|symbol| targets.contains(symbol)))
                .unwrap_or(false);
            if is_lock {
                mask |= 1 << modifier_index;
            }
        }
    }
    mask
}

/// Grab every combination of the lock modifiers, so the hotkey works with NumLock on or off.
fn grab_variants(ignore: &u16) -> Vec<u16> {
    if *ignore == 0 {
        return vec![0];
    }
    let lock = 1u16; // LockMask (CapsLock) is always in `ignore` when present.
    let num = ignore & !lock;
    let mut variants = vec![0];
    for bit in [lock, num, num | lock] {
        if bit != 0 && !variants.contains(&bit) {
            variants.push(bit);
        }
    }
    variants
}

fn modifiers(hotkey: &Hotkey) -> u16 {
    let mut mask = 0u16;
    if hotkey.mods.shift {
        mask |= 1; // ShiftMask
    }
    if hotkey.mods.ctrl {
        mask |= 4; // ControlMask
    }
    if hotkey.mods.alt {
        mask |= 8; // Mod1Mask
    }
    if hotkey.mods.sup {
        mask |= 64; // Mod4Mask
    }
    mask
}

/// X11 key symbol for a portable key.
fn keysym(key: Key) -> u32 {
    match key {
        Key::Char(c) => c.to_ascii_lowercase() as u32,
        Key::Function(n) => 0xffbe + (n.saturating_sub(1) as u32),
        Key::Named(named) => match named {
            NamedKey::Enter => 0xff0d,
            NamedKey::Escape => 0xff1b,
            NamedKey::Space => 0x20,
            NamedKey::Tab => 0xff09,
            NamedKey::Backspace => 0xff08,
            NamedKey::Insert => 0xff63,
            NamedKey::Delete => 0xffff,
            NamedKey::Home => 0xff50,
            NamedKey::End => 0xff57,
            NamedKey::PageUp => 0xff55,
            NamedKey::PageDown => 0xff56,
            NamedKey::Left => 0xff51,
            NamedKey::Up => 0xff52,
            NamedKey::Right => 0xff53,
            NamedKey::Down => 0xff54,
            NamedKey::PrintScreen => 0xff61,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms_match_the_x11_table() {
        assert_eq!(keysym(Key::Char('A')), 0x61);
        assert_eq!(keysym(Key::Char('1')), 0x31);
        assert_eq!(keysym(Key::Function(1)), 0xffbe);
        assert_eq!(keysym(Key::Function(12)), 0xffc9);
        assert_eq!(keysym(Key::Named(NamedKey::Enter)), 0xff0d);
    }

    #[test]
    fn modifier_masks_follow_x11() {
        let hotkey = "Ctrl+Alt+Shift+Super+1".parse::<Hotkey>().unwrap();
        assert_eq!(modifiers(&hotkey), 1 | 4 | 8 | 64);
        let plain = "Ctrl+Alt+1".parse::<Hotkey>().unwrap();
        assert_eq!(modifiers(&plain), 4 | 8);
    }

    #[test]
    fn argb_conversion_reorders_the_channels() {
        assert_eq!(argb(vec![1, 2, 3, 4]), vec![4, 1, 2, 3]);
    }
}
```

</details>

<details>
<summary><code>.github/workflows/ci.yml</code> &mdash; 40 lines</summary>

```yaml
name: CI

on:
  push:
  pull_request:

jobs:
  check:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: windows-latest
            target: x86_64-pc-windows-msvc
          - os: ubuntu-latest
            target: x86_64-unknown-linux-gnu

    runs-on: ${{ matrix.os }}

    steps:
      - uses: actions/checkout@v4

      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}
          components: rustfmt, clippy

      - uses: Swatinem/rust-cache@v2

      - name: Formatting
        run: cargo fmt --all --check

      - name: Clippy
        run: cargo clippy --all-targets -- -D warnings

      - name: Tests
        run: cargo test

      - name: Build
        run: cargo build --release
```

</details>

<details>
<summary><code>.github/workflows/release.yml</code> &mdash; 238 lines</summary>

```yaml
# Builds portable Windows and Linux binaries and publishes them as a GitHub release.
#
# Run it manually: Actions -> Release -> Run workflow.
# The tag defaults to v<version from Cargo.toml>; leave the input empty for that.
# Re-running with the same tag updates the release and replaces the assets.

name: Release

on:
  workflow_dispatch:
    inputs:
      tag:
        description: "Release tag (empty = v<Cargo.toml version>)"
        required: false
        type: string
        default: ""
      draft:
        description: "Create the release as a draft"
        required: false
        type: boolean
        default: false
      prerelease:
        description: "Mark the release as a pre-release"
        required: false
        type: boolean
        default: false

permissions:
  contents: read

concurrency:
  group: release
  cancel-in-progress: false

env:
  CARGO_TERM_COLOR: always

jobs:
  meta:
    name: Version
    runs-on: ubuntu-latest
    outputs:
      version: ${{ steps.meta.outputs.version }}
      tag: ${{ steps.meta.outputs.tag }}
    steps:
      - uses: actions/checkout@v4

      - name: Read version and tag
        id: meta
        shell: bash
        env:
          INPUT_TAG: ${{ inputs.tag }}
        run: |
          set -euo pipefail
          version="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -n 1)"
          if [ -z "$version" ]; then
            echo "::error::could not read the version from Cargo.toml"
            exit 1
          fi

          tag="${INPUT_TAG:-}"
          if [ -z "$tag" ]; then
            tag="v${version}"
          fi
          if [ "$tag" != "v${version}" ]; then
            echo "::warning::tag '$tag' does not match the Cargo.toml version 'v${version}'"
          fi

          echo "version=${version}" >> "$GITHUB_OUTPUT"
          echo "tag=${tag}" >> "$GITHUB_OUTPUT"
          echo "Building version ${version} as ${tag}"

  windows:
    name: Windows x86_64
    needs: meta
    runs-on: windows-latest
    timeout-minutes: 30
    env:
      # Self-contained executable: no Visual C++ redistributable needed.
      RUSTFLAGS: -C target-feature=+crt-static
    steps:
      - uses: actions/checkout@v4

      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: x86_64-pc-windows-msvc

      - uses: Swatinem/rust-cache@v2

      - name: Test
        run: cargo test --release --all-targets --locked

      - name: Build
        run: cargo build --release --locked

      - name: Smoke test
        run: .\target\release\quick-display-manager.exe --version

      - name: Package
        shell: pwsh
        env:
          VERSION: ${{ needs.meta.outputs.version }}
        run: |
          $ErrorActionPreference = "Stop"
          New-Item -ItemType Directory -Force -Path dist | Out-Null
          Copy-Item "target/release/quick-display-manager.exe" "dist/"
          Copy-Item "LICENSE" "dist/"
          Copy-Item "README.md" "dist/"

          $zip = "quick-display-manager-${env:VERSION}-windows-x86_64.zip"
          Compress-Archive -Path "dist/*" -DestinationPath $zip -Force
          Write-Output "Packaged $zip ($((Get-Item $zip).Length) bytes)"

      - uses: actions/upload-artifact@v4
        with:
          name: windows-x86_64
          path: quick-display-manager-*-windows-x86_64.zip
          if-no-files-found: error

  linux:
    name: Linux x86_64
    needs: meta
    # 22.04 keeps the glibc requirement low; move to ubuntu-latest when it retires.
    runs-on: ubuntu-22.04
    timeout-minutes: 30
    steps:
      - uses: actions/checkout@v4

      - uses: dtolnay/rust-toolchain@stable

      - uses: Swatinem/rust-cache@v2

      - name: Test
        run: cargo test --release --all-targets --locked

      - name: Build
        run: cargo build --release --locked

      - name: Smoke test
        run: ./target/release/quick-display-manager --version

      - name: Package
        env:
          VERSION: ${{ needs.meta.outputs.version }}
        run: |
          set -euo pipefail
          mkdir -p dist
          cp target/release/quick-display-manager dist/
          cp LICENSE README.md dist/
          tar -czf "quick-display-manager-${VERSION}-linux-x86_64.tar.gz" \
            -C dist quick-display-manager LICENSE README.md
          ls -lh quick-display-manager-${VERSION}-linux-x86_64.tar.gz

      - uses: actions/upload-artifact@v4
        with:
          name: linux-x86_64
          path: quick-display-manager-*-linux-x86_64.tar.gz
          if-no-files-found: error

  publish:
    name: Publish release
    needs: [meta, windows, linux]
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - uses: actions/download-artifact@v4
        with:
          pattern: "*"
          path: dist
          merge-multiple: true

      - name: Checksums
        working-directory: dist
        run: |
          set -euo pipefail
          sha256sum * > SHA256SUMS
          cat SHA256SUMS

      - name: Job summary
        working-directory: dist
        run: |
          set -euo pipefail
          {
            echo "## Release ${{ needs.meta.outputs.tag }}"
            echo
            echo "| File | Size |"
            echo "|---|---|"
            for file in *.zip *.tar.gz; do
              [ -e "$file" ] || continue
              printf '| `%s` | %s |\n' "$file" "$(du -h "$file" | cut -f1)"
            done
          } >> "$GITHUB_STEP_SUMMARY"

      - name: Publish
        uses: softprops/action-gh-release@v2
        with:
          tag_name: ${{ needs.meta.outputs.tag }}
          target_commitish: ${{ github.sha }}
          name: Quick Display Manager ${{ needs.meta.outputs.version }}
          draft: ${{ inputs.draft }}
          prerelease: ${{ inputs.prerelease }}
          files: dist/*
          fail_on_unmatched_files: true
          overwrite_files: true
          body: |
            Portable builds of Quick Display Manager **${{ needs.meta.outputs.version }}**.

            ### Windows

            1. Download `quick-display-manager-${{ needs.meta.outputs.version }}-windows-x86_64.zip`.
            2. Extract it and run `quick-display-manager.exe`.
               No installer, no admin rights; it detaches from the console and lives in the tray.

            The executable is not code-signed, so Windows SmartScreen may show a warning.

            ### Linux

            ```bash
            tar -xzf quick-display-manager-${{ needs.meta.outputs.version }}-linux-x86_64.tar.gz
            ./quick-display-manager
            ```

            Requires `xrandr` (X11), `wlr-randr` (wlroots Wayland) or `kscreen-doctor`
            (KDE Plasma). Global hotkeys are not available under Wayland; the tray menu works.

            ### Checksums

            Download `SHA256SUMS` next to the archives and verify:

            ```bash
            sha256sum -c SHA256SUMS
            ```

            See the repository's `README.md` for hotkeys and configuration, and `PROJECT.md`
            for the full documentation.
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

</details>

<details>
<summary><code>.gitignore</code> &mdash; 1 lines</summary>

```text
/target
```

</details>

<details>
<summary><code>LICENSE</code> &mdash; 21 lines</summary>

```text
MIT License

Copyright (c) 2026 Quick Display Manager contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>

---

_End of document. Generated from the repository for version 0.1.0 on 2026-11-17._
