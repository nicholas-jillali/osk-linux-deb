use std::sync::mpsc;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use tauri::{Manager, State};

#[cfg(target_os = "linux")]
mod overlay;
#[cfg(target_os = "linux")]
mod wayland_vk;

/// Size of the keyboard window, as in tauri.conf.json.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const KEYBOARD_SIZE: (i32, i32) = (790, 290);

/// Set once keys are typed through the Wayland virtual keyboard. The compositor
/// then routes keys to the focused app, so X11 focus tracking is unnecessary.
static WAYLAND_TYPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Clone, Copy)]
enum Modifier {
    Shift,
    Control,
    Alt,
    Super,
}

impl Modifier {
    fn parse(name: &str) -> Result<Self, String> {
        Ok(match name {
            "shift" => Self::Shift,
            "control" | "ctrl" => Self::Control,
            "alt" => Self::Alt,
            "super" | "meta" => Self::Super,
            other => return Err(format!("unknown modifier: {other}")),
        })
    }

    fn enigo_key(self) -> Key {
        match self {
            Self::Shift => Key::Shift,
            Self::Control => Key::Control,
            Self::Alt => Key::Alt,
            Self::Super => Key::Meta,
        }
    }

    #[cfg(target_os = "linux")]
    fn wayland_mod(self) -> wayland_vk::Mod {
        match self {
            Self::Shift => wayland_vk::SHIFT,
            Self::Control => wayland_vk::CONTROL,
            Self::Alt => wayland_vk::ALT,
            Self::Super => wayland_vk::SUPER,
        }
    }
}

/// A named key, with its enigo key and its XKB keysym name (for Wayland).
#[derive(Clone, Copy)]
struct SpecialKey {
    enigo: Key,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    keysym: &'static str,
}

fn parse_special_key(key_type: &str) -> Result<SpecialKey, String> {
    let (enigo, keysym) = match key_type {
        "backspace" => (Key::Backspace, "BackSpace"),
        "enter" => (Key::Return, "Return"),
        "space" => (Key::Space, "space"),
        "tab" => (Key::Tab, "Tab"),
        "escape" => (Key::Escape, "Escape"),
        "delete" => (Key::Delete, "Delete"),
        "pageup" => (Key::PageUp, "Prior"),
        "pagedown" => (Key::PageDown, "Next"),
        "home" => (Key::Home, "Home"),
        "end" => (Key::End, "End"),
        "up" => (Key::UpArrow, "Up"),
        "down" => (Key::DownArrow, "Down"),
        "left" => (Key::LeftArrow, "Left"),
        "right" => (Key::RightArrow, "Right"),
        "super" => (Key::Meta, "Super_L"),
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        "menu" => (Key::LMenu, "Menu"),
        other => return Err(format!("unknown special key: {other}")),
    };
    Ok(SpecialKey { enigo, keysym })
}

/// A keystroke request, executed in order by the injector thread.
enum Action {
    Text(String),
    Key(SpecialKey),
}

struct Job {
    action: Action,
    modifiers: Vec<Modifier>,
}

impl Job {
    fn new(action: Action, modifiers: Option<Vec<String>>) -> Result<Self, String> {
        let modifiers = modifiers
            .unwrap_or_default()
            .iter()
            .map(|m| Modifier::parse(m))
            .collect::<Result<_, _>>()?;
        Ok(Self { action, modifiers })
    }
}

/// How keystrokes reach other apps.
enum Backend {
    /// Wayland virtual keyboard: reaches native Wayland and XWayland apps.
    #[cfg(target_os = "linux")]
    Wayland(wayland_vk::VirtualKeyboard),
    /// enigo (XTest on Linux): reaches X11 apps only when on Wayland.
    Enigo(Enigo),
}

