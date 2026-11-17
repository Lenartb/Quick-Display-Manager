//! Windows tray shell: a hidden message window, a notification-area icon and global
//! hotkeys registered with `RegisterHotKey`.
//!
//! The application worker runs on its own thread; tray/hotkey events go out through the
//! `Event` channel and updates come back through a queue that is drained on the UI
//! thread whenever `WM_WAKE` arrives (see [`WindowsShell::post`]).

use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::System::Console::FreeConsole;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW,
    KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetTimer, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON,
    ICONINFO, IDC_ARROW, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TRACK_POPUP_MENU_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU,
    WM_DESTROY, WM_HOTKEY, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

use super::icon;
use super::{EventLoop, Hotkeys, ShellOptions, Tray};
use crate::hotkey::{Hotkey, Key, NamedKey};
use crate::model::{Command, Event, HotkeyBinding, Notice, UiModel, Update};
use crate::{APP_NAME, APP_TITLE};

const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
const HOTKEY_ID_BASE: i32 = 0x1000;
const TRAY_ID: u32 = 1;
const WINDOW_CLASS: &str = "QuickDisplayManagerTrayWindow";

static CTX: OnceLock<Arc<Ctx>> = OnceLock::new();
/// Window message posted when Explorer (re)creates the taskbar.
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();
const TRAY_RETRY_TIMER: usize = 1;
const TRAY_RETRY_INITIAL_MS: u32 = 2000;
const TRAY_RETRY_MAX_MS: u32 = 60_000;

struct Ctx {
    hwnd: isize,
    events: Sender<Event>,
    model: Mutex<UiModel>,
    queue: Mutex<VecDeque<Update>>,
    bindings: Mutex<Vec<HotkeyBinding>>,
    /// Handles of the lit and dimmed tray icons.
    icons: Mutex<(isize, isize)>,
    /// Held for the lifetime of the process to keep other instances out.
    instance_mutex: isize,
    /// Whether the tray icon is currently registered with the shell.
    tray_added: AtomicBool,
    /// Next delay for re-registering a failed tray icon.
    tray_retry_ms: AtomicU32,
}

impl Ctx {
    fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    fn send(&self, command: Command) {
        let _ = self.events.send(Event::Command(command));
    }
}

/// Windows implementation of the [`super::Shell`] interface.
pub struct WindowsShell {
    ctx: Arc<Ctx>,
}

impl WindowsShell {
    pub fn new(options: ShellOptions) -> Result<Self, String> {
        let instance_mutex = acquire_instance_mutex()?;
        let hwnd = create_message_window()?;
        let icons = (
            create_tray_icon(false)
                .map_err(|err| format!("could not draw the tray icon: {err}"))?,
            create_tray_icon(true).map_err(|err| format!("could not draw the tray icon: {err}"))?,
        );

        let ctx = Arc::new(Ctx {
            hwnd: hwnd.0 as isize,
            events: options.events,
            model: Mutex::new(options.model.clone()),
            queue: Mutex::new(VecDeque::new()),
            bindings: Mutex::new(Vec::new()),
            icons: Mutex::new(icons),
            instance_mutex,
            tray_added: AtomicBool::new(false),
            tray_retry_ms: AtomicU32::new(TRAY_RETRY_INITIAL_MS),
        });
        CTX.set(ctx.clone())
            .map_err(|_| "the tray shell was created twice".to_string())?;

        // Explorer recreates the notification area when it restarts. Registering for its
        // broadcast message lets the icon come back instead of vanishing for good.
        let taskbar = unsafe { RegisterWindowMessageW(PCWSTR(wide("TaskbarCreated").as_ptr())) };
        if taskbar != 0 {
            let _ = TASKBAR_CREATED.set(taskbar);
        }

        add_tray_icon(&ctx, &options.model);
        register_hotkeys(&ctx, &options.bindings);

        log::info!("tray icon created (window {:?})", hwnd);
        Ok(Self { ctx })
    }

