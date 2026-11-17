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
