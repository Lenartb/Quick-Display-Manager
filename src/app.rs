//! Application logic shared by every platform.
//!
//! Everything that is worth testing lives here: which displays a hotkey maps to, what
//! the tray menu looks like, and the safety rules that stop the user from switching off
//! the only screen that is on.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::autostart::Autostart;
use crate::config::{self, Config};
use crate::display::{self, Display, DisplayControl};
use crate::hotkey::Hotkey;
use crate::model::{Command, HotkeyBinding, MenuItem, Notice, UiModel};
use crate::APP_TITLE;

pub struct App {
    control: Box<dyn DisplayControl>,
    autostart: Box<dyn Autostart>,
    config: Config,
    config_path: PathBuf,
    displays: Vec<Display>,
    bindings: Vec<HotkeyBinding>,
    autostart_enabled: bool,
    config_problems: Vec<String>,
    binding_problems: Vec<String>,
}

impl App {
    /// Load the configuration, enumerate the monitors and resolve the hotkeys.
    ///
    /// This never fails: problems are collected and reported through [`App::problems`].
    pub fn load(
        control: Box<dyn DisplayControl>,
        autostart: Box<dyn Autostart>,
        config_path: PathBuf,
    ) -> Self {
        let mut config_problems = Vec::new();
        let displays = match control.list() {
            Ok(list) => list,
            Err(err) => {
                config_problems.push(format!("could not enumerate displays: {err}"));
                Vec::new()
            }
        };

        let loaded = config::load_or_create(&config_path, &displays);
        config_problems.extend(loaded.problems);

        let autostart_enabled = match autostart.enabled() {
            Ok(value) => value,
            Err(err) => {
                log::warn!("could not read the autostart setting: {err}");
                false
            }
        };

        let mut app = Self {
            control,
            autostart,
            config: loaded.config,
            config_path: loaded.path,
            displays,
            bindings: Vec::new(),
            autostart_enabled,
            config_problems,
            binding_problems: Vec::new(),
        };
        app.rebuild_bindings();
        app
    }

