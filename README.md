<div align="center">

# Quick Display Manager

**Switch external monitors on and off from the system tray — with global hotkeys.**

No Display Settings detour, no black screens, no lost window layout.

![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-0078D6?style=flat-square)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-green?style=flat-square)

</div>

---

Quick Display Manager is a small Rust utility that sits in the notification area and does one
job well: turning monitors on and off. One click in the tray or one global hotkey, instead of
opening Display Settings, selecting a monitor, choosing *Extend*/*Disconnect* and confirming.

It remembers each monitor's exact mode — resolution, refresh rate, rotation and desktop
position — so a 4K TV or a portrait display comes back exactly where it was. And it refuses to
do anything that would leave you staring at a black screen.

## Features

- **One hotkey per monitor**, plus "turn off other displays" and "turn on all displays".
- **Tray menu with live state** — checkmarks for every monitor, hotkey hints, start-at-login toggle.
- **Exact restore** — resolution, refresh rate, orientation (portrait included) and position.
- **Safe by design** — never switches off the primary display or the last display that is on.
- **Display list straight from the OS** — on Windows it comes from the display manager (CCD),
  so switched-off monitors are still listed with their names and hotkeys.
- **Stable rules** — hotkeys match monitors by name or device path, so they survive reboots,
  re-plugging and displays that are currently off.
- **Start at login** — one menu click, no Task Scheduler or autostart files to edit.
- **Scriptable** — a small CLI for listing and switching displays.
- **No C dependencies** — Win32 on Windows; existing desktop tools on Linux.
- **Tests included** — the shared logic (hotkey parsing, config, menu layout, safety guards) is
  covered by unit tests.
- **Runs quietly for weeks** — bounded memory/handles, a rotating log, helper processes
  reaped, and the tray icon recovers after Explorer restarts.

## Demo

A typical tray menu on a three-monitor setup:

```text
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

Off monitors stay in the list (without a resolution), so one click or hotkey brings them back.
The tray icon dims when an external display is off.

## Install

Rust **1.85** or newer is required; there are no other build dependencies.

```bash
# clone or download this repository, then:
cd quick-display-manager
cargo build --release
```

Prebuilt binaries are attached to **Releases**: a portable Windows zip (static CRT, no
installer, no admin rights) and a Linux tarball, together with `SHA256SUMS`. The release
workflow is run manually from the Actions tab.

The binary is `target/release/quick-display-manager` (`quick-display-manager.exe` on Windows);
a release build is roughly 600 KB.

**Windows** — nothing else to install. Double-click the `.exe` or start it from a terminal; it
detaches from the console and shows the tray icon.

**Linux** — the utility drives the display tool of your session:

| Session                  | Needs                                              |
|--------------------------|----------------------------------------------------|
| X11                      | `xrandr` (`x11-xserver-utils` on Debian/Ubuntu)    |
| wlroots Wayland          | `wlr-randr`                                        |
| KDE Plasma (Wayland/X11) | `kscreen-doctor` (`kscreen` package)               |

Notifications use `notify-send` when available.

Optionally install it into `PATH`:

```bash
cargo install --path .
```

## Usage

Start it once:

```bash
quick-display-manager
```

On first run a commented configuration file is created and every non-primary monitor gets a
hotkey (`Ctrl+Alt+1`, `Ctrl+Alt+2`, …).

### Default hotkeys

| Hotkey             | Action                                        |
|--------------------|-----------------------------------------------|
| `Ctrl+Alt+1` … `8` | Toggle that monitor                           |
| `Ctrl+Alt+0`       | Turn off every display except the primary one |
| `Ctrl+Alt+Shift+0` | Turn every connected display back on          |

All of them can be changed in the configuration file.

### Tray menu

- Displays show a checkmark while on, with resolution and hotkey.
- Click a display to toggle it. The primary display is shown but not clickable.
- **Edit Configuration** opens `config.toml` in your editor.
- **Open Configuration Folder** opens the folder in the foreground.
- **Reload Configuration** applies edits without restarting.
- Errors (a hotkey already taken, a mode Windows refuses, a monitor unplugged) appear as
  desktop notifications and are written to the log.

## Configuration

| Platform | Config file                                                          |
|----------|----------------------------------------------------------------------|
| Windows  | `%APPDATA%\quick-display-manager\config.toml`                        |
| Linux    | `$XDG_CONFIG_HOME/quick-display-manager/config.toml` (`~/.config/…`) |

`quick-display-manager --config-path` prints the exact path.

```toml
[general]
notify = true

[hotkeys]
turn_off_others = "Ctrl+Alt+0"
turn_on_all = "Ctrl+Alt+Shift+0"

[[display]]
# Case-insensitive substring of the name, exact name, or device path fragment.
match = "U2720Q"
hotkey = "Ctrl+Alt+1"
label = "Desk"          # optional menu label

[[display]]
match = "DISPLAY#PHL4184"
# No hotkey: the next free Ctrl+Alt+<n> is assigned.
```

Hotkeys are written as `Modifier+Modifier+Key`: `Ctrl`, `Alt`, `Shift`, `Super`/`Win`, plus
`A`–`Z`, `0`–`9`, `F1`–`F24` and the usual named keys. At least one of Ctrl, Alt or Super is
required.

`--list` shows the exact names and device paths to use for `match`. A unique fragment of the
device path works too.

## Command line

| Command | What it does |
|---|---|
| `quick-display-manager` | Run in the system tray |
| `--list` | Print displays, ids, state, positions and hotkeys |
| `--on <MATCH>` / `--off <MATCH>` / `--toggle <MATCH>` | Switch one display |
| `--off-others` | Turn off every display except the primary |
| `--on-all` | Turn every display on |
| `--config-path` / `--open-config` | Show / open the configuration |
| `--quit` | Stop the running tray instance |
| `--help` / `--version` | Usage and version |

```bash
quick-display-manager --off dell
quick-display-manager --on "Philips UHDTV"
quick-display-manager --on-all
```

## Platform support

| Session                   | Switching displays      | Global hotkeys         |
|---------------------------|-------------------------|------------------------|
| Windows                   | yes (Win32 GDI + CCD)   | yes (`RegisterHotKey`) |
| Linux, X11                | yes (`xrandr`)          | yes (X11 key grabs)    |
| Linux, wlroots Wayland    | yes (`wlr-randr`)       | no                     |
| Linux, KDE Plasma Wayland | yes (`kscreen-doctor`)  | no                     |
| Linux, GNOME Wayland      | no                      | no                     |

Wayland deliberately does not let applications grab global keys or switch outputs behind the
compositor's back. There the tray menu still works, and a startup notification says so. Bind
keys in the compositor to `quick-display-manager --toggle <display>` if you want shortcuts.

## How it works

```text
App (menu model · hotkey resolution · safety guards)
 ├─ DisplayControl  → Windows: CCD + GDI   | Linux: xrandr / wlr-randr / kscreen-doctor
 ├─ Autostart       → HKCU\…\Run           | XDG autostart
 └─ Shell           → Win32 tray + hotkeys | StatusNotifierItem + X11 grabs
```

The application logic has no OS calls; each platform implements three small traits for the
tray, hotkeys and display switching. A worker thread executes commands and polls the display
state every 5 seconds, while the platform event loop stays on the main thread.

On Windows, the monitor list and all switching go through the Windows display manager
(`QueryDisplayConfig` / `SetDisplayConfig`), including switched-off monitors. Switching off
saves that specific monitor's source and signal mode; switching on replays it for the same
target, so a transient `\\.\DISPLAYn` name can never put a mode on the wrong panel.

A named mutex keeps a single tray instance. Logs are written to
`%LOCALAPPDATA%\quick-display-manager\` on Windows and
`$XDG_STATE_HOME/quick-display-manager/` on Linux.

Designed to run unattended for weeks: the log rotates at 1 MiB, the update queue is
bounded, helper processes are reaped (with a timeout), and the tray icon is re-registered
when Explorer restarts. Measured on Windows 11 with three monitors: about **2 MB private
memory**, **13 MB working set**, **under 0.01 % of one core** while idle; handle, GDI and
USER object counts stayed flat across 150 menu opens and repeated display toggles.

## Development

```bash
cargo test                                  # 46 unit tests
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
cargo build --release

# type-check and lint the Linux code from another host:
cargo check  --target x86_64-unknown-linux-gnu --all-targets
cargo clippy --target x86_64-unknown-linux-gnu --all-targets -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs formatting, clippy, tests and a release build on Windows
and Linux.

## Documentation

- **[PROJECT.md](PROJECT.md)** — the complete reference: every design detail, file layout,
  troubleshooting, verification notes, and the full source code of every file embedded as an
  appendix.
- `quick-display-manager --help` — command line reference.
- The configuration file itself is commented.

## Limitations

- Global hotkeys are unavailable on Wayland (compositor limitation); use the tray menu or
  compositor key bindings.
- GNOME Wayland does not expose a way to switch outputs to third-party tools.
- The primary display and the last enabled display are deliberately protected from being
  switched off.

## License

MIT — see [LICENSE](LICENSE).
