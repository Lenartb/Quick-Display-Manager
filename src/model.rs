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
