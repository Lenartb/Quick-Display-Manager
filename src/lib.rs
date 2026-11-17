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
