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
