<template>
  <div
    v-if="layout"
    class="flex flex-col gap-2 p-2 select-none"
    @pointerdown.capture="saveFocusedWindow"
    @mousedown.prevent
  >
    <div
      v-for="(row, rowIndex) in layout.rows"
      :key="rowIndex"
      class="flex gap-1"
    >
      <div class="flex gap-1 flex-1 justify-center">
        <UButton
          v-for="(key, keyIndex) in rowKeys(row).slice(0, -1)"
          :key="keyIndex"
          v-bind="keyProps(key)"
          @pointerdown="onKeyDown($event, key)"
          @pointerup="stopRepeat"
          @pointerleave="stopRepeat"
          @pointercancel="stopRepeat"
        />
      </div>
      <UButton
        v-if="rowKeys(row).length > 0"
        v-bind="keyProps(rowKeys(row).at(-1)!)"
        @pointerdown="onKeyDown($event, rowKeys(row).at(-1)!)"
        @pointerup="stopRepeat"
        @pointerleave="stopRepeat"
        @pointercancel="stopRepeat"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
interface LayoutRow {
  base: string[]
  shift?: string[]
  alt?: string[]
}

interface Layout {
  rows: LayoutRow[]
}

type Modifier = 'shift' | 'caps' | 'ctrl' | 'alt' | 'altgr'

const { getLayoutFile } = useLayout()
const { data: layout } = await useFetch<Layout>(() => getLayoutFile())
const { sendKey, sendSpecialKey, saveFocusedWindow } = useKeyboard()

// Keys in the layout files that toggle a modifier instead of typing.
const MODIFIER_KEYS: Record<string, Modifier> = {
  'i-heroicons-arrow-up': 'shift',
  'i-heroicons-lock-open': 'caps',
  'Ctrl': 'ctrl',
  'Alt': 'alt',
  'Alt Gr': 'altgr'
}

// Keys in the layout files that send a named key to the backend.
const SPECIAL_KEYS: Record<string, string> = {
  'Esc': 'escape',
  'i-heroicons-backspace': 'backspace',
  'i-heroicons-trash': 'delete',
  'i-heroicons-arrows-right-left': 'tab',
  'i-heroicons-arrow-turn-down-left': 'enter',
  'i-heroicons-chevron-double-up': 'home',
  'i-heroicons-chevron-double-down': 'end',
  'i-heroicons-chevron-up': 'pageup',
  'i-heroicons-chevron-down': 'pagedown',
  'i-heroicons-home': 'super',
  'i-heroicons-bars-3': 'menu'
}

const KEY_WIDTHS: Record<string, string> = {
  ' ': 'w-[260px]', // Space
  'i-heroicons-backspace': 'min-w-[80px]',
  'i-heroicons-arrow-turn-down-left': 'min-w-[80px]', // Enter
  'i-heroicons-arrows-right-left': 'min-w-[90px]', // Tab
  'i-heroicons-lock-open': 'min-w-[70px]', // Caps Lock
  'i-heroicons-arrow-up': 'min-w-[110px]', // Shift
  'Ctrl': 'min-w-[60px]',
  'Alt': 'min-w-[60px]',
  'Alt Gr': 'min-w-[60px]',
  'Esc': 'min-w-[50px]'
}

const active = reactive<Record<Modifier, boolean>>({
  shift: false,
  caps: false,
  ctrl: false,
  alt: false,
  altgr: false
})

const isIcon = (key: string) => key.startsWith('i-')

const rowKeys = (row: LayoutRow): string[] => {
  if (active.altgr && row.alt) return row.alt
  if (active.shift && row.shift) return row.shift
  return row.base
}

/** Apply Caps Lock to a single letter (accented ones included). As on a
 *  physical keyboard, Caps Lock + Shift gives lower case. */
const applyCaps = (key: string) => {
  if (!active.caps) return key
  const pattern = active.shift ? /^\p{Lu}$/u : /^\p{Ll}$/u
  if (!pattern.test(key)) return key
  const swapped = active.shift ? key.toLocaleLowerCase() : key.toLocaleUpperCase()
  return swapped.length === 1 ? swapped : key
}

const keyProps = (key: string) => {
  const modifier = MODIFIER_KEYS[key]
  let icon: string | undefined
  if (key === 'i-heroicons-lock-open') {
    icon = active.caps ? 'i-heroicons-lock-closed' : 'i-heroicons-lock-open'
  } else if (isIcon(key)) {
    icon = key
  }
  return {
    icon,
    label: icon ? undefined : applyCaps(key),
    variant: modifier && active[modifier] ? 'solid' : 'subtle',
    size: 'lg',
    class: ['text-md', KEY_WIDTHS[key] ?? 'min-w-[40px]']
  } as const
}

/** Modifiers to hold down while sending a key. Shift is only sent with
 *  special keys: for characters the shift row already has the right symbol. */
const heldModifiers = (includeShift: boolean) => {
  const mods: string[] = []
  if (active.ctrl) mods.push('control')
  if (active.alt) mods.push('alt')
  if (includeShift && active.shift) mods.push('shift')
  return mods
}

const handleKeyPress = async (key: string) => {
  if (!key) return

  const modifier = MODIFIER_KEYS[key]
  if (modifier) {
    active[modifier] = !active[modifier]
    return
  }

  const special = SPECIAL_KEYS[key]
  if (special) {
    await sendSpecialKey(special, heldModifiers(true))
  } else if (isIcon(key)) {
    console.warn('Unhandled special key:', key)
    return
  } else {
    await sendKey(applyCaps(key), heldModifiers(false))
  }

  // One-shot modifiers are released after the next key (Caps Lock and Alt Gr stay on).
  active.shift = false
  active.ctrl = false
  active.alt = false
}

// Keys that repeat while held down, like on a physical keyboard.
const REPEATING_KEYS = new Set(['i-heroicons-backspace', 'i-heroicons-trash'])
const REPEAT_DELAY_MS = 500
const REPEAT_INTERVAL_MS = 33

let repeatDelay: ReturnType<typeof setTimeout> | undefined
let repeatTimer: ReturnType<typeof setInterval> | undefined

const stopRepeat = () => {
  clearTimeout(repeatDelay)
  clearInterval(repeatTimer)
  repeatDelay = repeatTimer = undefined
}

const onKeyDown = (event: PointerEvent, key: string) => {
  if (event.button !== 0) return
  stopRepeat()
  // Captured before handleKeyPress releases the one-shot modifiers, so that
  // e.g. holding Ctrl+Backspace keeps deleting whole words.
  const modifiers = heldModifiers(true)
  handleKeyPress(key)
  if (REPEATING_KEYS.has(key)) {
    repeatDelay = setTimeout(() => {
      repeatTimer = setInterval(() => sendSpecialKey(SPECIAL_KEYS[key]!, modifiers), REPEAT_INTERVAL_MS)
    }, REPEAT_DELAY_MS)
  }
}

// Releasing outside a key, or the window losing the pointer, also ends a repeat.
onMounted(() => {
  window.addEventListener('pointerup', stopRepeat)
  window.addEventListener('blur', stopRepeat)
})
onBeforeUnmount(() => {
  stopRepeat()
  window.removeEventListener('pointerup', stopRepeat)
  window.removeEventListener('blur', stopRepeat)
})
</script>
