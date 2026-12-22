//! Native Wayland key injection through `zwp_virtual_keyboard_v1`.
//!
//! The compositor delivers these keys to whichever window has keyboard focus,
//! native Wayland and XWayland alike. Each keysym we need is given its own
//! keycode in a small XKB keymap that grows as new characters are typed, so any
//! Unicode character can be sent regardless of the user's keyboard layout.

use std::io::Write;
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::time::Instant;

use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

/// A modifier key. Compositors such as COSMIC derive the modifier state from
/// the keys pressed, so modifiers are sent as real key presses (with a matching
/// `modifier_map` in the keymap) as well as through the `modifiers` request.
#[derive(Clone, Copy)]
pub struct Mod {
    keysym: &'static str,
    xkb_modifier: &'static str,
    mask: u32,
}

pub const SHIFT: Mod = Mod { keysym: "Shift_L", xkb_modifier: "Shift", mask: 1 };
pub const CONTROL: Mod = Mod { keysym: "Control_L", xkb_modifier: "Control", mask: 1 << 2 };
pub const ALT: Mod = Mod { keysym: "Alt_L", xkb_modifier: "Mod1", mask: 1 << 3 };
pub const SUPER: Mod = Mod { keysym: "Super_L", xkb_modifier: "Mod4", mask: 1 << 6 };
const ALL_MODS: [Mod; 4] = [SHIFT, CONTROL, ALT, SUPER];

/// First XKB keycode we use; evdev keycodes are XKB keycodes minus 8.
const FIRST_KEYCODE: u32 = 9;
/// Highest keycode in an XKB keymap is 255.
const MAX_KEYSYMS: usize = (255 - FIRST_KEYCODE + 1) as usize;
const XKB_V1: u32 = 1;

#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<ZwpVirtualKeyboardManagerV1>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, .. } = event {
            match interface.as_str() {
                "wl_seat" if state.seat.is_none() => {
                    state.seat = Some(registry.bind(name, 1, qh, ()));
                }
                "zwp_virtual_keyboard_manager_v1" => {
                    state.manager = Some(registry.bind(name, 1, qh, ()));
                }
                _ => {}
            }
        }
    }
}

delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ZwpVirtualKeyboardManagerV1);
delegate_noop!(State: ZwpVirtualKeyboardV1);

/// What to press: a character, or a key by its XKB keysym name (e.g. "Return").
pub enum Sym<'a> {
    Char(char),
    Named(&'a str),
}

impl Sym<'_> {
    fn keysym_name(&self) -> String {
        match self {
            // xkbcommon maps "Uxxxx" to the matching keysym for any code point.
            Sym::Char(c) => format!("U{:04X}", *c as u32),
            Sym::Named(n) => (*n).to_owned(),
        }
    }
}

pub struct VirtualKeyboard {
    queue: EventQueue<State>,
    state: State,
    vk: ZwpVirtualKeyboardV1,
    /// keysyms[i] is mapped to keycode FIRST_KEYCODE + i.
    keysyms: Vec<String>,
    keymap_dirty: bool,
    start: Instant,
}

