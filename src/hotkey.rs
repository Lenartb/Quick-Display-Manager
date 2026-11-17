//! Platform independent hotkey description and parser.
//!
//! A hotkey is written as `Modifier+Modifier+Key`, for example `Ctrl+Alt+2` or
//! `Super+Shift+F9`. The same [`Hotkey`] value is translated to a virtual-key code on
//! Windows and to an X11 key symbol on Linux, so the configuration file is portable.

use std::fmt;
use std::str::FromStr;

/// Modifier keys held together with the actual key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows/Command/Meta key.
    pub sup: bool,
}

impl Modifiers {
    /// True when at least one "real" modifier is set. Shift on its own is not enough:
    /// binding plain letters would shadow normal typing everywhere.
    pub fn is_binding_modifier(&self) -> bool {
        self.ctrl || self.alt || self.sup
    }
}

impl fmt::Display for Modifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.sup {
            parts.push("Super");
        }
        f.write_str(&parts.join("+"))
    }
}

/// Keys that are not a letter, a digit or a function key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NamedKey {
    Enter,
    Escape,
    Space,
    Tab,
    Backspace,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    PrintScreen,
}

impl NamedKey {
    fn parse(token: &str) -> Option<Self> {
        match token {
            "enter" | "return" => Some(Self::Enter),
            "esc" | "escape" => Some(Self::Escape),
            "space" | "spacebar" => Some(Self::Space),
            "tab" => Some(Self::Tab),
            "backspace" | "bksp" => Some(Self::Backspace),
            "insert" | "ins" => Some(Self::Insert),
            "delete" | "del" => Some(Self::Delete),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            "pageup" | "pgup" | "prior" => Some(Self::PageUp),
            "pagedown" | "pgdn" | "next" => Some(Self::PageDown),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            "printscreen" | "prtsc" | "snapshot" => Some(Self::PrintScreen),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enter => "Enter",
            Self::Escape => "Escape",
            Self::Space => "Space",
            Self::Tab => "Tab",
            Self::Backspace => "Backspace",
            Self::Insert => "Insert",
            Self::Delete => "Delete",
            Self::Home => "Home",
            Self::End => "End",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Up => "Up",
            Self::Down => "Down",
            Self::PrintScreen => "PrintScreen",
        }
    }
}

/// The non-modifier part of a hotkey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// `A`–`Z` or `0`–`9`, stored uppercase.
    Char(char),
    /// `F1`–`F24`.
    Function(u8),
    Named(NamedKey),
}

impl Key {
    fn parse(token: &str) -> Option<Self> {
        if token.chars().count() == 1 {
            let c = token.chars().next()?;
            if c.is_ascii_alphanumeric() {
                return Some(Self::Char(c.to_ascii_uppercase()));
            }
        }
        let upper = token.to_ascii_uppercase();
        if let Some(digits) = upper.strip_prefix('F') {
            if let Ok(n) = digits.parse::<u8>() {
                if (1..=24).contains(&n) {
                    return Some(Self::Function(n));
                }
            }
        }
        NamedKey::parse(&token.to_ascii_lowercase()).map(Self::Named)
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{c}"),
            Self::Function(n) => write!(f, "F{n}"),
            Self::Named(n) => f.write_str(n.as_str()),
        }
    }
}

/// A complete key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub mods: Modifiers,
    pub key: Key,
}

impl Hotkey {
    pub fn new(mods: Modifiers, key: Key) -> Self {
        Self { mods, key }
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.mods.ctrl && !self.mods.alt && !self.mods.shift && !self.mods.sup {
            return write!(f, "{}", self.key);
        }
        write!(f, "{}+{}", self.mods, self.key)
    }
}

impl FromStr for Hotkey {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let raw = s.trim();
        if raw.is_empty() {
            return Err("hotkey is empty".to_string());
        }
        let tokens: Vec<&str> = raw.split('+').map(str::trim).collect();
        if tokens.iter().any(|t| t.is_empty()) {
            return Err(format!(
                "`{raw}` contains an empty key, use e.g. `Ctrl+Alt+1`"
            ));
        }

        let mut mods = Modifiers::default();
        for token in &tokens[..tokens.len() - 1] {
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "option" | "opt" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" | "win" | "windows" | "cmd" | "command" | "meta" => mods.sup = true,
                other => return Err(format!("`{other}` is not a modifier in `{raw}`")),
            }
        }

        let key_token = tokens[tokens.len() - 1];
        let key = Key::parse(key_token)
            .ok_or_else(|| format!("`{key_token}` is not a supported key in `{raw}`"))?;

        if !mods.is_binding_modifier() {
            return Err(format!(
                "`{raw}` needs at least one of Ctrl, Alt or Super so it does not shadow normal typing"
            ));
        }

        Ok(Self { mods, key })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Hotkey {
        s.parse().unwrap()
    }

    #[test]
    fn parses_digits_and_letters() {
        let hk = parse("Ctrl+Alt+2");
        assert!(hk.mods.ctrl && hk.mods.alt && !hk.mods.shift && !hk.mods.sup);
        assert_eq!(hk.key, Key::Char('2'));
        assert_eq!(parse("super+shift+d").key, Key::Char('D'));
    }

    #[test]
    fn parses_function_and_named_keys() {
        assert_eq!(parse("Ctrl+F12").key, Key::Function(12));
        assert_eq!(parse("Alt+PageDown").key, Key::Named(NamedKey::PageDown));
        assert_eq!(
            parse("Ctrl+Alt+PrintScreen").key,
            Key::Named(NamedKey::PrintScreen)
        );
    }

    #[test]
    fn accepts_alternative_modifier_names() {
        let hk = parse("Control+Option+Meta+1");
        assert!(hk.mods.ctrl && hk.mods.alt && hk.mods.sup);
        assert_eq!(format!("{hk}"), "Ctrl+Alt+Super+1");
    }

    #[test]
    fn round_trips_through_display() {
        for text in [
            "Ctrl+Alt+1",
            "Shift+Super+F9",
            "Ctrl+Alt+Shift+0",
            "Alt+PrintScreen",
        ] {
            assert_eq!(parse(text).to_string(), text);
        }
    }

    #[test]
    fn rejects_unsafe_or_nonsense_combinations() {
        assert!("F5".parse::<Hotkey>().is_err());
        assert!("Shift+1".parse::<Hotkey>().is_err());
        assert!("Ctrl+Alt+Nope".parse::<Hotkey>().is_err());
        assert!("Hyper+1".parse::<Hotkey>().is_err());
        assert!("".parse::<Hotkey>().is_err());
        assert!("Ctrl+Alt+F25".parse::<Hotkey>().is_err());
    }

    #[test]
    fn shift_only_is_not_a_binding_modifier() {
        assert!(!Modifiers {
            shift: true,
            ..Default::default()
        }
        .is_binding_modifier());
        assert!(Modifiers {
            alt: true,
            ..Default::default()
        }
        .is_binding_modifier());
    }
}