impl Backend {
    fn connect() -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            match wayland_vk::VirtualKeyboard::connect() {
                Ok(vk) => {
                    log::info!("typing through the Wayland virtual keyboard");
                    WAYLAND_TYPING.store(true, std::sync::atomic::Ordering::Relaxed);
                    return Ok(Self::Wayland(vk));
                }
                Err(e) => log::warn!("Wayland virtual keyboard unavailable, using X11: {e}"),
            }
        }
        Enigo::new(&Settings::default())
            .map(Self::Enigo)
            .map_err(|e| e.to_string())
    }

    fn run(&mut self, job: &Job) -> Result<(), String> {
        match self {
            #[cfg(target_os = "linux")]
            Self::Wayland(vk) => {
                use wayland_vk::Sym;
                let mods: Vec<_> = job.modifiers.iter().map(|m| m.wayland_mod()).collect();
                match &job.action {
                    Action::Text(text) => {
                        let syms: Vec<Sym> = text.chars().map(Sym::Char).collect();
                        vk.send(&syms, &mods)
                    }
                    Action::Key(key) => vk.send(&[Sym::Named(key.keysym)], &mods),
                }
            }
            Self::Enigo(enigo) => {
                #[cfg(target_os = "linux")]
                x11_focus::refocus_target();
                run_enigo_job(enigo, job)
            }
        }
    }
}

fn run_enigo_job(enigo: &mut Enigo, job: &Job) -> Result<(), String> {
    let mut result = Ok(());
    let mut check = |r: Result<(), enigo::InputError>| {
        if let (Err(e), Ok(())) = (r, &result) {
            result = Err(e.to_string());
        }
    };

    for m in &job.modifiers {
        check(enigo.key(m.enigo_key(), Direction::Press));
    }
    match &job.action {
        // Plain text is typed in one go. With modifiers held, each character
        // is clicked as a key so the shortcut (e.g. Ctrl+C) is delivered.
        Action::Text(text) if job.modifiers.is_empty() => check(enigo.text(text)),
        Action::Text(text) => {
            for c in text.chars() {
                check(enigo.key(Key::Unicode(c), Direction::Click));
            }
        }
        Action::Key(key) => check(enigo.key(key.enigo, Direction::Click)),
    }
    // Always release modifiers, even if a key failed, so none stay stuck.
    for m in job.modifiers.iter().rev() {
        check(enigo.key(m.enigo_key(), Direction::Release));
    }
    result
}

/// Sends jobs to a single long-lived injector thread. One thread keeps
/// keystrokes in the order they were pressed, keeps blocking calls off the UI
/// thread, and reuses one connection instead of opening one per key.
struct Injector(mpsc::Sender<Job>);

impl Injector {
    fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("osk-injector".into())
            .spawn(move || {
                let mut backend: Option<Backend> = None;
                for job in rx {
                    if backend.is_none() {
                        match Backend::connect() {
                            Ok(b) => backend = Some(b),
                            Err(e) => {
                                log::error!("cannot connect to the input system: {e}");
                                continue;
                            }
                        }
                    }
                    if let Some(b) = backend.as_mut() {
                        if let Err(e) = b.run(&job) {
                            // Reconnect on the next key (e.g. after a compositor restart).
                            log::error!("sending key failed: {e}");
                            backend = None;
                        }
                    }
                }
            })
            .expect("failed to spawn injector thread");
        Self(tx)
    }

    fn send(&self, job: Job) -> Result<(), String> {
        self.0.send(job).map_err(|e| e.to_string())
    }
}

/// Remember which window should receive keystrokes. Called when the user
/// starts pressing on the keyboard, before any focus change can happen.
#[tauri::command]
fn save_focused_window() {
    #[cfg(target_os = "linux")]
    if !WAYLAND_TYPING.load(std::sync::atomic::Ordering::Relaxed) {
        x11_focus::remember_target();
    }
}

/// Type a character or string, optionally with modifiers held (e.g. Ctrl+C).
#[tauri::command]
fn send_key(
    injector: State<'_, Injector>,
    key: String,
    modifiers: Option<Vec<String>>,
) -> Result<(), String> {
    injector.send(Job::new(Action::Text(key), modifiers)?)
}

/// Press a named special key (enter, backspace, home, ...), optionally with modifiers.
#[tauri::command]
fn send_special_key(
    injector: State<'_, Injector>,
    key_type: String,
    modifiers: Option<Vec<String>>,
) -> Result<(), String> {
    injector.send(Job::new(Action::Key(parse_special_key(&key_type)?), modifiers)?)
}

