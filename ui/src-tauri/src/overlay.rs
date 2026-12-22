//! Unmanaged ("override-redirect") window mode, used under XWayland.
//!
//! Wayland compositors such as COSMIC neither keep a normal window above others
//! nor honour "don't focus me" hints, so clicking the keyboard would steal focus
//! from the app being typed into. An override-redirect X11 window is not managed
//! by the window manager: the compositor draws it above everything and never
//! gives it focus. It has no title bar, so the frontend provides its own move,
//! minimize and close controls through the commands in lib.rs.

use std::sync::atomic::{AtomicBool, Ordering};

use gtk::prelude::*;

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Size of the minimized keyboard button, in pixels.
const COLLAPSED_SIZE: i32 = 48;
/// Space left below the keyboard when it first opens, above a bottom panel.
const BOTTOM_GAP: i32 = 64;

/// Use overlay mode when running through XWayland, unless `OSK_OVERLAY=0`.
pub fn wanted() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        && std::env::var("OSK_OVERLAY").map_or(true, |v| v != "0")
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Make the realized, still hidden window override-redirect.
pub fn enable(gw: &gtk::ApplicationWindow) -> bool {
    let Some(gdk_window) = gw.window() else {
        return false;
    };
    gdk_window.set_override_redirect(true);
    // Lets set_collapsed resize it; there is no window manager to resize it.
    gw.set_resizable(true);

    // The compositor only picks up the position of an override-redirect window
    // once it is mapped, so place it (bottom centre) right after mapping.
    gw.connect_map_event(|gw, _| {
        let (w, h) = gw.size();
        let (sx, sy, sw, sh) = screen_rect(gw);
        gw.move_(sx + (sw - w) / 2, sy + sh - h - BOTTOM_GAP);
        gtk::glib::Propagation::Proceed
    });

    ENABLED.store(true, Ordering::Relaxed);
    true
}

pub fn position(gw: &gtk::ApplicationWindow) -> (i32, i32) {
    gw.position()
}

/// Move the window, keeping it fully on screen.
pub fn move_to(gw: &gtk::ApplicationWindow, x: i32, y: i32) {
    let (w, h) = gw.size();
    let (sx, sy, sw, sh) = screen_rect(gw);
    gw.move_(
        x.clamp(sx, (sx + sw - w).max(sx)),
        y.clamp(sy, (sy + sh - h).max(sy)),
    );
}

/// Shrink the window to a small button, or restore it to `full` size.
pub fn set_collapsed(gw: &gtk::ApplicationWindow, collapsed: bool, full: (i32, i32)) {
    let (w, h) = if collapsed { (COLLAPSED_SIZE, COLLAPSED_SIZE) } else { full };
    gw.set_size_request(w, h);
    gw.resize(w, h);
    if !collapsed {
        // Growing back could push it past the screen edge.
        let (x, y) = gw.position();
        let (sx, sy, sw, sh) = screen_rect(gw);
        gw.move_(
            x.clamp(sx, (sx + sw - w).max(sx)),
            y.clamp(sy, (sy + sh - h).max(sy)),
        );
    }
}

/// Geometry (x, y, width, height) of the monitor the window is on.
fn screen_rect(gw: &gtk::ApplicationWindow) -> (i32, i32, i32, i32) {
    let display = gw.display();
    let monitor = gw
        .window()
        .and_then(|w| display.monitor_at_window(&w))
        .or_else(|| display.primary_monitor())
        .or_else(|| display.monitor(0));
    monitor.map_or((0, 0, 1920, 1080), |m| {
        let g = m.geometry();
        (g.x(), g.y(), g.width(), g.height())
    })
}
