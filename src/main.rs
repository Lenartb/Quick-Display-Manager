//! Command line entry point and tray bootstrap.

use std::sync::mpsc;
use std::time::Duration;

use quick_display_manager::app::App;
use quick_display_manager::cli::{self, Cli, CliCommand};
use quick_display_manager::display;
use quick_display_manager::logging;
use quick_display_manager::model::{Command, Event, Update};
use quick_display_manager::{autostart, paths, shell, APP_TITLE, VERSION};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{APP_TITLE}: {err}");
            1
        }
    };
    std::process::exit(code);
}

fn run(args: &[String]) -> Result<i32, String> {
    let cli = cli::parse(args)?;

    match cli {
        Cli::Help => {
            print!("{}", cli::help());
            return Ok(0);
        }
        Cli::Version => {
            println!("{APP_TITLE} {VERSION}");
            return Ok(0);
        }
        Cli::ConfigPath => {
            println!("{}", paths::config_path().display());
            return Ok(0);
        }
        Cli::QuitRunning => {
            return match shell::quit_running_instance()? {
                true => {
                    println!("{APP_TITLE} is shutting down");
                    Ok(0)
                }
                false => {
                    println!("{APP_TITLE} is not running");
                    Ok(0)
                }
            };
        }
        _ => {}
    }

    let tray_mode = cli == Cli::Tray;
    if tray_mode {
        // Windows gives console applications a console window; the tray does not need it.
        shell::hide_console();
        // Only the long-running instance keeps a log file. One-shot CLI calls print to
        // the terminal, and avoiding extra writers keeps log rotation simple.
        if let Some(path) = logging::init(None) {
            log::debug!("logging to {}", path.display());
        }
    }

    let mut app = App::load(
        display::backend(),
        autostart::backend(),
        paths::config_path(),
    );

    match cli {
        Cli::List => {
            print_list(&app);
            Ok(0)
        }
        Cli::Run(action) => run_action(&mut app, &action),
        Cli::OpenConfig => {
            println!("Configuration file: {}", app.config_path().display());
            match app.execute(&Command::OpenConfigFolder) {
                Some(notice) if notice.error => {
                    eprintln!("{}", notice.text);
                    Ok(1)
                }
                _ => Ok(0),
            }
        }
        _ => run_tray(app),
    }
}

fn run_tray(app: App) -> Result<i32, String> {
    let (event_tx, event_rx) = mpsc::channel::<Event>();
    let (update_tx, update_rx) = mpsc::channel::<Update>();

    let options = shell::ShellOptions {
        model: app.ui_model(),
        bindings: app.bindings().to_vec(),
        events: event_tx,
    };
    let shell = shell::create(options)?;

    let worker = std::thread::Builder::new()
        .name("app-worker".to_string())
        .spawn(move || worker(app, event_rx, update_tx))
        .map_err(|err| format!("could not start the application thread: {err}"))?;

    let result = shell::run(shell, update_rx);
    let _ = worker.join();
    result.map(|_| 0)
}

/// Owns the application state and applies commands coming from the tray and hotkeys.
fn worker(mut app: App, events: mpsc::Receiver<Event>, updates: mpsc::Sender<Update>) {
    log::info!(
        "running with {} display(s), {} hotkey(s), backend `{}`",
        app.displays().len(),
        app.bindings().len(),
        app.backend_name()
    );
    if let Some(notice) = app.startup_notice() {
        let _ = updates.send(Update::Notify(notice));
    }

    let mut bindings = app.bindings().to_vec();
    loop {
        match events.recv_timeout(Duration::from_secs(5)) {
            Ok(Event::Command(Command::Quit)) => {
                log::info!("quit requested");
                let _ = updates.send(Update::Quit);
                return;
            }
            Ok(Event::Command(command)) => {
                log::debug!("command: {command:?}");
                let notice = app.execute(&command);
                let _ = updates.send(Update::Model(app.ui_model()));
                if app.bindings() != bindings.as_slice() {
                    bindings = app.bindings().to_vec();
                    let _ = updates.send(Update::Bindings(bindings.clone()));
                }
                if let Some(notice) = notice {
                    if notice.error || app.notify_enabled() {
                        let _ = updates.send(Update::Notify(notice));
                    }
                }
            }
            Ok(Event::Notice(notice)) => {
                let _ = updates.send(Update::Notify(notice));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Catches monitors that were plugged in or switched by another program.
                if app.refresh() {
                    let _ = updates.send(Update::Model(app.ui_model()));
                    if app.bindings() != bindings.as_slice() {
                        bindings = app.bindings().to_vec();
                        let _ = updates.send(Update::Bindings(bindings.clone()));
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn run_action(app: &mut App, action: &CliCommand) -> Result<i32, String> {
    let command = match action {
        CliCommand::OffOthers => Command::TurnOffOthers,
        CliCommand::OnAll => Command::TurnOnAll,
        CliCommand::On(matcher) | CliCommand::Off(matcher) | CliCommand::Toggle(matcher) => {
            let display = display::find(app.displays(), matcher)
                .ok_or_else(|| format!("no display matches `{matcher}`; try `--list`"))?;
            let wanted = match action {
                CliCommand::On(_) => Some(true),
                CliCommand::Off(_) => Some(false),
                _ => None,
            };
            if let Some(wanted) = wanted {
                if display.enabled == wanted {
                    println!(
                        "{} is already {}",
                        display.name,
                        if wanted { "on" } else { "off" }
                    );
                    return Ok(0);
                }
            }
            Command::ToggleDisplay(display.id.clone())
        }
    };

    match app.execute(&command) {
        Some(notice) if notice.error => {
            eprintln!("{}", notice.text);
            Ok(1)
        }
        Some(notice) => {
            println!("{}", notice.text);
            Ok(0)
        }
        None => Ok(0),
    }
}

fn print_list(app: &App) {
    println!("Backend: {}", app.backend_name());
    println!("Config:  {}", app.config_path().display());
    println!();

    if app.displays().is_empty() {
        println!("No displays were reported by the backend.");
    }
    for display in app.displays() {
        println!("  {}", display.name);
        println!("    id     {}", display.id);
        println!("    state  {}", display.describe());
        if let Some(binding) = app
            .bindings()
            .iter()
            .find(|binding| binding.command == Command::ToggleDisplay(display.id.clone()))
        {
            println!("    hotkey {}", binding.hotkey);
        }
    }

    println!();
    println!("Hotkeys:");
    if app.bindings().is_empty() {
        println!("  (none)");
    }
    for binding in app.bindings() {
        let action = match &binding.command {
            Command::ToggleDisplay(id) => app
                .displays()
                .iter()
                .find(|display| &display.id == id)
                .map(|display| format!("toggle {}", display.name))
                .unwrap_or_else(|| format!("toggle {id}")),
            Command::TurnOffOthers => "turn off other displays".to_string(),
            Command::TurnOnAll => "turn on all displays".to_string(),
            other => format!("{other:?}"),
        };
        println!("  {:<18} {action}", binding.hotkey.to_string());
    }

    let problems = app.problems();
    if !problems.is_empty() {
        println!();
        println!("Warnings:");
        for problem in problems {
            println!("  - {problem}");
        }
    }
}