    fn post(&self, update: Update) {
        if let Ok(mut queue) = self.ctx.queue.lock() {
            if matches!(&update, Update::Quit) {
                queue.clear();
            } else if queue.len() >= 64 {
                // Never let a stalled UI thread grow the queue without bound; the newest
                // state is the one that matters.
                queue.pop_front();
            }
            queue.push_back(update);
        }
        unsafe {
            let _ = PostMessageW(Some(self.ctx.hwnd()), WM_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

impl Tray for WindowsShell {
    fn set_model(&self, model: &UiModel) {
        self.post(Update::Model(model.clone()));
    }

    fn notify(&self, notice: &Notice) {
        self.post(Update::Notify(notice.clone()));
    }

    fn quit(&self) {
        self.post(Update::Quit);
    }
}

impl Hotkeys for WindowsShell {
    fn set_bindings(&self, bindings: &[HotkeyBinding]) {
        self.post(Update::Bindings(bindings.to_vec()));
    }
}

impl EventLoop for WindowsShell {
    fn run(&self) -> Result<(), String> {
        // Drain updates that arrived before the loop started.
        drain_updates(&self.ctx);

        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
            if result.0 <= 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        remove_tray_icon(&self.ctx);
        unregister_all_hotkeys(&self.ctx);
        destroy_icons(&self.ctx);
        // Tell the application worker that the loop is over, even when the exit was
        // triggered from outside (for example by `--quit`).
        let _ = self.ctx.events.send(Event::Command(Command::Quit));
        unsafe {
            let _ = DestroyWindow(self.ctx.hwnd());
            if self.ctx.instance_mutex != 0 {
                let _ = CloseHandle(HANDLE(self.ctx.instance_mutex as *mut c_void));
            }
        }
        log::info!("tray shell stopped");
        Ok(())
    }
}

impl Drop for WindowsShell {
    fn drop(&mut self) {
        // `run` normally cleans up; this covers a shell that was created but never run.
        if self.ctx.tray_added.load(Ordering::SeqCst) {
            remove_tray_icon(&self.ctx);
        }
    }
}

// ---------------------------------------------------------------- window plumbing

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let Some(ctx) = CTX.get() else {
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };

    // Explorer restarted: re-register the icon with the new notification area.
    if TASKBAR_CREATED.get().is_some_and(|id| *id == message) {
        log::info!("Explorer restarted; re-adding the tray icon");
        // Drop the stale registration first; adding over an existing icon can fail.
        remove_tray_icon(ctx);
        let model = ctx
            .model
            .lock()
            .map(|model| model.clone())
            .unwrap_or_default();
        add_tray_icon(ctx, &model);
        return LRESULT(0);
    }
    if message == WM_TIMER && wparam.0 == TRAY_RETRY_TIMER {
        if !ctx.tray_added.load(Ordering::SeqCst) {
            let model = ctx
                .model
                .lock()
                .map(|model| model.clone())
                .unwrap_or_default();
            add_tray_icon(ctx, &model);
        }
        return LRESULT(0);
    }

    match message {
        WM_TRAY => {
            match lparam.0 as u32 {
                WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(ctx),
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            let id = wparam.0 as i32 - HOTKEY_ID_BASE;
            if id >= 0 {
                let command = ctx.bindings.lock().ok().and_then(|bindings| {
                    bindings
                        .get(id as usize)
                        .map(|binding| binding.command.clone())
                });
                if let Some(command) = command {
                    log::debug!("hotkey triggered: {command:?}");
                    ctx.send(command);
                }
            }
            LRESULT(0)
        }
        WM_WAKE => {
            drain_updates(ctx);
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn create_message_window() -> Result<HWND, String> {
    unsafe {
        let instance =
            GetModuleHandleW(None).map_err(|err| format!("GetModuleHandleW failed: {err}"))?;
        let class_name = wide(WINDOW_CLASS);
        let cursor =
            LoadCursorW(None, IDC_ARROW).map_err(|err| format!("LoadCursorW failed: {err}"))?;

        let class = WNDCLASSW {
            style: Default::default(),
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE(instance.0),
            hIcon: HICON::default(),
            hCursor: cursor,
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
        };
        if RegisterClassW(&class) == 0 {
            // A second instance registering the same class is acceptable; only fail if
            // window creation below fails.
            log::debug!("RegisterClassW returned 0 (class may already exist)");
        }

        let window_name = wide(APP_TITLE);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_name.as_ptr()),
            WINDOW_STYLE(0),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(HINSTANCE(instance.0)),
            None,
        )
        .map_err(|err| format!("could not create the tray window: {err}"))
    }
}

fn drain_updates(ctx: &Arc<Ctx>) {
    loop {
        let update = ctx
            .queue
            .lock()
            .ok()
            .and_then(|mut queue| queue.pop_front());
        match update {
            Some(Update::Model(model)) => apply_model(ctx, &model),
            Some(Update::Bindings(bindings)) => register_hotkeys(ctx, &bindings),
            Some(Update::Notify(notice)) => show_balloon(ctx, &notice),
            Some(Update::Quit) => {
                unsafe {
                    let _ = DestroyWindow(ctx.hwnd());
                }
                break;
            }
            None => break,
        }
    }
}

fn apply_model(ctx: &Arc<Ctx>, model: &UiModel) {
    if !ctx.tray_added.load(Ordering::SeqCst) {
        // The icon may have failed to register (for example at login); try again.
        add_tray_icon(ctx, model);
    }

    let icon = {
        let icons = ctx
            .icons
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if model.externals_off {
            icons.1
        } else {
            icons.0
        }
    };

    let mut data = base_icon_data(ctx);
    data.uFlags = NIF_TIP | NIF_ICON;
    data.hIcon = HICON(icon as *mut c_void);
    copy_wide(&mut data.szTip, &model.tooltip);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }

    if let Ok(mut stored) = ctx.model.lock() {
        *stored = model.clone();
    }
}

#[allow(clippy::field_reassign_with_default)]
fn base_icon_data(ctx: &Arc<Ctx>) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = ctx.hwnd();
    data.uID = TRAY_ID;
    data
}

fn add_tray_icon(ctx: &Arc<Ctx>, model: &UiModel) {
    let icon = {
        let icons = ctx
            .icons
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if model.externals_off {
            icons.1
        } else {
            icons.0
        }
    };
    let mut data = base_icon_data(ctx);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    data.hIcon = HICON(icon as *mut c_void);
    copy_wide(&mut data.szTip, &model.tooltip);
    let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
    if ok.as_bool() {
        ctx.tray_added.store(true, Ordering::SeqCst);
        ctx.tray_retry_ms
            .store(TRAY_RETRY_INITIAL_MS, Ordering::SeqCst);
        unsafe {
            let _ = KillTimer(Some(ctx.hwnd()), TRAY_RETRY_TIMER);
        }
    } else {
        let delay = ctx
            .tray_retry_ms
            .load(Ordering::SeqCst)
            .min(TRAY_RETRY_MAX_MS);
        log::warn!("Shell_NotifyIconW(NIM_ADD) failed; retrying in {delay} ms");
        unsafe {
            let _ = SetTimer(Some(ctx.hwnd()), TRAY_RETRY_TIMER, delay, None);
        }
        ctx.tray_retry_ms.store(
            delay.saturating_mul(2).min(TRAY_RETRY_MAX_MS),
            Ordering::SeqCst,
        );
    }
}

fn remove_tray_icon(ctx: &Arc<Ctx>) {
    ctx.tray_added.store(false, Ordering::SeqCst);
    unsafe {
        let _ = KillTimer(Some(ctx.hwnd()), TRAY_RETRY_TIMER);
    }
    let data = base_icon_data(ctx);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

fn show_balloon(ctx: &Arc<Ctx>, notice: &Notice) {
    let mut data = base_icon_data(ctx);
    data.uFlags = NIF_INFO;
    copy_wide(&mut data.szInfoTitle, APP_TITLE);
    copy_wide(&mut data.szInfo, &notice.text);
    data.dwInfoFlags = if notice.error { NIIF_ERROR } else { NIIF_INFO };
    data.Anonymous.uTimeout = 8000;
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn show_menu(ctx: &Arc<Ctx>) {
    let model = match ctx.model.lock() {
        Ok(model) => model.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    };

    let menu = match unsafe { CreatePopupMenu() } {
        Ok(menu) => menu,
        Err(err) => {
            log::error!("could not create the tray menu: {err}");
            return;
        }
    };

    let mut commands: Vec<Option<Command>> = Vec::new();
    let mut id: u16 = 1;
    log::debug!("building tray menu with {} items", model.items.len());
    for item in &model.items {
        if item.is_separator() {
            if let Err(err) = unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) } {
                log::warn!("could not add a separator to the tray menu: {err}");
            }
            continue;
        }
        let mut flags: MENU_ITEM_FLAGS = MF_STRING;
        if item.checked {
            flags |= MF_CHECKED;
        }
        if !item.enabled {
            flags |= MF_GRAYED;
        }
        let text = match &item.accel {
            Some(accel) => format!("{}\t{}", item.label, accel),
            None => item.label.clone(),
        };
        let text = wide(&text);
        match unsafe { AppendMenuW(menu, flags, id as usize, PCWSTR(text.as_ptr())) } {
            Ok(()) => log::debug!("  menu item {id}: `{}`", item.label),
            Err(err) => log::warn!("could not add `{}` to the tray menu: {err}", item.label),
        }
        commands.push(item.command.clone());
        id = id.wrapping_add(1);
    }

    let mut point = Default::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
        let _ = SetForegroundWindow(ctx.hwnd());
    }

    let flags: TRACK_POPUP_MENU_FLAGS =
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_LEFTALIGN;
    let selected =
        unsafe { TrackPopupMenu(menu, flags, point.x, point.y, None, ctx.hwnd(), None).0 as u16 };
    unsafe {
        let _ = DestroyMenu(menu);
        // Required so the menu closes when clicking elsewhere (classic Shell_NotifyIcon quirk).
        let _ = PostMessageW(Some(ctx.hwnd()), WM_NULL, WPARAM(0), LPARAM(0));
    }

    if selected > 0 {
        if let Some(Some(command)) = commands.get((selected - 1) as usize) {
            ctx.send(command.clone());
        }
    }
}

// ------------------------------------------------------------------------- hotkeys

fn register_hotkeys(ctx: &Arc<Ctx>, bindings: &[HotkeyBinding]) {
    let previous = {
        let mut stored = ctx
            .bindings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let previous = stored.len();
        *stored = bindings.to_vec();
        previous
    };

    unsafe {
        for index in 0..previous {
            let _ = UnregisterHotKey(Some(ctx.hwnd()), HOTKEY_ID_BASE + index as i32);
        }
    }

    let mut failures = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        let id = HOTKEY_ID_BASE + index as i32;
        let Some((modifiers, virtual_key)) = to_win(&binding.hotkey) else {
            failures.push(format!("{}: key not supported on Windows", binding.hotkey));
            continue;
        };
        let result =
            unsafe { RegisterHotKey(Some(ctx.hwnd()), id, modifiers | MOD_NOREPEAT, virtual_key) };
        if let Err(err) = result {
            failures.push(format!("{}: {err}", binding.hotkey));
        }
    }

    if !failures.is_empty() {
        let text = format!("Some hotkeys are unavailable: {}", failures.join("; "));
        log::warn!("{text}");
        let _ = ctx.events.send(Event::Notice(Notice::error(text)));
    }
}

fn unregister_all_hotkeys(ctx: &Arc<Ctx>) {
    let count = ctx
        .bindings
        .lock()
        .map(|bindings| bindings.len())
        .unwrap_or(0);
    unsafe {
        for index in 0..count {
            let _ = UnregisterHotKey(Some(ctx.hwnd()), HOTKEY_ID_BASE + index as i32);
        }
    }
}

/// Translate a portable hotkey into Win32 modifiers and a virtual-key code.
fn to_win(hotkey: &Hotkey) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = HOT_KEY_MODIFIERS(0);
    if hotkey.mods.ctrl {
        modifiers |= MOD_CONTROL;
    }
    if hotkey.mods.alt {
        modifiers |= MOD_ALT;
    }
    if hotkey.mods.shift {
        modifiers |= MOD_SHIFT;
    }
    if hotkey.mods.sup {
        modifiers |= MOD_WIN;
    }

