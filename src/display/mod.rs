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
