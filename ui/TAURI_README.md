# On-Screen Keyboard (OSK)

A floating on-screen keyboard built with Tauri + Nuxt + Vue.

## Features

✅ **Always on Top** - Stays above all other applications
✅ **Non-Intrusive** - Doesn't steal focus from other apps
✅ **Input Injection** - Sends keystrokes to any focused application
✅ **Full Keyboard Layout** - Complete QWERTY layout with special keys
✅ **Modifier Keys** - Shift, Ctrl, Alt, Caps Lock support

## How It Works

### 1. Window Always on Top
On Linux the app runs through X11 (XWayland on a Wayland desktop): Wayland does not
let apps keep themselves on top or refuse focus. Set `OSK_GDK_BACKEND=wayland` to
override this (the session's own `GDK_BACKEND` is ignored).

- **Wayland desktops (e.g. COSMIC)**: the keyboard is an unmanaged ("override-redirect")
  X11 window, which the compositor always draws on top and never focuses. It has no
  title bar, so its header has a drag handle and minimize / close buttons; minimizing
  shrinks it to a small keyboard button. Set `OSK_OVERLAY=0` to use a normal window.
- **X11 desktops**: a normal window with `alwaysOnTop: true` and `focusable: false`.

### 2. Input Injection
Keystrokes go to whatever application currently has focus, handled in order by a single background thread:
- **Wayland**: through the compositor's virtual keyboard protocol (`zwp_virtual_keyboard_v1`, see `src-tauri/src/wayland_vk.rs`), which reaches native Wayland and XWayland apps alike
- **X11** (or a compositor without that protocol): through the `enigo` crate (libxdo/XTest)

Backspace and Delete repeat while held down.

## Installation

```bash
# Install dependencies
pnpm install

# Install Rust dependencies
cd src-tauri
cargo build
cd ..
```

## Development

```bash
# Run in development mode (hot reload)
pnpm tauri:dev
```

This will:
1. Start the Nuxt dev server on port 3000
2. Launch the Tauri window pointing to the dev server
3. Enable hot module replacement for the UI

## Building

```bash
# Build for production
pnpm tauri:build
```

This creates a standalone executable in `src-tauri/target/release/`.

## Usage

1. Launch the app
2. Click on any input field in another application (browser, text editor, etc.)
3. Use the on-screen keyboard - keys will be sent to the focused app
4. The keyboard window stays on top and doesn't steal focus

## API

The app exposes these Tauri commands from the Rust backend:

### `send_key(key: string, modifiers?: string[])`
Types a character or string, optionally with modifiers held.
```typescript
await invoke('send_key', { key: 'Hello' })
await invoke('send_key', { key: 'c', modifiers: ['control'] }) // Ctrl+C
```

### `send_special_key(keyType: string, modifiers?: string[])`
Sends special keys like Enter, Backspace, arrows, etc.
```typescript
await invoke('send_special_key', { keyType: 'enter' })
await invoke('send_special_key', { keyType: 'tab', modifiers: ['shift'] })
```

Supported keys:
- `backspace`, `enter`, `space`, `tab`, `escape`, `delete`
- `home`, `end`, `pageup`, `pagedown`
- `up`, `down`, `left`, `right`
- `super`, `menu`

Supported modifiers: `shift`, `control`, `alt`, `super`

### `save_focused_window()` / `set_window_opacity(opacity: number)`
Remember the window to type into, and set the keyboard's opacity (0–1), on X11.

## Composable

Use the `useKeyboard` composable in your Vue components:

```vue
<script setup>
const { sendKey, sendSpecialKey } = useKeyboard()

sendKey('a')
sendSpecialKey('enter')
sendKey('c', ['control']) // Ctrl+C
</script>
```

## System Requirements

### Linux
- X11 or Wayland
- May need accessibility permissions depending on distro

### Wayland Note
The keyboard window runs through XWayland automatically; keystrokes are sent through
the Wayland virtual keyboard protocol, so both Wayland and X11 apps receive them.

## Troubleshooting

**Keys not working:**
- Ensure the target application has focus
- Check system accessibility/security settings
- On Wayland, check that your compositor offers `zwp_virtual_keyboard_manager_v1`

**Window not staying on top:**
- Check window manager settings
- Some tiling window managers may override this

**Build errors:**
- Ensure Rust is installed: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Install system dependencies (varies by distro)

## License

MIT
