import { invoke } from '@tauri-apps/api/core'

export const useKeyboard = () => {
  /**
   * Remember which window should receive keystrokes (Linux/X11).
   */
  const saveFocusedWindow = async () => {
    try {
      await invoke('save_focused_window')
    } catch (error) {
      console.error('Error saving focused window:', error)
    }
  }

  /**
   * Type a character or string into the focused application,
   * optionally with modifiers held (e.g. ['control'] for Ctrl+C).
   */
  const sendKey = async (key: string, modifiers: string[] = []) => {
    try {
      await invoke('send_key', { key, modifiers })
    } catch (error) {
      console.error('Error sending key:', error)
    }
  }

  /**
   * Send a named special key (enter, backspace, home, ...),
   * optionally with modifiers held (e.g. ['shift'] for Shift+Tab).
   */
  const sendSpecialKey = async (keyType: string, modifiers: string[] = []) => {
    try {
      await invoke('send_special_key', { keyType, modifiers })
    } catch (error) {
      console.error('Error sending special key:', error)
    }
  }

  return {
    sendKey,
    sendSpecialKey,
    saveFocusedWindow
  }
}
