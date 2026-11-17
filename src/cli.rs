//! Command line handling. The tray is the default mode; the flags are for scripting and
//! for figuring out which monitor id to put in the configuration file.

use crate::model::Command;
use crate::{APP_TITLE, VERSION};

/// What the user asked for on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    /// No arguments: run the tray utility.
    Tray,
    Help,
    Version,
    /// Print the monitors, their ids and the resolved hotkeys.
    List,
    /// Print the configuration file path.
    ConfigPath,
    /// Open the configuration folder and print the file path.
    OpenConfig,
    /// Ask a running tray instance to exit.
    QuitRunning,
    /// Perform one action and exit.
    Run(CliCommand),
}

/// One-shot display action requested from the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    On(String),
    Off(String),
    Toggle(String),
    OffOthers,
    OnAll,
}

pub fn help() -> String {
    format!(
        "{APP_TITLE} {VERSION} — switch monitors on and off without opening display settings\n\
         \n\
         USAGE:\n\
         \x20   quick-display-manager                  run in the system tray (default)\n\
         \x20   quick-display-manager --list           list displays, ids and hotkeys\n\
         \x20   quick-display-manager --on <MATCH>     switch a display on\n\
         \x20   quick-display-manager --off <MATCH>    switch a display off\n\
         \x20   quick-display-manager --toggle <MATCH> toggle a display\n\
         \x20   quick-display-manager --off-others     switch off every display but the primary\n\
         \x20   quick-display-manager --on-all         switch every display on\n\
         \x20   quick-display-manager --config-path    print the configuration file path\n\
         \x20   quick-display-manager --open-config    open the configuration folder\n\
         \x20   quick-display-manager --quit           stop the tray instance that is running\n\
         \x20   quick-display-manager --help           show this help\n\
         \x20   quick-display-manager --version        show the version\n\
         \n\
         MATCH is compared case-insensitively with a display name or id; a substring is\n\
         enough, for example `--off dell`. Quoting keeps names with spaces together.\n\
         \n\
         In tray mode, use the tray menu or the global hotkeys from the configuration\n\
         file. `--list` shows which hotkey is bound to which display.\n"
    )
}

/// Parse the command line (without the program name).
pub fn parse(args: &[String]) -> Result<Cli, String> {
    if args.is_empty() {
        return Ok(Cli::Tray);
    }

    // A single informational flag is enough to leave tray mode.
    if let Some(first) = args.first() {
        match first.as_str() {
            "-h" | "--help" | "help" => return precedence(&args[1..], Cli::Help),
            "-V" | "--version" | "version" => return precedence(&args[1..], Cli::Version),
            "-l" | "--list" => return precedence(&args[1..], Cli::List),
            "--config-path" => return precedence(&args[1..], Cli::ConfigPath),
            "--open-config" => return precedence(&args[1..], Cli::OpenConfig),
            "--quit" => return precedence(&args[1..], Cli::QuitRunning),
            _ => {}
        }
    }

    let (flag, rest) = match args.split_first() {
        Some(pair) => pair,
        None => return Ok(Cli::Tray),
    };
    let one_arg = |rest: &[String]| -> Result<String, String> {
        match rest {
            [value] => Ok(value.clone()),
            [] => Err(format!(
                "`{flag}` needs a monitor name or id, e.g. `{flag} dell`"
            )),
            _ => Err(format!(
                "`{flag}` accepts exactly one monitor name or id (quote names with spaces)"
            )),
        }
    };

    let command = match flag.as_str() {
        "--on" => CliCommand::On(one_arg(rest)?),
        "--off" => CliCommand::Off(one_arg(rest)?),
        "--toggle" => CliCommand::Toggle(one_arg(rest)?),
        "--off-others" => CliCommand::OffOthers,
        "--on-all" => CliCommand::OnAll,
        other => return Err(format!("unknown argument `{other}`; try `--help`")),
    };
    if !rest.is_empty() && matches!(command, CliCommand::OffOthers | CliCommand::OnAll) {
        return Err(format!("`{flag}` does not take an argument"));
    }
    Ok(Cli::Run(command))
}

/// Informational flags win, but a stray argument is still an error.
fn precedence(rest: &[String], cli: Cli) -> Result<Cli, String> {
    match rest.first() {
        None => Ok(cli),
        Some(extra) => Err(format!("unexpected argument `{extra}`")),
    }
}

/// Turn a CLI action into a [`Command`] once the displays are known.
pub fn command_for(
    action: &CliCommand,
    displays: &[crate::display::Display],
) -> Result<Command, String> {
    match action {
        CliCommand::OffOthers => Ok(Command::TurnOffOthers),
        CliCommand::OnAll => Ok(Command::TurnOnAll),
        CliCommand::On(matcher) | CliCommand::Off(matcher) | CliCommand::Toggle(matcher) => {
            let display = crate::display::find(displays, matcher)
                .ok_or_else(|| format!("no display matches `{matcher}`; try `--list`"))?;
            // `On`/`Off` are expressed as a toggle only when a change is needed, so be
            // explicit here and let the caller decide.
            Ok(Command::ToggleDisplay(display.id.clone()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn no_arguments_means_tray_mode() {
        assert_eq!(parse(&[]).unwrap(), Cli::Tray);
    }

    #[test]
    fn parses_display_actions() {
        assert_eq!(
            parse(&args(&["--off", "dell"])).unwrap(),
            Cli::Run(CliCommand::Off("dell".into()))
        );
        assert_eq!(
            parse(&args(&["--on-all"])).unwrap(),
            Cli::Run(CliCommand::OnAll)
        );
        assert_eq!(parse(&args(&["--list"])).unwrap(), Cli::List);
    }

    #[test]
    fn rejects_missing_arguments_and_unknown_flags() {
        assert!(parse(&args(&["--off"])).is_err());
        assert!(parse(&args(&["--off", "a", "b"])).is_err());
        assert!(parse(&args(&["--frobnicate"])).is_err());
        assert!(parse(&args(&["--list", "extra"])).is_err());
        assert!(parse(&args(&["--on-all", "extra"])).is_err());
    }

    #[test]
    fn help_mentions_every_flag() {
        let text = help();
        for flag in [
            "--list",
            "--on",
            "--off",
            "--toggle",
            "--off-others",
            "--on-all",
            "--config-path",
            "--open-config",
            "--quit",
        ] {
            assert!(text.contains(flag), "help is missing {flag}");
        }
    }
}