    let key = match hotkey.key {
        Key::Char(c) if c.is_ascii_uppercase() => c as u32,
        Key::Char(c) if c.is_ascii_digit() => c as u32,
        Key::Function(n) => 0x70 + (n as u32 - 1), // VK_F1
        Key::Named(named) => match named {
            NamedKey::Enter => 0x0D,
            NamedKey::Escape => 0x1B,
            NamedKey::Space => 0x20,
            NamedKey::Tab => 0x09,
            NamedKey::Backspace => 0x08,
            NamedKey::Insert => 0x2D,
            NamedKey::Delete => 0x2E,
            NamedKey::Home => 0x24,
            NamedKey::End => 0x23,
            NamedKey::PageUp => 0x21,
            NamedKey::PageDown => 0x22,
            NamedKey::Left => 0x25,
            NamedKey::Up => 0x26,
            NamedKey::Right => 0x27,
            NamedKey::Down => 0x28,
            NamedKey::PrintScreen => 0x2C,
        },
        _ => return None,
    };
    Some((modifiers, key))
}

// --------------------------------------------------------------------------- icons

fn create_tray_icon(externals_off: bool) -> Result<isize, String> {
    let size = icon::ICON_SIZE as i32;
    let rgba = icon::monitor_icon(externals_off);

    // 32bpp DIBs store the pixels as BGRA.
    let mut pixels = vec![0u8; rgba.len()];
    for (source, target) in rgba.chunks_exact(4).zip(pixels.chunks_exact_mut(4)) {
        target[0] = source[2];
        target[1] = source[1];
        target[2] = source[0];
        target[3] = source[3];
    }

    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };

        let mut bits: *mut c_void = null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|err| format!("CreateDIBSection failed: {err}"))?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());

        let mask = CreateBitmap(size, size, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..std::mem::zeroed()
        };
        let handle = CreateIconIndirect(&icon_info)
            .map_err(|err| format!("CreateIconIndirect failed: {err}"))?;
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        Ok(handle.0 as isize)
    }
}

