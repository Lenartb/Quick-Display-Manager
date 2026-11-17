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