    pub fn backend_name(&self) -> &'static str {
        self.control.backend_name()
    }

    pub fn displays(&self) -> &[Display] {
        &self.displays
    }

    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn notify_enabled(&self) -> bool {
        self.config.general.notify
    }

    pub fn autostart_enabled(&self) -> bool {
        self.autostart_enabled
    }

    pub fn bindings(&self) -> &[HotkeyBinding] {
        &self.bindings
    }

    /// Every non-fatal problem collected so far, ready to be shown to the user.
    pub fn problems(&self) -> Vec<String> {
        let mut all = self.config_problems.clone();
        all.extend(self.binding_problems.iter().cloned());
        all
    }

    /// A single notification describing startup problems, if there are any.
    ///
    /// Creating the default configuration is intentionally not reported: it happens on
    /// the first run and is not an error.
    pub fn startup_notice(&self) -> Option<Notice> {
        let relevant: Vec<String> = self
            .problems()
            .into_iter()
            .filter(|problem| !problem.starts_with("created default configuration"))
            .collect();
        if relevant.is_empty() {
            None
        } else {
            Some(Notice::error(relevant.join("; ")))
        }
    }

    /// Re-enumerate the displays. Returns true when the set changed.
    pub fn refresh(&mut self) -> bool {
        match self.control.list() {
            Ok(list) => {
                if list == self.displays {
                    return false;
                }
                log::info!("display configuration changed ({} displays)", list.len());
                self.displays = list;
                self.rebuild_bindings();
                true
            }
            Err(err) => {
                log::warn!("could not enumerate displays: {err}");
                false
            }
        }
    }

    /// The tray menu for the current state.
    pub fn ui_model(&self) -> UiModel {
        let displays = &self.displays;
        let enabled_count = displays.iter().filter(|display| display.enabled).count();
        let mut items: Vec<MenuItem> = Vec::new();
        let mut used_labels: Vec<String> = Vec::new();

        for display in displays {
            let mut label = self.label_for(display);
            let duplicates = used_labels
                .iter()
                .filter(|existing| **existing == label)
                .count();
            used_labels.push(label.clone());
            if duplicates > 0 {
                label = format!("{label} ({})", duplicates + 1);
            }
            if let Some(resolution) = display.resolution() {
                label = format!("{label}  {resolution}");
            }
            if display.primary {
                label = format!("{label}  (primary)");
            }
            let only_display = display.enabled && enabled_count <= 1 && !display.primary;
            if only_display {
                label = format!("{label}  (only display)");
            }

            let command = Command::ToggleDisplay(display.id.clone());
            let accel = self.accel_for(&command);
            items.push(
                MenuItem::action(label, command)
                    .with_checked(display.enabled)
                    .with_enabled(!display.primary && !only_display)
                    .with_accel(accel),
            );
        }

        if !items.is_empty() {
            items.push(MenuItem::separator());
        }

        let others_on = displays.iter().filter(|d| d.enabled && !d.primary).count();
        items.push(
            MenuItem::action("Turn Off Other Displays", Command::TurnOffOthers)
                .with_enabled(others_on > 0 && enabled_count > others_on)
                .with_accel(self.accel_for(&Command::TurnOffOthers)),
        );
        items.push(
            MenuItem::action("Turn On All Displays", Command::TurnOnAll)
                .with_enabled(displays.iter().any(|d| !d.enabled))
                .with_accel(self.accel_for(&Command::TurnOnAll)),
        );
        items.push(MenuItem::separator());
        items.push(
            MenuItem::action("Start at Login", Command::ToggleAutostart)
                .with_checked(self.autostart_enabled),
        );
        items.push(MenuItem::action(
            "Reload Configuration",
            Command::ReloadConfig,
        ));
        items.push(MenuItem::action(
            "Edit Configuration",
            Command::OpenConfigFile,
        ));
        items.push(MenuItem::action(
            "Open Configuration Folder",
            Command::OpenConfigFolder,
        ));
        items.push(MenuItem::separator());
        items.push(MenuItem::action("Quit", Command::Quit));

        let mut tooltip = format!(
            "{APP_TITLE}\n{enabled_count} of {} displays on",
            displays.len()
        );
        if !self.problems().is_empty() {
            tooltip.push_str(" — configuration has warnings");
        }

        UiModel {
            tooltip,
            items,
            externals_off: displays.iter().any(|d| !d.enabled && !d.primary),
        }
    }

    /// Run a command. Returns a message for the user when there is something to say.
    pub fn execute(&mut self, command: &Command) -> Option<Notice> {
        match command {
            Command::ToggleDisplay(id) => self.toggle_display(id),
            Command::TurnOffOthers => self.turn_off_others(),
            Command::TurnOnAll => self.turn_on_all(),
            Command::ReloadConfig => Some(self.reload_config()),
            Command::ToggleAutostart => Some(self.toggle_autostart()),
            Command::OpenConfigFolder => {
                if let Some(dir) = self.config_path.parent() {
                    log::info!("opening configuration folder {}", dir.display());
                    if let Err(err) = open_in_file_manager(dir) {
                        return Some(Notice::error(err));
                    }
                }
                None
            }
            Command::OpenConfigFile => {
                let path = self.config_path.clone();
                log::info!("opening configuration file {}", path.display());
                if let Err(err) = open_in_file_manager(&path) {
                    return Some(Notice::error(err));
                }
                None
            }
            Command::Quit => None,
        }
    }

    fn enabled_count(&self) -> usize {
        self.displays.iter().filter(|d| d.enabled).count()
    }

    fn label_for(&self, display: &Display) -> String {
        self.config
            .displays
            .iter()
            .find(|rule| {
                rule.label.is_some()
                    && display::find(std::slice::from_ref(display), &rule.matcher).is_some()
            })
            .and_then(|rule| rule.label.clone())
            .unwrap_or_else(|| display.name.clone())
    }

    fn accel_for(&self, command: &Command) -> Option<String> {
        self.bindings
            .iter()
            .find(|binding| &binding.command == command)
            .map(|binding| binding.hotkey.to_string())
    }

    fn find_display(&self, id: &str) -> Option<Display> {
        self.displays
            .iter()
            .find(|display| display.id == id)
            .cloned()
    }

    fn toggle_display(&mut self, id: &str) -> Option<Notice> {
        let Some(display) = self.find_display(id) else {
            return Some(Notice::error("That display is no longer connected"));
        };
        let name = display.name.clone();
        let wanted = !display.enabled;

        if !wanted {
            if display.primary {
                return Some(Notice::error(format!(
                    "Not switching off {name}: it is the primary display. Make another display primary first."
                )));
            }
            if self.enabled_count() <= 1 {
                return Some(Notice::error(
                    "Not switching off the only display that is on.",
                ));
            }
        }

        let mut result = self.control.set_enabled(id, wanted);
        // A monitor node can take a moment to reappear after another display was
        // switched off, so retry before giving up.
        if result.is_err() && wanted {
            for _ in 0..3 {
                std::thread::sleep(Duration::from_millis(300));
                self.refresh();
                result = self.control.set_enabled(id, wanted);
                if result.is_ok() {
                    break;
                }
            }
        }

        match result {
            Ok(()) => {
                log::info!("{name}: switched {}", if wanted { "on" } else { "off" });
                self.refresh();
                Some(Notice::info(format!(
                    "{name} switched {}",
                    if wanted { "on" } else { "off" }
                )))
            }
            Err(err) => {
                log::error!("{name}: switch failed: {err}");
                self.refresh();
                Some(Notice::error(format!("Could not switch {name}: {err}")))
            }
        }
    }

    fn turn_off_others(&mut self) -> Option<Notice> {
        let targets: Vec<Display> = self
            .displays
            .iter()
            .filter(|display| display.enabled && !display.primary)
            .cloned()
            .collect();

        if targets.is_empty() {
            return Some(Notice::info("No other displays are on"));
        }
        if self.enabled_count() <= targets.len() {
            return Some(Notice::error(
                "Not switching off every display — at least one must stay on.",
            ));
        }

        let mut switched = 0usize;
        let mut failures = Vec::new();
        for target in &targets {
            match self.control.set_enabled(&target.id, false) {
                Ok(()) => switched += 1,
                Err(err) => {
                    log::error!("{}: switch off failed: {err}", target.name);
                    failures.push(format!("{}: {err}", target.name));
                }
            }
        }
        self.refresh();

        if failures.is_empty() {
            Some(Notice::info(format!(
                "Switched off {switched} display{}",
                if switched == 1 { "" } else { "s" }
            )))
        } else {
            Some(Notice::error(format!(
                "Could not switch off {}",
                failures.join("; ")
            )))
        }
    }

    fn turn_on_all(&mut self) -> Option<Notice> {
        if self.displays.iter().all(|display| display.enabled) {
            return Some(Notice::info("Every display is already on"));
        }

        let mut switched: Vec<String> = Vec::new();
        let mut errors: Vec<(String, String)> = Vec::new();

        // Windows can hide a monitor for a moment while the topology changes, so
        // repeat the pass until nothing new shows up.
        for round in 0..3 {
            if round > 0 {
                std::thread::sleep(Duration::from_millis(400));
                self.refresh();
            }
            let targets: Vec<Display> = self
                .displays
                .iter()
                .filter(|display| !display.enabled)
                .cloned()
                .collect();
            if targets.is_empty() {
                break;
            }

            let mut progressed = false;
            for target in &targets {
                match self.control.set_enabled(&target.id, true) {
                    Ok(()) => {
                        log::info!("{}: switched on", target.name);
                        if !switched.contains(&target.id) {
                            switched.push(target.id.clone());
                        }
                        progressed = true;
                    }
                    Err(err) => {
                        log::error!("{}: switch on failed: {err}", target.name);
                        errors.retain(|(id, _)| id != &target.id);
                        errors.push((target.id.clone(), format!("{}: {err}", target.name)));
                    }
                }
            }
            self.refresh();
            if !progressed {
                break;
            }
        }

        if errors.is_empty() {
            Some(Notice::info(format!(
                "Switched on {} display{}",
                switched.len(),
                if switched.len() == 1 { "" } else { "s" }
            )))
        } else {
            Some(Notice::error(format!(
                "Could not switch on {}",
                errors
                    .iter()
                    .map(|(_, message)| message.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            )))
        }
    }

    fn reload_config(&mut self) -> Notice {
        let path = self.config_path.clone();
        let parsed = std::fs::read_to_string(&path)
            .map_err(|err| format!("could not read {}: {err}", path.display()))
            .and_then(|text| {
                Config::parse(&text)
                    .map_err(|err| format!("{} is not valid TOML: {err}", path.display()))
            });

        match parsed {
            Ok(config) => {
                self.config = config;
                self.config_problems.clear();
                self.rebuild_bindings();
                log::info!("configuration reloaded from {}", path.display());
                let problems = self.problems();
                if problems.is_empty() {
                    Notice::info("Configuration reloaded")
                } else {
                    Notice::error(format!(
                        "Configuration reloaded with warnings: {}",
                        problems.join("; ")
                    ))
                }
            }
            Err(err) => {
                log::error!("configuration reload failed: {err}");
                self.config_problems = vec![err.clone()];
                self.rebuild_bindings();
                Notice::error(format!("{err}. Keeping the previous settings."))
            }
        }
    }

    fn toggle_autostart(&mut self) -> Notice {
        let wanted = !self.autostart_enabled;
        match self.autostart.set(wanted) {
            Ok(()) => {
                self.autostart_enabled = wanted;
                Notice::info(if wanted {
                    "Will start at login"
                } else {
                    "Will no longer start at login"
                })
            }
            Err(err) => {
                log::error!("could not change the autostart setting: {err}");
                Notice::error(format!("Could not change the autostart setting: {err}"))
            }
        }
    }

    /// Turn the configuration into concrete hotkey → display bindings.
    ///
    /// Rules whose display is not connected are kept in the file but left unbound, and
    /// missing hotkeys are filled in with the next free `Ctrl+Alt+<n>`.
    fn rebuild_bindings(&mut self) {
        let mut bindings: Vec<HotkeyBinding> = Vec::new();
        let mut problems: Vec<String> = Vec::new();
        let mut used: Vec<Hotkey> = Vec::new();
        let displays = self.displays.clone();

        for rule in &self.config.displays {
            let source = format!("display `{}`", rule.matcher);
            let hotkey = match rule.hotkey.as_deref() {
                Some(text) => match text.trim().parse::<Hotkey>() {
                    Ok(hotkey) => hotkey,
                    Err(err) => {
                        problems.push(format!("{source}: {err}"));
                        continue;
                    }
                },
                None => match next_free_hotkey(&used) {
                    Some(hotkey) => hotkey,
                    None => {
                        problems.push(format!("{source}: no free Ctrl+Alt+<n> shortcut left"));
                        continue;
                    }
                },
            };

            let Some(display) = display::find(&displays, &rule.matcher) else {
                log::debug!("{source}: no matching display is connected");
                continue;
            };
            let matching = displays
                .iter()
                .filter(|candidate| display::matches(candidate, &rule.matcher))
                .count();
            if matching > 1 {
                problems.push(format!(
                    "{source}: `{}` matches {matching} displays, using `{}` — use the device id to be precise",
                    rule.matcher, display.name
                ));
            }

            push_binding(
                &mut bindings,
                &mut problems,
                &mut used,
                hotkey,
                Command::ToggleDisplay(display.id.clone()),
                &source,
            );
        }

        let globals = [
            (
                &self.config.hotkeys.turn_off_others,
                Command::TurnOffOthers,
                "turn_off_others",
            ),
            (
                &self.config.hotkeys.turn_on_all,
                Command::TurnOnAll,
                "turn_on_all",
            ),
        ];
        for (text, command, name) in globals {
            let Some(text) = text else { continue };
            match text.trim().parse::<Hotkey>() {
                Ok(hotkey) => push_binding(
                    &mut bindings,
                    &mut problems,
                    &mut used,
                    hotkey,
                    command,
                    &format!("`{name}`"),
                ),
                Err(err) => problems.push(format!("`{name}`: {err}")),
            }
        }

        for problem in &problems {
            log::warn!("{problem}");
        }
        self.bindings = bindings;
        self.binding_problems = problems;
    }
}

