//! Linux tray shell: a StatusNotifierItem (via `ksni`) plus global hotkeys grabbed on
//! X11 with `x11rb`.
//!
//! On Wayland there is no portable way for an application to register global hotkeys,
//! so the tray menu is the only trigger there. That limitation is reported once at
//! startup instead of silently doing nothing.

use std::collections::HashMap;
use std::process::Command as ProcessCommand;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, Disposition, StandardItem};
use ksni::{menu::MenuItem as KsniMenuItem, Icon, ToolTip};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, Keycode, ModMask, Window};

use super::{icon, EventLoop, Hotkeys, ShellOptions, Tray};
use crate::hotkey::{Hotkey, Key, NamedKey};
use crate::model::{Command, Event, HotkeyBinding, Notice, UiModel};
use crate::{paths, APP_NAME, APP_TITLE};

/// The tray item. `ksni` asks for its properties and menu on demand.
struct KsniTray {
    model: UiModel,
    events: Sender<Event>,
}

impl ksni::Tray for KsniTray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        APP_NAME.to_string()
    }

    fn title(&self) -> String {
        APP_TITLE.to_string()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![Icon {
            width: icon::ICON_SIZE as i32,
            height: icon::ICON_SIZE as i32,
            data: argb(icon::monitor_icon(self.model.externals_off)),
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: APP_TITLE.to_string(),
            description: self.model.tooltip.clone(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<KsniMenuItem<Self>> {
        self.model
            .items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    return KsniMenuItem::Separator;
                }
                let label = match &item.accel {
                    Some(accel) => format!("{}  ({accel})", item.label),
                    None => item.label.clone(),
                };
                let events = self.events.clone();
                let command = item.command.clone();
                let activate = Box::new(move |_: &mut Self| {
                    if let Some(command) = &command {
                        let _ = events.send(Event::Command(command.clone()));
                    }
                });
                if item.checked {
                    KsniMenuItem::Checkmark(CheckmarkItem {
                        label,
                        enabled: item.enabled,
                        visible: true,
                        checked: item.checked,
                        icon_name: String::new(),
                        icon_data: Vec::new(),
                        shortcut: Vec::new(),
                        disposition: Disposition::Normal,
                        activate,
                    })
                } else {
                    KsniMenuItem::Standard(StandardItem {
                        label,
                        enabled: item.enabled,
                        visible: true,
                        icon_name: String::new(),
                        icon_data: Vec::new(),
                        shortcut: Vec::new(),
                        disposition: Disposition::Normal,
                        activate,
                    })
                }
            })
            .collect()
    }
}

/// Convert RGBA to the ARGB32 (network byte order) the specification asks for.
fn argb(rgba: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for pixel in rgba.chunks_exact(4) {
        out.push(pixel[3]);
        out.push(pixel[0]);
        out.push(pixel[1]);
        out.push(pixel[2]);
    }
    out
}

pub struct LinuxShell {
    handle: ksni::blocking::Handle<KsniTray>,
    hotkeys: X11Hotkeys,
    events: Sender<Event>,
    quit: Arc<(Mutex<bool>, Condvar)>,
    pid_file: std::path::PathBuf,
}

impl LinuxShell {
    pub fn new(options: ShellOptions) -> Result<Self, String> {
        let tray = KsniTray {
            model: options.model.clone(),
            events: options.events.clone(),
        };
        let handle = tray
            .assume_sni_available(true)
            .spawn()
            .map_err(|err| format!("could not create the system tray item: {err}"))?;

        if is_wayland() {
            let _ = options.events.send(Event::Notice(Notice::error(
                "Wayland does not allow global hotkeys. Use the tray menu, or bind \
                 `quick-display-manager --toggle <display>` in your compositor.",
            )));
        }

        let pid_file = paths::state_dir().join("quick-display-manager.pid");
        write_pid_file(&pid_file);

        let hotkeys = X11Hotkeys::start(options.events.clone(), &options.bindings);
        log::info!("tray item registered ({})", APP_NAME);

        Ok(Self {
            handle,
            hotkeys,
            events: options.events,
            quit: Arc::new((Mutex::new(false), Condvar::new())),
            pid_file,
        })
    }
}

impl Tray for LinuxShell {
    fn set_model(&self, model: &UiModel) {
        let model = model.clone();
        self.handle.update(move |tray| tray.model = model);
    }

    fn notify(&self, notice: &Notice) {
        // `notify-send` is part of every common desktop; silently fall back to the log.
        let urgency = if notice.error { "critical" } else { "normal" };
        let mut command = ProcessCommand::new("notify-send");
        command
            .arg("--app-name")
            .arg(APP_TITLE)
            .arg("--urgency")
            .arg(urgency)
            .arg(notice.text.clone());
        if let Err(err) = crate::spawn::detached(&mut command) {
            log::debug!("could not show a notification: {err}");
        }
    }

