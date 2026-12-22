// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Wayland does not let apps keep themselves above other windows, steer clear
    // of focus or set their opacity; running through XWayland makes these work.
    // Desktops such as COSMIC export GDK_BACKEND=wayland,x11 session-wide, so it
    // is overridden here; set OSK_GDK_BACKEND to choose a backend explicitly.
    #[cfg(target_os = "linux")]
    {
        let backend = std::env::var("OSK_GDK_BACKEND").unwrap_or_else(|_| "x11".into());
        std::env::set_var("GDK_BACKEND", backend);
    }

    app_lib::run();
}