/// Set the window opacity (0–1). Returns false when the platform cannot do it,
/// so the frontend can fall back to CSS opacity.
#[tauri::command]
fn set_window_opacity(app: tauri::AppHandle, opacity: f64) -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        let window = app.get_webview_window("main").ok_or("main window not found")?;
        // Compositors may ignore opacity on unmanaged windows: use CSS there.
        if overlay::is_enabled() {
            return Ok(false);
        }
        if let Some(xid) = x11_focus::xid_of(&window) {
            x11_focus::set_opacity(xid, opacity.clamp(0.0, 1.0));
            return Ok(true);
        }
    }
    let _ = (app, opacity);
    Ok(false)
}

/// "overlay" when the window is unmanaged (no title bar: the frontend shows
/// its own move / minimize / close controls), else "window".
#[tauri::command]
fn window_mode() -> &'static str {
    #[cfg(target_os = "linux")]
    if overlay::is_enabled() {
        return "overlay";
    }
    "window"
}

/// Current window position, in screen pixels.
#[tauri::command]
fn window_position(window: tauri::WebviewWindow) -> Result<(i32, i32), String> {
    #[cfg(target_os = "linux")]
    if overlay::is_enabled() {
        let gw = window.gtk_window().map_err(|e| e.to_string())?;
        return Ok(overlay::position(&gw));
    }
    let p = window.outer_position().map_err(|e| e.to_string())?;
    Ok((p.x, p.y))
}

/// Move the overlay window (overlay mode), keeping it on screen.
#[tauri::command]
fn move_window_to(window: tauri::WebviewWindow, x: i32, y: i32) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if overlay::is_enabled() {
        let gw = window.gtk_window().map_err(|e| e.to_string())?;
        overlay::move_to(&gw, x, y);
        return Ok(());
    }
    window
        .set_position(tauri::PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}

/// Minimize the keyboard: to a small button in overlay mode, else the usual way.
#[tauri::command]
fn set_collapsed(window: tauri::WebviewWindow, collapsed: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if overlay::is_enabled() {
        let gw = window.gtk_window().map_err(|e| e.to_string())?;
        overlay::set_collapsed(&gw, collapsed, KEYBOARD_SIZE);
        return Ok(());
    }
    if collapsed {
        window.minimize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

/// Another launch (e.g. from the app icon) while we are running: bring the
/// existing keyboard back instead of opening a second one.
fn restore_existing(app: &tauri::AppHandle) {
    use tauri::Emitter;
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    #[cfg(target_os = "linux")]
    if overlay::is_enabled() {
        // The minimized state lives in the page; it un-collapses itself.
        if let Err(e) = window.emit("osk-restore", ()) {
            log::warn!("could not ask the keyboard to restore: {e}");
        }
        return;
    }
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_always_on_top(true);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered first so a second launch exits before doing anything.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            restore_existing(app)
        }))
        .manage(Injector::spawn())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let window = app
                .get_webview_window("main")
                .ok_or("main window not found")?;

            // The window is still hidden here; realize it so it has an X11 id.
            #[cfg(target_os = "linux")]
            {
                use gtk::prelude::*;
                let gw = window.gtk_window()?;
                gw.realize();
                if let Some(xid) = x11_focus::xid_of(&window) {
                    x11_focus::set_osk_window(xid);
                    if overlay::wanted() && overlay::enable(&gw) {
                        log::info!("running as an unmanaged overlay window");
                    }
                } else {
                    log::warn!(
                        "not running on X11/XWayland: always-on-top, opacity and \
                         focus tracking are unavailable"
                    );
                }
            }

            window.show()?;
            window.set_always_on_top(true)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            send_key,
            send_special_key,
            save_focused_window,
            set_window_opacity,
            window_mode,
            window_position,
            move_window_to,
            set_collapsed,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// X11 / XWayland helpers. The window is made non-focusable in tauri.conf.json,
/// so normally the target app keeps focus. As a safety net (for window managers
/// that ignore that), we remember the active window when a key is pressed and
/// re-activate it if the keyboard itself ended up focused.
#[cfg(target_os = "linux")]
// X11 window ids are c_ulong, which is only u64 on 64-bit targets.
#[allow(clippy::unnecessary_cast)]
mod x11_focus {
    use std::ffi::CStr;
    use std::os::raw::{c_long, c_ulong};
    use std::sync::atomic::{AtomicU64, Ordering};
    use x11::xlib;

