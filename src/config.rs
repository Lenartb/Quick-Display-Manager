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
