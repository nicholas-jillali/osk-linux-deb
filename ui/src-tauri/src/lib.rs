use enigo::{Enigo, Key, Keyboard, Settings};
use tauri::Manager;

#[cfg(target_os = "linux")]
use std::os::raw::c_ulong;
#[cfg(target_os = "linux")]
use x11::xlib;

#[cfg(target_os = "linux")]
static mut LAST_FOCUSED_WINDOW: c_ulong = 0;
#[cfg(target_os = "linux")]
static mut OSK_WINDOW: c_ulong = 0;

#[cfg(target_os = "linux")]
fn set_window_no_focus(window_id: c_ulong) {
    unsafe {
        OSK_WINDOW = window_id;

        let display = xlib::XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return;
        }

        // Set window type to normal so it appears in taskbar
        let type_atom =
            xlib::XInternAtom(display, b"_NET_WM_WINDOW_TYPE\0".as_ptr() as *const i8, 0);
        let normal = xlib::XInternAtom(
            display,
            b"_NET_WM_WINDOW_TYPE_NORMAL\0".as_ptr() as *const i8,
            0,
        );

        let mut data = [normal as c_ulong];
        xlib::XChangeProperty(
            display,
            window_id,
            type_atom,
            xlib::XA_ATOM,
            32,
            xlib::PropModeReplace,
            data.as_mut_ptr() as *mut u8,
            1,
        );

        // Set input hint to false so window doesn't steal focus when clicked
        let mut hints = xlib::XAllocWMHints();
        if !hints.is_null() {
            (*hints).flags = xlib::InputHint;
            (*hints).input = 0; // Don't accept input focus
            xlib::XSetWMHints(display, window_id, hints);
            xlib::XFree(hints as *mut _);
        }

        xlib::XFlush(display);
        xlib::XCloseDisplay(display);
    }
}

#[cfg(target_os = "linux")]
fn get_focused_window() -> c_ulong {
    unsafe {
        let display = xlib::XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return 0;
        }

        let root = xlib::XDefaultRootWindow(display);

        // Try to get _NET_ACTIVE_WINDOW property which is more reliable
        let net_active_window =
            xlib::XInternAtom(display, b"_NET_ACTIVE_WINDOW\0".as_ptr() as *const i8, 0);

        let mut actual_type: xlib::Atom = 0;
        let mut actual_format: i32 = 0;
        let mut nitems: c_ulong = 0;
        let mut bytes_after: c_ulong = 0;
        let mut prop: *mut u8 = std::ptr::null_mut();

        let status = xlib::XGetWindowProperty(
            display,
            root,
            net_active_window,
            0,
            1,
            0,
            xlib::XA_WINDOW,
            &mut actual_type,
            &mut actual_format,
            &mut nitems,
            &mut bytes_after,
            &mut prop,
        );

        let mut focus_window: xlib::Window = 0;

        if status == 0 && !prop.is_null() && nitems > 0 {
            focus_window = *(prop as *const xlib::Window);
            xlib::XFree(prop as *mut _);
        } else {
            // Fallback to XGetInputFocus
            let mut revert_to: i32 = 0;
            xlib::XGetInputFocus(display, &mut focus_window, &mut revert_to);
        }

        xlib::XCloseDisplay(display);

        // Don't track our own window as the last focused
        if focus_window != OSK_WINDOW && focus_window != 0 {
            LAST_FOCUSED_WINDOW = focus_window;
        }

        focus_window
    }
}

#[cfg(target_os = "linux")]
fn restore_focus() {
    unsafe {
        if LAST_FOCUSED_WINDOW == 0 {
            return;
        }

        let display = xlib::XOpenDisplay(std::ptr::null());
        if display.is_null() {
            return;
        }

        xlib::XSetInputFocus(
            display,
            LAST_FOCUSED_WINDOW,
            xlib::RevertToParent,
            xlib::CurrentTime,
        );
        xlib::XFlush(display);
        xlib::XCloseDisplay(display);
    }
}

#[tauri::command]
fn save_focused_window() {
    #[cfg(target_os = "linux")]
    {
        // We need to get the focused window BEFORE our keyboard got focus
        // Since we're being called after the user clicked our keyboard,
        // we need to look at the previously focused window from the window manager
        unsafe {
            let display = xlib::XOpenDisplay(std::ptr::null());
            if display.is_null() {
                return;
            }

            let root = xlib::XDefaultRootWindow(display);

            // Get the _NET_CLIENT_LIST_STACKING which shows windows in stacking order
            let client_list = xlib::XInternAtom(
                display,
                b"_NET_CLIENT_LIST_STACKING\0".as_ptr() as *const i8,
                0,
            );

            let mut actual_type: xlib::Atom = 0;
            let mut actual_format: i32 = 0;
            let mut nitems: c_ulong = 0;
            let mut bytes_after: c_ulong = 0;
            let mut prop: *mut u8 = std::ptr::null_mut();

            let status = xlib::XGetWindowProperty(
                display,
                root,
                client_list,
                0,
                1024,
                0,
                xlib::XA_WINDOW,
                &mut actual_type,
                &mut actual_format,
                &mut nitems,
                &mut bytes_after,
                &mut prop,
            );

            if status == 0 && !prop.is_null() && nitems > 0 {
                let windows =
                    std::slice::from_raw_parts(prop as *const xlib::Window, nitems as usize);

                // Find the last window that is not our OSK window
                for window in windows.iter().rev() {
                    if *window != OSK_WINDOW && *window != 0 {
                        LAST_FOCUSED_WINDOW = *window;
                        break;
                    }
                }

                xlib::XFree(prop as *mut _);
            }

            xlib::XCloseDisplay(display);
        }
    }
}