fn push_binding(
    bindings: &mut Vec<HotkeyBinding>,
    problems: &mut Vec<String>,
    used: &mut Vec<Hotkey>,
    hotkey: Hotkey,
    command: Command,
    source: &str,
) {
    if used.contains(&hotkey) {
        problems.push(format!(
            "{source}: `{hotkey}` is already bound to another action; ignored"
        ));
        return;
    }
    used.push(hotkey);
    bindings.push(HotkeyBinding { hotkey, command });
}

fn next_free_hotkey(used: &[Hotkey]) -> Option<Hotkey> {
    (1..=9).find_map(|n| {
        format!("Ctrl+Alt+{n}")
            .parse::<Hotkey>()
            .ok()
            .filter(|hotkey| !used.contains(hotkey))
    })
}

#[cfg(windows)]
fn open_in_file_manager(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};

    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        // The tray menu currently owns the foreground. Without this, the shell opens
        // the folder behind the active window and it looks like nothing happened.
        let _ = AllowSetForegroundWindow(u32::MAX); // ASFW_ANY
    }

    // ShellExecute is the documented way to hand a path to the shell. Spawning
    // explorer.exe directly can fail silently, especially from a windowless process.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as isize;
    if code > 32 {
        log::info!("opened {} with the default handler", path.display());
        return Ok(());
    }

    log::warn!(
        "ShellExecuteW could not open {} (code {code}); trying explorer.exe",
        path.display()
    );
    let mut command = std::process::Command::new("explorer.exe");
    command.arg(path);
    crate::spawn::detached(&mut command)
        .map_err(|err| format!("could not open {}: {err}", path.display()))
}

