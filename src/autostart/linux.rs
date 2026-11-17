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