#[tauri::command]
fn send_key(key: String) {
    #[cfg(target_os = "linux")]
    {
        restore_focus();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    let mut enigo = Enigo::new(&Settings::default()).unwrap();
    // Send a single character or string
    let _ = enigo.text(&key);
    #[cfg(target_os = "linux")]
    {
        let focused = get_focused_window();
    }
}

#[tauri::command]
fn send_special_key(key_type: String) {
    #[cfg(target_os = "linux")]
    {
        restore_focus();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    let mut enigo = Enigo::new(&Settings::default()).unwrap();

    match key_type.as_str() {
        "backspace" => {
            let _ = enigo.key(Key::Backspace, enigo::Direction::Click);
        }
        "enter" => {
            println!("Sending Enter key");
            let _ = enigo.key(Key::Return, enigo::Direction::Click);
        }
        "space" => {
            let _ = enigo.key(Key::Space, enigo::Direction::Click);
        }
        "tab" => {
            println!("Sending Tab key");
            let _ = enigo.key(Key::Tab, enigo::Direction::Click);
        }
        "escape" => {
            let _ = enigo.key(Key::Escape, enigo::Direction::Click);
        }
        "delete" => {
            let _ = enigo.key(Key::Delete, enigo::Direction::Click);
        }
        "pageup" => {
            let _ = enigo.key(Key::PageUp, enigo::Direction::Click);
        }
        "pagedown" => {
            let _ = enigo.key(Key::PageDown, enigo::Direction::Click);
        }
        "begin" => {
            let _ = enigo.key(Key::Begin, enigo::Direction::Click);
        }
        "end" => {
            let _ = enigo.key(Key::End, enigo::Direction::Click);
        }
        "shift" => {
            let _ = enigo.key(Key::Shift, enigo::Direction::Click);
        }
        "control" => {
            let _ = enigo.key(Key::Control, enigo::Direction::Click);
        }
        "alt" => {
            let _ = enigo.key(Key::Alt, enigo::Direction::Click);
        }
        "capslock" => {
            let _ = enigo.key(Key::CapsLock, enigo::Direction::Click);
        }
        "altgr" => {
            let _ = enigo.key(Key::Alt, enigo::Direction::Click);
        }
        "menu" => {
            let _ = enigo.key(Key::LMenu, enigo::Direction::Click);
        }
        "home" => {
            let _ = enigo.key(Key::Meta, enigo::Direction::Click);
        }
        _ => {}
    }
}

#[tauri::command]
fn send_key_combination(modifiers: Vec<String>, key: String) {
    #[cfg(target_os = "linux")]
    {
        restore_focus();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    let mut enigo = Enigo::new(&Settings::default()).unwrap();

    // Press modifiers
    for modifier in &modifiers {
        match modifier.as_str() {
            "shift" => {
                let _ = enigo.key(Key::Shift, enigo::Direction::Press);
            }
            "control" | "ctrl" => {
                let _ = enigo.key(Key::Control, enigo::Direction::Press);
            }
            "alt" => {
                let _ = enigo.key(Key::Alt, enigo::Direction::Press);
            }
            _ => {}
        }
    }

    // Press the main key
    let _ = enigo.text(&key);

    // Release modifiers
    for modifier in modifiers.iter().rev() {
        match modifier.as_str() {
            "shift" => {
                let _ = enigo.key(Key::Shift, enigo::Direction::Release);
            }
            "control" | "ctrl" => {
                let _ = enigo.key(Key::Control, enigo::Direction::Release);
            }
            "alt" => {
                let _ = enigo.key(Key::Alt, enigo::Direction::Release);
            }
            _ => {}
        }
    }
}

#[tauri::command]
#[cfg(target_os = "linux")]
fn set_window_opacity(app: tauri::AppHandle, opacity: f64) -> Result<(), String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let window = app
        .get_webview_window("main")
        .ok_or("Failed to get window")?;

    if let Ok(handle) = window.window_handle() {
        if let RawWindowHandle::Xlib(xlib_handle) = handle.as_raw() {
            unsafe {
                let display = xlib::XOpenDisplay(std::ptr::null());
                if display.is_null() {
                    return Err("Failed to open display".to_string());
                }

                // Set _NET_WM_WINDOW_OPACITY
                let opacity_atom = xlib::XInternAtom(
                    display,
                    b"_NET_WM_WINDOW_OPACITY\0".as_ptr() as *const i8,
                    0,
                );

                // Convert opacity (0.0-1.0) to cardinal value (0-0xFFFFFFFF)
                let opacity_value = (opacity * 0xFFFFFFFF_u32 as f64) as c_ulong;

                xlib::XChangeProperty(
                    display,
                    xlib_handle.window,
                    opacity_atom,
                    xlib::XA_CARDINAL,
                    32,
                    xlib::PropModeReplace,
                    &opacity_value as *const c_ulong as *const u8,
                    1,
                );

                xlib::XFlush(display);
                xlib::XCloseDisplay(display);
            }
        }
    }

    Ok(())
}

#[tauri::command]
#[cfg(not(target_os = "linux"))]
fn set_window_opacity(_app: tauri::AppHandle, _opacity: f64) -> Result<(), String> {
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Configure window for on-screen keyboard
            let window = app.get_webview_window("main").unwrap();
            window.set_always_on_top(true)?;

            #[cfg(target_os = "linux")]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(handle) = window.window_handle() {
                    if let RawWindowHandle::Xlib(xlib_handle) = handle.as_raw() {
                        set_window_no_focus(xlib_handle.window);
                    }
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            send_key,
            send_special_key,
            send_key_combination,
            save_focused_window,
            set_window_opacity
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