    fn quit(&self) {
        let (lock, condvar) = &*self.quit;
        if let Ok(mut done) = lock.lock() {
            *done = true;
            condvar.notify_all();
        }
    }
}

impl Hotkeys for LinuxShell {
    fn set_bindings(&self, bindings: &[HotkeyBinding]) {
        self.hotkeys.set_bindings(bindings);
    }
}

impl EventLoop for LinuxShell {
    fn run(&self) -> Result<(), String> {
        // Keep the tray alive until someone asks us to stop.
        let (lock, condvar) = &*self.quit;
        let mut done = lock
            .lock()
            .map_err(|_| "the quit flag was poisoned".to_string())?;
        while !*done {
            done = condvar
                .wait_timeout(done, Duration::from_secs(5))
                .map_err(|_| "the quit flag was poisoned".to_string())?
                .0;
        }
        drop(done);

        self.hotkeys.stop();
        let _ = self.handle.shutdown();
        let _ = std::fs::remove_file(&self.pid_file);
        let _ = self.events.send(Event::Command(Command::Quit));
        log::info!("tray shell stopped");
        Ok(())
    }
}

fn write_pid_file(path: &std::path::Path) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, std::process::id().to_string());
}

/// Ask the running tray instance to exit by signalling the pid it wrote at startup.
pub fn quit_running_instance() -> Result<bool, String> {
    let path = paths::state_dir().join("quick-display-manager.pid");
    let Ok(pid) = std::fs::read_to_string(&path) else {
        return Ok(false);
    };
    let pid = pid.trim();
    if pid.is_empty() {
        return Ok(false);
    }
    // Only signal a process that still exists and is actually this program: a stale pid
    // file must not kill an unrelated process that recycled the number.
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    if cmdline.is_empty() || !String::from_utf8_lossy(&cmdline).contains("quick-display-manager") {
        let _ = std::fs::remove_file(&path);
        return Ok(false);
    }
    let status = ProcessCommand::new("kill")
        .arg("-TERM")
        .arg(pid)
        .status()
        .map_err(|err| format!("could not signal process {pid}: {err}"))?;
    if !status.success() {
        return Err(format!("could not signal process {pid}"));
    }
    Ok(true)
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

// --------------------------------------------------------------------- X11 hotkeys

struct X11Hotkeys {
    bindings: Sender<Vec<HotkeyBinding>>,
    shutdown: Arc<AtomicBool>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl X11Hotkeys {
    fn start(events: Sender<Event>, initial: &[HotkeyBinding]) -> Self {
        let (bindings, receiver) = std::sync::mpsc::channel();
        let shutdown = Arc::new(AtomicBool::new(false));
        let thread_shutdown = shutdown.clone();
        let thread_events = events.clone();
        let thread_bindings = initial.to_vec();

        let thread = std::thread::Builder::new()
            .name("x11-hotkeys".to_string())
            .spawn(move || hotkey_thread(thread_events, receiver, thread_shutdown, thread_bindings))
            .ok();

        if thread.is_none() {
            let _ = events.send(Event::Notice(Notice::error(
                "could not start the hotkey thread",
            )));
        }

        Self {
            bindings,
            shutdown,
            thread: Mutex::new(thread),
        }
    }

    fn set_bindings(&self, bindings: &[HotkeyBinding]) {
        let _ = self.bindings.send(bindings.to_vec());
    }

    fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Ok(mut guard) = self.thread.lock() {
            if let Some(thread) = guard.take() {
                let _ = thread.join();
            }
        }
    }
}

#[derive(Clone)]
struct ActiveBinding {
    keycode: u8,
    modifiers: u16,
    command: Command,
    hotkey: Hotkey,
}

fn hotkey_thread(
    events: Sender<Event>,
    updates: Receiver<Vec<HotkeyBinding>>,
    shutdown: Arc<AtomicBool>,
    initial: Vec<HotkeyBinding>,
) {
    if is_wayland() {
        log::info!("Wayland session: global hotkeys are handled by the tray menu only");
        return;
    }

    let (connection, screen) = match x11rb::connect(None) {
        Ok(pair) => pair,
        Err(err) => {
            let _ = events.send(Event::Notice(Notice::error(format!(
                "Could not connect to the X server, so global hotkeys are off: {err}"
            ))));
            return;
        }
    };
    let root = connection.setup().roots[screen].root;

    let keymap = match keyboard_map(&connection) {
        Ok(map) => map,
        Err(err) => {
            let _ = events.send(Event::Notice(Notice::error(format!(
                "Could not read the keyboard map, so global hotkeys are off: {err}"
            ))));
            return;
        }
    };
    let ignore = lock_modifier_mask(&connection);

    let mut grabbed: Vec<(u8, u16)> = Vec::new();
    let mut active: Vec<ActiveBinding> = Vec::new();
    let mut last_trigger: HashMap<u8, Instant> = HashMap::new();

    let apply = |bindings: &[HotkeyBinding],
                 active: &mut Vec<ActiveBinding>,
                 grabbed: &mut Vec<(u8, u16)>| {
        release_grabs(&connection, root, grabbed);
        active.clear();
        for binding in bindings {
            let Some(keycode) = keymap.get(&keysym(binding.hotkey.key)).copied() else {
                log::warn!("{}: the key is not on this keyboard layout", binding.hotkey);
                continue;
            };
            let modifiers = modifiers(&binding.hotkey);
            for variant in grab_variants(&ignore) {
                let mask = x11rb::protocol::xproto::ModMask::from(modifiers | variant);
                if connection
                    .grab_key(true, root, mask, keycode, GrabMode::ASYNC, GrabMode::ASYNC)
                    .is_ok()
                {
                    grabbed.push((keycode, modifiers | variant));
                }
            }
            active.push(ActiveBinding {
                keycode,
                modifiers,
                command: binding.command.clone(),
                hotkey: binding.hotkey,
            });
        }
        let _ = connection.flush();
    };

    apply(&initial, &mut active, &mut grabbed);

    loop {
        if shutdown.load(Ordering::Relaxed) {
            break;
        }
        if let Ok(bindings) = updates.try_recv() {
            apply(&bindings, &mut active, &mut grabbed);
        }

        loop {
            match connection.poll_for_event() {
                Ok(Some(event)) => match event {
                    x11rb::protocol::Event::KeyPress(press) => {
                        let state: u16 = u16::from(press.state) & !ignore;
                        let Some(binding) = active
                            .iter()
                            .find(|binding| {
                                binding.keycode == press.detail && binding.modifiers == state
                            })
                            .cloned()
                        else {
                            continue;
                        };
                        let now = Instant::now();
                        let recent = last_trigger
                            .get(&binding.keycode)
                            .map(|last| now.duration_since(*last) < Duration::from_millis(300))
                            .unwrap_or(false);
                        if recent {
                            // Auto-repeat while the key is held down.
                            continue;
                        }
                        last_trigger.insert(binding.keycode, now);
                        log::debug!("hotkey `{}` triggered", binding.hotkey);
                        let _ = events.send(Event::Command(binding.command));
                    }
                    x11rb::protocol::Event::Error(error) => {
                        log::warn!("X11 error while grabbing hotkeys: {error:?}");
                    }
                    _ => {}
                },
                Ok(None) => break,
                Err(err) => {
                    // A dead X server must not turn into a 50-times-per-second log and
                    // CPU loop. Report it once and stop the hotkey thread.
                    let message = format!("Lost the X11 connection; global hotkeys are off: {err}");
                    log::warn!("{message}");
                    let _ = events.send(Event::Notice(Notice::error(message)));
                    release_grabs(&connection, root, &mut grabbed);
                    return;
                }
            }
        }

        if let Err(err) = connection.flush() {
            let message = format!("Lost the X11 connection; global hotkeys are off: {err}");
            log::warn!("{message}");
            let _ = events.send(Event::Notice(Notice::error(message)));
            release_grabs(&connection, root, &mut grabbed);
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    release_grabs(&connection, root, &mut grabbed);
    let _ = connection.flush();
}

fn release_grabs(
    connection: &x11rb::rust_connection::RustConnection,
    root: Window,
    grabbed: &mut Vec<(u8, u16)>,
) {
    for (keycode, mask) in grabbed.drain(..) {
        let _ = connection.ungrab_key(Keycode::from(keycode), root, ModMask::from(mask));
    }
}

/// Map every key symbol the keyboard produces to its keycode.
fn keyboard_map(
    connection: &x11rb::rust_connection::RustConnection,
) -> Result<HashMap<u32, u8>, String> {
    let setup = connection.setup();
    let min = setup.min_keycode;
    let count = setup.max_keycode - min + 1;
    let reply = connection
        .get_keyboard_mapping(min, count)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;

    let mut map = HashMap::new();
    for (index, symbols) in reply.keysyms.chunks(4).enumerate() {
        let keycode = min + index as u8;
        for symbol in symbols.iter().take(4) {
            if *symbol != 0 {
                map.entry(*symbol).or_insert(keycode);
            }
        }
    }
    Ok(map)
}

/// Modifier bits that should be ignored when matching a key press (NumLock, CapsLock,
/// ScrollLock). Their exact mask depends on the keyboard map.
fn lock_modifier_mask(connection: &x11rb::rust_connection::RustConnection) -> u16 {
    let modifier_reply = match connection.get_modifier_mapping() {
        Ok(cookie) => match cookie.reply() {
            Ok(reply) => reply,
            Err(_) => return 0,
        },
        Err(_) => return 0,
    };

    let setup = connection.setup();
    let keymap_reply = match connection
        .get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)
    {
        Ok(cookie) => match cookie.reply() {
            Ok(reply) => reply,
            Err(_) => return 0,
        },
        Err(_) => return 0,
    };

    // Key symbols: Num_Lock, Caps_Lock, Scroll_Lock.
    let targets = [0xff7f_u32, 0xffe5, 0xff14];
    let mut mask = 0u16;
    for (modifier_index, keycodes) in modifier_reply.keycodes.chunks(8).enumerate() {
        for keycode in keycodes {
            if *keycode == 0 {
                continue;
            }
            let offset = (*keycode - setup.min_keycode) as usize * 4;
            let is_lock = keymap_reply
                .keysyms
                .get(offset..offset + 4)
                .map(|symbols| symbols.iter().any(|symbol| targets.contains(symbol)))
                .unwrap_or(false);
            if is_lock {
                mask |= 1 << modifier_index;
            }
        }
    }
    mask
}

/// Grab every combination of the lock modifiers, so the hotkey works with NumLock on or off.
fn grab_variants(ignore: &u16) -> Vec<u16> {
    if *ignore == 0 {
        return vec![0];
    }
    let lock = 1u16; // LockMask (CapsLock) is always in `ignore` when present.
    let num = ignore & !lock;
    let mut variants = vec![0];
    for bit in [lock, num, num | lock] {
        if bit != 0 && !variants.contains(&bit) {
            variants.push(bit);
        }
    }
    variants
}

fn modifiers(hotkey: &Hotkey) -> u16 {
    let mut mask = 0u16;
    if hotkey.mods.shift {
        mask |= 1; // ShiftMask
    }
    if hotkey.mods.ctrl {
        mask |= 4; // ControlMask
    }
    if hotkey.mods.alt {
        mask |= 8; // Mod1Mask
    }
    if hotkey.mods.sup {
        mask |= 64; // Mod4Mask
    }
    mask
}

/// X11 key symbol for a portable key.
fn keysym(key: Key) -> u32 {
    match key {
        Key::Char(c) => c.to_ascii_lowercase() as u32,
        Key::Function(n) => 0xffbe + (n.saturating_sub(1) as u32),
        Key::Named(named) => match named {
            NamedKey::Enter => 0xff0d,
            NamedKey::Escape => 0xff1b,
            NamedKey::Space => 0x20,
            NamedKey::Tab => 0xff09,
            NamedKey::Backspace => 0xff08,
            NamedKey::Insert => 0xff63,
            NamedKey::Delete => 0xffff,
            NamedKey::Home => 0xff50,
            NamedKey::End => 0xff57,
            NamedKey::PageUp => 0xff55,
            NamedKey::PageDown => 0xff56,
            NamedKey::Left => 0xff51,
            NamedKey::Up => 0xff52,
            NamedKey::Right => 0xff53,
            NamedKey::Down => 0xff54,
            NamedKey::PrintScreen => 0xff61,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms_match_the_x11_table() {
        assert_eq!(keysym(Key::Char('A')), 0x61);
        assert_eq!(keysym(Key::Char('1')), 0x31);
        assert_eq!(keysym(Key::Function(1)), 0xffbe);
        assert_eq!(keysym(Key::Function(12)), 0xffc9);
        assert_eq!(keysym(Key::Named(NamedKey::Enter)), 0xff0d);
    }

    #[test]
    fn modifier_masks_follow_x11() {
        let hotkey = "Ctrl+Alt+Shift+Super+1".parse::<Hotkey>().unwrap();
        assert_eq!(modifiers(&hotkey), 1 | 4 | 8 | 64);
        let plain = "Ctrl+Alt+1".parse::<Hotkey>().unwrap();
        assert_eq!(modifiers(&plain), 4 | 8);
    }

    #[test]
    fn argb_conversion_reorders_the_channels() {
        assert_eq!(argb(vec![1, 2, 3, 4]), vec![4, 1, 2, 3]);
    }
}
