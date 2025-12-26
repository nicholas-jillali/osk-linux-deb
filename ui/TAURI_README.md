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
The Tauri window is configured with:
- `alwaysOnTop: true` - Keeps window above others
- `skipTaskbar: true` - Hides from taskbar
- `focus: false` - Prevents stealing focus

### 2. Input Injection
Uses the `enigo` Rust crate to inject keyboard events at the OS level:
- **X11**: Uses XTest extension to synthesize key events
- **Wayland**: Uses uinput for input injection
- Events are sent to whatever application currently has focus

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

The app exposes three Tauri commands from the Rust backend:

### `send_key(key: string)`
Sends a single character or string.
```typescript
await invoke('send_key', { key: 'a' })
await invoke('send_key', { key: 'Hello' })
```

### `send_special_key(keyType: string)`
Sends special keys like Enter, Backspace, arrows, etc.
```typescript
await invoke('send_special_key', { keyType: 'enter' })
await invoke('send_special_key', { keyType: 'backspace' })
```

Supported keys:
- `backspace`, `enter`, `space`, `tab`, `escape`, `delete`
- `up`, `down`, `left`, `right`
- `shift`, `control`, `alt`, `capslock`

### `send_key_combination(modifiers: string[], key: string)`
Sends key combinations with modifiers.
```typescript
await invoke('send_key_combination', { 
  modifiers: ['control'], 
  key: 'c' 
}) // Ctrl+C
```

## Composable

Use the `useKeyboard` composable in your Vue components:

```vue
<script setup>
const { sendKey, sendSpecialKey, sendKeyCombination } = useKeyboard()

// Send a key
sendKey('a')

// Send special key
sendSpecialKey('enter')

// Send combination
sendKeyCombination(['control'], 'c')
</script>
```

## System Requirements

### Linux
- X11 or Wayland
- May need accessibility permissions depending on distro

### Wayland Note
On Wayland, you may need to run with specific environment variables:
```bash
WAYLAND_DISPLAY=wayland-0 ./osk
```

## Troubleshooting

**Keys not working:**
- Ensure the target application has focus
- Check system accessibility/security settings
- On Wayland, verify uinput permissions

**Window not staying on top:**
- Check window manager settings
- Some tiling window managers may override this

**Build errors:**
- Ensure Rust is installed: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Install system dependencies (varies by distro)

## License

MIT
