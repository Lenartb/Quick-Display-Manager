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