fn destroy_icons(ctx: &Arc<Ctx>) {
    if let Ok(icons) = ctx.icons.lock() {
        unsafe {
            let _ = DestroyIcon(HICON(icons.0 as *mut c_void));
            let _ = DestroyIcon(HICON(icons.1 as *mut c_void));
        }
    }
}

// ------------------------------------------------------------------------- helpers

fn acquire_instance_mutex() -> Result<isize, String> {
    let name = wide(&format!("Local\\{APP_NAME}-tray"));
    unsafe {
        let handle = CreateMutexW(None, true, PCWSTR(name.as_ptr()))
            .map_err(|err| format!("could not create the single-instance mutex: {err}"))?;
        if GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Err(
                "Quick Display Manager is already running (look for its tray icon)".to_string(),
            );
        }
        Ok(handle.0 as isize)
    }
}

fn copy_wide(destination: &mut [u16], text: &str) {
    let encoded: Vec<u16> = text
        .encode_utf16()
        .take(destination.len().saturating_sub(1))
        .collect();
    destination[..encoded.len()].copy_from_slice(&encoded);
    for slot in destination.iter_mut().skip(encoded.len()) {
        *slot = 0;
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Detach from the console window Windows created for this console-subsystem binary.
pub fn hide_console() {
    unsafe {
        let _ = FreeConsole();
    }
}

/// Ask the running tray instance to close by posting `WM_CLOSE` to its hidden window.
pub fn quit_running_instance() -> Result<bool, String> {
    let class = wide(WINDOW_CLASS);
    unsafe {
        // FindWindowW returns an error when no window matches.
        let Ok(window) = FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) else {
            return Ok(false);
        };
        let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    Ok(true)
}
