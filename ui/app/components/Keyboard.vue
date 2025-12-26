<template>
  <div v-if="keys" class="flex flex-col gap-2 p-2" @mousedown="handleMouseDown">
    <div v-for="(row, rowIndex) in keys.rows" :key="rowIndex" class="flex gap-1">
      <div class="flex gap-1 flex-1 justify-center">
        <UButton v-for="(key, keyIndex) in getRowKeys(row).slice(0, -1)" :key="keyIndex"
          :icon="isIcon(key) ? getIcon(key) : undefined" :label="!isIcon(key) ? getKey(key) : undefined"
          variant="subtle" size="lg" :class="getKeyWidth(key)" @click="handleKeyPress(key)" class="text-md" />
      </div>
      <UButton v-if="getRowKeys(row).length > 0"
        :icon="isIcon(getRowKeys(row)[getRowKeys(row).length - 1]) ? getRowKeys(row)[getRowKeys(row).length - 1] : undefined"
        :label="!isIcon(getRowKeys(row)[getRowKeys(row).length - 1]) ? getRowKeys(row)[getRowKeys(row).length - 1] : undefined"
        variant="subtle" size="lg" :class="getKeyWidth(getRowKeys(row)[getRowKeys(row).length - 1])"
        @click="handleKeyPress(getRowKeys(row)[getRowKeys(row).length - 1])" class="text-md" />
    </div>
  </div>
</template>

<script setup lang="ts">
const { getLayoutFile } = useLayout()
const { data: keys } = await useFetch(() => getLayoutFile())
const { sendKey, sendSpecialKey, saveFocusedWindow } = useKeyboard()

const handleMouseDown = () => {
  saveFocusedWindow()
}

const shiftActive = ref(false)
const altActive = ref(false)
const capsLockActive = ref(false)

const isIcon = (key: string) => {
  return key.startsWith('i-heroicons-')
}

const getIcon = (key: string) => {
  if (key.includes('lock')) {
    if (capsLockActive.value) {
      return 'i-heroicons-lock-open'
    } else {
      return 'i-heroicons-lock-closed'
    }
  }
  return key
}

const getKey = (key: string) => {
  if (capsLockActive.value && /^[a-z]$/.test(key)) {
    return key.toUpperCase()
  }
  return key
}

const getKeyWidth = (key: string) => {
  // Define special widths for certain keys
  const keyWidths: Record<string, string> = {
    ' ': 'w-[260px]', // Space bar
    'i-heroicons-backspace': 'min-w-[80px]',
    'i-heroicons-arrow-turn-down-left': 'min-w-[80px]', // Enter
    'i-heroicons-arrows-right-left': 'min-w-[90px]', // Tab
    'i-heroicons-lock-open': 'min-w-[70px]', // Caps Lock
    'i-heroicons-lock-closed': 'min-w-[70px]', // Caps Lock
    'i-heroicons-arrow-up': 'min-w-[110px]', // Shift
    'Ctrl': 'min-w-[60px]',
    'Alt': 'min-w-[60px]',
    'Alt Gr': 'min-w-[60px]',
    'Esc': 'min-w-[50px]'
  }

  return keyWidths[key] || 'min-w-[40px]'
}

const getRowKeys = (row: any) => {
  if (altActive.value && row.alt) {
    return row.alt
  } else if (shiftActive.value && row.shift) {
    return row.shift
  } else {
    return row.base
  }
}

const handleKeyPress = async (key: string) => {
  if (key === '' || !key) return

  // Handle modifier keys
  if (key === 'i-heroicons-arrow-up' || key === 'i-heroicons-chevron-double-up') {
    shiftActive.value = !shiftActive.value
    return
  }

  if (key === 'i-heroicons-lock-open') {
    capsLockActive.value = !capsLockActive.value
    return
  }

  if (key === 'Alt' || key === 'Alt Gr') {
    altActive.value = !altActive.value
    return
  }

  // Handle special keys based on icon names
  if (isIcon(key)) {
    const iconName = key.split('i-heroicons-').pop()
    // Map icon names to special key actions
    switch (iconName) {
      case 'backspace':
        await sendSpecialKey('backspace')
        break
      case 'trash':
        await sendSpecialKey('delete')
        break
      case 'arrows-right-left':
        await sendSpecialKey('tab')
        break
      case 'chevron-double-up':
        await sendSpecialKey('begin')
        break
      case 'chevron-double-down':
        await sendSpecialKey('end')
        break
      case 'arrow-turn-down-left':
        await sendSpecialKey('enter')
        break
      case 'arrow-up':
        // Handled above as shift
        break
      case 'chevron-up':
        await sendSpecialKey('pageup')
        break
      case 'chevron-down':
        await sendSpecialKey('pagedown')
        break
      case 'lock-open':
      case 'lock-closed':
        // Handled above as caps lock
        break
      case 'home':
        await sendSpecialKey('home')
        break
      case "alt":
        await sendSpecialKey('alt')
        break
      case "control":
        await sendSpecialKey('control')
        break
      case 'alt gr':
        await sendSpecialKey('altgr')
        break
      case 'esc':
        await sendSpecialKey('escape')
        break
      case 'bars-3':
        await sendSpecialKey('menu')
        break
      default:
        console.warn('Unhandled special key:', key)
    }
  } else {
    // Send regular character, capitalize if caps lock is active
    let charToSend = key
    if (capsLockActive.value && key.length === 1 && key.match(/[a-z]/)) {
      charToSend = key.toUpperCase()
    }
    await sendKey(charToSend)
  }

  // Reset shift after key press (but not alt or caps lock)
  if (shiftActive.value) {
    shiftActive.value = false
  }
}
</script>