impl VirtualKeyboard {
    /// Connect to the compositor. Fails if not on Wayland or if the compositor
    /// does not offer (or refuses) the virtual keyboard protocol.
    pub fn connect() -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());

        let mut state = State::default();
        queue.roundtrip(&mut state).map_err(|e| e.to_string())?;
        let seat = state.seat.as_ref().ok_or("no wl_seat")?;
        let manager = state
            .manager
            .as_ref()
            .ok_or("compositor has no zwp_virtual_keyboard_manager_v1")?;
        let vk = manager.create_virtual_keyboard(seat, &qh, ());

        let mut kb = Self {
            queue,
            state,
            vk,
            keysyms: preloaded_keysyms(),
            keymap_dirty: true,
            start: Instant::now(),
        };
        // A keymap must be uploaded before any key is sent; this also surfaces
        // an "unauthorized" protocol error right away.
        kb.upload_keymap_if_needed()?;
        kb.sync()?;
        Ok(kb)
    }

    /// Press and release `syms` in order with `modifiers` held.
    pub fn send(&mut self, syms: &[Sym], modifiers: &[Mod]) -> Result<(), String> {
        let mod_names = modifiers.iter().map(|m| m.keysym.to_owned());
        let names: Vec<String> = mod_names.chain(syms.iter().map(Sym::keysym_name)).collect();
        let new = names.iter().filter(|n| !self.keysyms.contains(n)).count();
        if self.keysyms.len() + new > MAX_KEYSYMS {
            // Start a fresh keymap rather than reassigning keycodes mid-send.
            self.keysyms.clear();
        }
        let keycodes: Vec<u32> = names.into_iter().map(|n| self.keycode_for(n)).collect();
        let (mod_codes, key_codes) = keycodes.split_at(modifiers.len());
        self.upload_keymap_if_needed()?;

        let mask = modifiers.iter().fold(0, |m, k| m | k.mask);
        for &code in mod_codes {
            self.key(code, true);
        }
        if mask != 0 {
            self.vk.modifiers(mask, 0, 0, 0);
        }
        for &code in key_codes {
            self.key(code, true);
            self.key(code, false);
        }
        for &code in mod_codes.iter().rev() {
            self.key(code, false);
        }
        if mask != 0 {
            self.vk.modifiers(0, 0, 0, 0);
        }
        self.sync()
    }

    fn key(&self, xkb_keycode: u32, pressed: bool) {
        // evdev keycodes are XKB keycodes minus 8.
        self.vk.key(self.time(), xkb_keycode - 8, u32::from(pressed));
    }

    fn keycode_for(&mut self, name: String) -> u32 {
        let index = match self.keysyms.iter().position(|k| *k == name) {
            Some(i) => i,
            None => {
                self.keysyms.push(name);
                self.keymap_dirty = true;
                self.keysyms.len() - 1
            }
        };
        FIRST_KEYCODE + index as u32
    }

    fn upload_keymap_if_needed(&mut self) -> Result<(), String> {
        if !self.keymap_dirty {
            return Ok(());
        }
        let keymap = build_keymap(&self.keysyms);
        let fd = keymap_fd(keymap.as_bytes())?;
        self.vk.keymap(XKB_V1, fd.as_fd(), keymap.len() as u32 + 1);
        self.keymap_dirty = false;
        Ok(())
    }

    fn sync(&mut self) -> Result<(), String> {
        self.queue
            .roundtrip(&mut self.state)
            .map(|_| ())
            .map_err(|e| format!("wayland: {e}"))
    }

    fn time(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }
}

impl Drop for VirtualKeyboard {
    fn drop(&mut self) {
        self.vk.destroy();
        let _ = self.queue.flush();
    }
}

/// Keysyms mapped from the start: every character on the built-in layouts
/// (printable ASCII, Latin-1, €), the special keys and the modifiers. Typing
/// them never changes the keymap, which would make the focused app recompile
/// it and so delay the key.
fn preloaded_keysyms() -> Vec<String> {
    let chars = (0x20u32..=0x7e)
        .chain(0xa0..=0xff)
        .chain([0x20ac])
        .filter_map(char::from_u32)
        .map(|c| Sym::Char(c).keysym_name());
    let named = [
        "BackSpace", "Return", "Tab", "Escape", "Delete", "Home", "End", "Prior", "Next",
        "Up", "Down", "Left", "Right", "Menu", "Shift_L", "Control_L", "Alt_L", "Super_L",
    ];
    chars.chain(named.iter().map(|n| (*n).to_owned())).collect()
}

fn build_keymap(keysyms: &[String]) -> String {
    let max = FIRST_KEYCODE as usize + keysyms.len().max(1) - 1;
    let mut keycodes = String::new();
    let mut symbols = String::new();
    for (i, sym) in keysyms.iter().enumerate() {
        let code = FIRST_KEYCODE as usize + i;
        keycodes.push_str(&format!("    <K{code}> = {code};\n"));
        symbols.push_str(&format!("    key <K{code}> {{ [ {sym} ] }};\n"));
        if let Some(m) = ALL_MODS.iter().find(|m| m.keysym == sym) {
            symbols.push_str(&format!("    modifier_map {} {{ <K{code}> }};\n", m.xkb_modifier));
        }
    }
    format!(
        "xkb_keymap {{\n\
         xkb_keycodes \"osk\" {{\n    minimum = 8;\n    maximum = {max};\n{keycodes}}};\n\
         xkb_types \"osk\" {{ include \"complete\" }};\n\
         xkb_compatibility \"osk\" {{ include \"complete\" }};\n\
         xkb_symbols \"osk\" {{\n{symbols}}};\n\
         }};\n"
    )
}

/// The keymap is passed to the compositor as a NUL-terminated memfd.
fn keymap_fd(data: &[u8]) -> Result<OwnedFd, String> {
    let raw = unsafe { libc::memfd_create(c"osk-keymap".as_ptr(), libc::MFD_CLOEXEC) };
    if raw < 0 {
        return Err(format!("memfd_create: {}", std::io::Error::last_os_error()));
    }
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut file = std::fs::File::from(fd);
    file.write_all(data).map_err(|e| e.to_string())?;
    file.write_all(&[0]).map_err(|e| e.to_string())?;
    Ok(file.into())
}