    static OSK_WINDOW: AtomicU64 = AtomicU64::new(0);
    static TARGET_WINDOW: AtomicU64 = AtomicU64::new(0);

    struct Display(*mut xlib::Display);

    impl Display {
        fn open() -> Option<Self> {
            let d = unsafe { xlib::XOpenDisplay(std::ptr::null()) };
            (!d.is_null()).then_some(Self(d))
        }

        fn atom(&self, name: &CStr) -> xlib::Atom {
            unsafe { xlib::XInternAtom(self.0, name.as_ptr(), xlib::False) }
        }

        fn root(&self) -> xlib::Window {
            unsafe { xlib::XDefaultRootWindow(self.0) }
        }

        fn active_window(&self) -> xlib::Window {
            let prop = self.atom(c"_NET_ACTIVE_WINDOW");
            let (mut ty, mut fmt, mut n, mut after) = (0, 0, 0, 0);
            let mut data: *mut u8 = std::ptr::null_mut();
            let status = unsafe {
                xlib::XGetWindowProperty(
                    self.0, self.root(), prop, 0, 1, xlib::False, xlib::XA_WINDOW,
                    &mut ty, &mut fmt, &mut n, &mut after, &mut data,
                )
            };
            let mut win = 0;
            if !data.is_null() {
                if status == 0 && n > 0 && fmt == 32 {
                    win = unsafe { *(data as *const xlib::Window) };
                }
                unsafe { xlib::XFree(data.cast()) };
            }
            win
        }
    }

    impl Drop for Display {
        fn drop(&mut self) {
            unsafe { xlib::XCloseDisplay(self.0) };
        }
    }

    pub fn xid_of(window: &tauri::WebviewWindow) -> Option<c_ulong> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(h) => Some(h.window),
            _ => None,
        }
    }

    pub fn set_osk_window(xid: c_ulong) {
        OSK_WINDOW.store(xid as u64, Ordering::Relaxed);
    }

    pub fn remember_target() {
        let Some(d) = Display::open() else { return };
        let active = d.active_window() as u64;
        if active != 0 && active != OSK_WINDOW.load(Ordering::Relaxed) {
            TARGET_WINDOW.store(active, Ordering::Relaxed);
        }
    }

    /// If the keyboard window has stolen focus, hand it back to the target.
    pub fn refocus_target() {
        let osk = OSK_WINDOW.load(Ordering::Relaxed);
        let target = TARGET_WINDOW.load(Ordering::Relaxed);
        if osk == 0 || target == 0 {
            return;
        }
        let Some(d) = Display::open() else { return };
        if d.active_window() as u64 != osk {
            return;
        }
        // EWMH activation request, as a pager would send (source = 2).
        let mut ev: xlib::XClientMessageEvent = unsafe { std::mem::zeroed() };
        ev.type_ = xlib::ClientMessage;
        ev.window = target as xlib::Window;
        ev.message_type = d.atom(c"_NET_ACTIVE_WINDOW");
        ev.format = 32;
        ev.data.set_long(0, 2);
        ev.data.set_long(1, xlib::CurrentTime as c_long);
        let mut event = xlib::XEvent { client_message: ev };
        unsafe {
            xlib::XSendEvent(
                d.0, d.root(), xlib::False,
                xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask,
                &mut event,
            );
            xlib::XSync(d.0, xlib::False);
        }
        // Give the window manager a moment to switch focus before typing.
        std::thread::sleep(std::time::Duration::from_millis(30));
    }

    pub fn set_opacity(xid: c_ulong, opacity: f64) {
        let Some(d) = Display::open() else { return };
        let value = (opacity * f64::from(u32::MAX)) as c_ulong;
        unsafe {
            xlib::XChangeProperty(
                d.0, xid, d.atom(c"_NET_WM_WINDOW_OPACITY"), xlib::XA_CARDINAL, 32,
                xlib::PropModeReplace, (&value as *const c_ulong).cast(), 1,
            );
            xlib::XFlush(d.0);
        }
    }
}