#[cfg(target_os = "linux")]
fn open_in_file_manager(path: &Path) -> Result<(), String> {
    let mut last_error = String::new();
    for (program, prefix) in [("xdg-open", Vec::new()), ("gio", vec!["open"])] {
        let mut command = std::process::Command::new(program);
        command.args(&prefix).arg(path);
        match crate::spawn::detached(&mut command) {
            Ok(()) => return Ok(()),
            Err(err) => last_error = format!("{program}: {err}"),
        }
    }
    Err(format!("could not open {} ({last_error})", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autostart::Autostart;
    use crate::display::{Display, DisplayControl, DisplayError, Result as DisplayResult};
    use std::sync::{Arc, Mutex};

    struct FakeDisplays {
        displays: Arc<Mutex<Vec<Display>>>,
        fail_switch: bool,
    }

    impl DisplayControl for FakeDisplays {
        fn list(&self) -> DisplayResult<Vec<Display>> {
            Ok(self.displays.lock().unwrap().clone())
        }

        fn set_enabled(&self, id: &str, enabled: bool) -> DisplayResult<()> {
            if self.fail_switch {
                return Err(DisplayError::new("backend said no"));
            }
            let mut displays = self.displays.lock().unwrap();
            let display = displays
                .iter_mut()
                .find(|d| d.id == id)
                .ok_or_else(|| DisplayError::new("unknown display"))?;
            display.enabled = enabled;
            if enabled {
                display.width = 1920;
                display.height = 1080;
            } else {
                display.width = 0;
                display.height = 0;
            }
            Ok(())
        }

        fn backend_name(&self) -> &'static str {
            "fake"
        }
    }

    struct FakeAutostart {
        enabled: Arc<Mutex<bool>>,
    }

    impl Autostart for FakeAutostart {
        fn enabled(&self) -> Result<bool, String> {
            Ok(*self.enabled.lock().unwrap())
        }

        fn set(&self, enabled: bool) -> Result<(), String> {
            *self.enabled.lock().unwrap() = enabled;
            Ok(())
        }
    }

    fn display(id: &str, name: &str, enabled: bool, primary: bool) -> Display {
        Display {
            id: id.to_string(),
            name: name.to_string(),
            enabled,
            primary,
            width: if enabled { 1920 } else { 0 },
            height: if enabled { 1080 } else { 0 },
            x: 0,
            y: 0,
            device_name: id.to_string(),
        }
    }

    struct Fixture {
        app: App,
        displays: Arc<Mutex<Vec<Display>>>,
        autostart: Arc<Mutex<bool>>,
        dir: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn fixture(config: &str, displays: Vec<Display>, fail_switch: bool) -> Fixture {
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "qdm-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        if !config.is_empty() {
            std::fs::write(&path, config).unwrap();
        }

        let displays = Arc::new(Mutex::new(displays));
        let autostart = Arc::new(Mutex::new(false));
        let app = App::load(
            Box::new(FakeDisplays {
                displays: displays.clone(),
                fail_switch,
            }),
            Box::new(FakeAutostart {
                enabled: autostart.clone(),
            }),
            path,
        );
        Fixture {
            app,
            displays,
            autostart,
            dir,
        }
    }

    fn labels(app: &App) -> Vec<String> {
        app.ui_model()
            .items
            .iter()
            .filter(|i| !i.is_separator())
            .map(|i| i.label.clone())
            .collect()
    }

    #[test]
    fn creates_a_config_file_on_first_run() {
        let f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        assert!(f.app.config_path().exists());
        let config = std::fs::read_to_string(f.app.config_path()).unwrap();
        assert!(config.contains("[[display]]"));
        assert!(config.contains("match = \"Dell\""));
        assert_eq!(
            f.app.bindings().len(),
            3,
            "one display plus two global hotkeys"
        );
        assert!(f
            .app
            .bindings()
            .iter()
            .any(|b| b.command == Command::ToggleDisplay("2".into())));
    }

    #[test]
    fn menu_lists_displays_and_actions() {
        let f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell U2720Q", true, false),
                display("3", "Dell U2720Q", false, false),
            ],
            false,
        );
        let model = f.app.ui_model();
        assert!(
            model.tooltip.contains("2 of 3 displays on"),
            "{}",
            model.tooltip
        );
        assert!(model.externals_off);
        let labels = labels(&f.app);
        assert!(
            labels.iter().any(|l| l.contains("Dell U2720Q (2)")),
            "duplicate names are numbered: {labels:?}"
        );
        assert!(labels
            .iter()
            .any(|l| l.contains("Built-in") && l.contains("primary")));
        assert!(labels.iter().any(|l| l == "Turn Off Other Displays"));
        assert!(labels.iter().any(|l| l == "Reload Configuration"));
        assert!(labels.iter().any(|l| l == "Edit Configuration"));
        assert!(labels.iter().any(|l| l == "Open Configuration Folder"));
        assert!(labels.iter().any(|l| l == "Quit"));
    }

    #[test]
    fn primary_display_cannot_be_switched_off() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        let notice = f.app.execute(&Command::ToggleDisplay("1".into())).unwrap();
        assert!(notice.error);
        assert!(notice.text.contains("primary"), "{}", notice.text);
        assert!(f.displays.lock().unwrap()[0].enabled);
    }

    #[test]
    fn toggling_an_external_display_updates_the_backend() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        let notice = f.app.execute(&Command::ToggleDisplay("2".into())).unwrap();
        assert!(!notice.error);
        assert!(!f.displays.lock().unwrap()[1].enabled);
        assert!(f.app.ui_model().externals_off);

        f.app.execute(&Command::ToggleDisplay("2".into()));
        assert!(f.displays.lock().unwrap()[1].enabled);
        assert!(!f.app.ui_model().externals_off);
    }

    #[test]
    fn last_display_cannot_be_switched_off() {
        let mut f = fixture("", vec![display("1", "Built-in", true, true)], false);
        let notice = f.app.execute(&Command::TurnOffOthers).unwrap();
        assert!(notice.text.contains("No other displays"), "{}", notice.text);
        assert!(f
            .app
            .ui_model()
            .items
            .iter()
            .any(|i| i.label == "Turn Off Other Displays" && !i.enabled));
    }

    #[test]
    fn turn_off_others_keeps_the_primary_but_refuses_to_leave_nothing_on() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        f.app.execute(&Command::TurnOffOthers);
        let displays = f.displays.lock().unwrap();
        assert!(displays[0].enabled, "primary stays on");
        assert!(!displays[1].enabled);
        drop(displays);

        // Primary switched off behind our back: refuse to also turn off the last screen.
        {
            let mut displays = f.displays.lock().unwrap();
            displays[0].enabled = false;
            displays[1].enabled = true;
        }
        f.app.refresh();
        let notice = f.app.execute(&Command::TurnOffOthers).unwrap();
        assert!(notice.error);
        assert!(
            f.displays.lock().unwrap()[1].enabled,
            "the last screen stays on"
        );
    }

    #[test]
    fn turn_on_all_switches_everything_back_on() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", false, false),
                display("3", "LG", false, false),
            ],
            false,
        );
        let notice = f.app.execute(&Command::TurnOnAll).unwrap();
        assert!(!notice.error);
        assert!(f.displays.lock().unwrap().iter().all(|d| d.enabled));
    }

    #[test]
    fn reports_backend_failures() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            true,
        );
        let notice = f.app.execute(&Command::ToggleDisplay("2".into())).unwrap();
        assert!(notice.error);
        assert!(notice.text.contains("backend said no"), "{}", notice.text);
    }

    #[test]
    fn hotkeys_are_matched_by_substring_and_unmatched_rules_are_unbound() {
        let config = r#"
            [[display]]
            match = "dell"
            hotkey = "Ctrl+Alt+7"

            [[display]]
            match = "Projector"
            hotkey = "Ctrl+Alt+8"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "DELL U2720Q", true, false),
            ],
            false,
        );
        let bindings = f.app.bindings();
        assert!(bindings
            .iter()
            .any(|b| b.command == Command::ToggleDisplay("2".into())
                && b.hotkey.to_string() == "Ctrl+Alt+7"));
        assert!(
            !bindings
                .iter()
                .any(|b| matches!(b.command, Command::ToggleDisplay(ref id) if id == "1")),
            "the primary display never gets a hotkey"
        );
    }

    #[test]
    fn missing_hotkeys_get_the_next_free_combination() {
        let config = r#"
            [[display]]
            match = "Dell"
            hotkey = "Ctrl+Alt+2"

            [[display]]
            match = "LG"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
                display("3", "LG", true, false),
            ],
            false,
        );
        let lg = f
            .app
            .bindings()
            .iter()
            .find(|b| b.command == Command::ToggleDisplay("3".into()))
            .expect("LG binding");
        assert_eq!(lg.hotkey.to_string(), "Ctrl+Alt+1", "first free slot");
    }

    #[test]
    fn duplicate_hotkeys_are_reported_and_only_bound_once() {
        let config = r#"
            [hotkeys]
            turn_off_others = "Ctrl+Alt+1"

            [[display]]
            match = "Dell"
            hotkey = "Ctrl+Alt+1"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        assert_eq!(f.app.bindings().len(), 1);
        assert!(
            f.app.problems().iter().any(|p| p.contains("already bound")),
            "{:?}",
            f.app.problems()
        );
    }

    #[test]
    fn invalid_hotkeys_are_reported_without_breaking_the_rest() {
        let config = r#"
            [[display]]
            match = "Dell"
            hotkey = "Ctrl+Alt+Nope"

            [[display]]
            match = "LG"
            hotkey = "Ctrl+Alt+4"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
                display("3", "LG", true, false),
            ],
            false,
        );
        assert!(
            f.app
                .problems()
                .iter()
                .any(|p| p.contains("not a supported key")),
            "{:?}",
            f.app.problems()
        );
        assert!(f
            .app
            .bindings()
            .iter()
            .any(|b| b.command == Command::ToggleDisplay("3".into())));
    }

    #[test]
    fn invalid_config_is_not_overwritten() {
        let f = fixture(
            "this is not toml",
            vec![display("1", "Built-in", true, true)],
            false,
        );
        assert_eq!(
            std::fs::read_to_string(f.app.config_path()).unwrap(),
            "this is not toml"
        );
        assert!(
            f.app
                .problems()
                .iter()
                .any(|p| p.contains("could not be parsed")),
            "{:?}",
            f.app.problems()
        );
    }

    #[test]
    fn autostart_toggle_is_reflected_in_the_menu() {
        let mut f = fixture("", vec![display("1", "Built-in", true, true)], false);
        assert!(!f.app.autostart_enabled());
        let notice = f.app.execute(&Command::ToggleAutostart).unwrap();
        assert!(!notice.error);
        assert!(*f.autostart.lock().unwrap());
        assert!(f
            .app
            .ui_model()
            .items
            .iter()
            .any(|i| i.label == "Start at Login" && i.checked));
    }

    #[test]
    fn custom_labels_replace_the_detected_name() {
        let config = r#"
            [[display]]
            match = "Dell"
            label = "Desk monitor"
        "#;
        let f = fixture(
            config,
            vec![
                display("1", "Built-in", true, true),
                display("2", "DELL U2720Q", true, false),
            ],
            false,
        );
        assert!(labels(&f.app).iter().any(|l| l.starts_with("Desk monitor")));
    }

    #[test]
    fn reload_picks_up_edits_and_keeps_the_old_config_when_broken() {
        let mut f = fixture(
            "",
            vec![
                display("1", "Built-in", true, true),
                display("2", "Dell", true, false),
            ],
            false,
        );
        std::fs::write(f.app.config_path(), "[general]\nnotify = false\n").unwrap();
        let notice = f.app.execute(&Command::ReloadConfig).unwrap();
        assert!(!notice.error, "{}", notice.text);
        assert!(!f.app.notify_enabled());

        std::fs::write(f.app.config_path(), "not toml at all").unwrap();
        let notice = f.app.execute(&Command::ReloadConfig).unwrap();
        assert!(notice.error);
        assert!(
            !f.app.notify_enabled(),
            "previous settings survive a broken reload"
        );
    }

    #[test]
    fn display_events_are_picked_up_by_refresh() {
        let mut f = fixture("", vec![display("1", "Built-in", true, true)], false);
        assert!(!f.app.refresh());
        f.displays
            .lock()
            .unwrap()
            .push(display("2", "Dell", true, false));
        assert!(f.app.refresh());
        assert_eq!(f.app.displays().len(), 2);
    }
}
