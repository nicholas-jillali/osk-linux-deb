import { invoke } from '@tauri-apps/api/core'

export const useKeyboard = () => {
  /**
   * Save the currently focused window (for Linux)
   */
  const saveFocusedWindow = async () => {
    try {
      await invoke('save_focused_window')
    } catch (error) {
      console.error('Error saving focused window:', error)
    }
  }

  /**
   * Send a single character or string to the focused application
   */
  const sendKey = async (key: string) => {
    try {
      await invoke('send_key', { key })
    } catch (error) {
      console.error('Error sending key:', error)
    }
  }

  /**
   * Send a special key (Enter, Backspace, etc.)
   */
  const sendSpecialKey = async (keyType: string) => {
    try {
      await invoke('send_special_key', { keyType })
    } catch (error) {
      console.error('Error sending special key:', error)
    }
  }

  /**
   * Send a key combination (e.g., Ctrl+C, Shift+A)
   */
  const sendKeyCombination = async (modifiers: string[], key: string) => {
    try {
      await invoke('send_key_combination', { modifiers, key })
    } catch (error) {
      console.error('Error sending key combination:', error)
    }
  }

  return {
    sendKey,
    sendSpecialKey,
    sendKeyCombination,
    saveFocusedWindow
  }
}
