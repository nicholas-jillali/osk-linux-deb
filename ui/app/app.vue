<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

useHead({
  title: 'On-Screen Keyboard',
  meta: [
    { name: 'viewport', content: 'width=device-width, initial-scale=1' }
  ],
  link: [
    { rel: 'icon', href: '/favicon.ico' }
  ],
  htmlAttrs: {
    lang: 'en'
  }
})

const { selectedLayout } = useLayout()

const layoutItems = ref([
  'En (QWERTY)', 'Fr (AZERTY)'
])

// Load saved preferences from localStorage
const savedOpacity = Number.parseInt(localStorage.getItem('osk-opacity') ?? '', 10)
const opacity = ref(Number.isNaN(savedOpacity) ? 90 : Math.min(100, Math.max(50, savedOpacity)))

const appConfig = useAppConfig()

const savedColor = localStorage.getItem('osk-primary-color')
if (savedColor) {
  appConfig.ui.colors.primary = savedColor
}

const setPrimaryColor = (color: string) => {
  appConfig.ui.colors.primary = color
  localStorage.setItem('osk-primary-color', color)
}

// Overlay mode (Linux/XWayland): the window has no title bar, so the header
// moves it and offers minimize / close buttons.
const isOverlay = ref(false)
const collapsed = ref(false)

const applyOpacity = async (value: number) => {
  let native = false
  try {
    native = await invoke<boolean>('set_window_opacity', { opacity: value / 100 })
  } catch (error) {
    console.error('Error setting opacity:', error)
  }
  // Fall back to CSS (the window is transparent) where the platform cannot do it.
  document.documentElement.style.setProperty('--osk-opacity', native ? '1' : String(value / 100))
}

watch(opacity, (newOpacity) => {
  localStorage.setItem('osk-opacity', newOpacity.toString())
  applyOpacity(newOpacity)
})

let unlistenRestore: UnlistenFn | null = null

onMounted(async () => {
  try {
    isOverlay.value = (await invoke<string>('window_mode')) === 'overlay'
  } catch {
    isOverlay.value = false
  }
  document.documentElement.classList.toggle('osk-overlay', isOverlay.value)
  applyOpacity(opacity.value)

  const saved = localStorage.getItem('osk-position')
  if (isOverlay.value && saved) {
    const [x, y] = saved.split(',').map(Number)
    // After the window has been placed at its default spot on first map.
    if (Number.isFinite(x) && Number.isFinite(y)) {
      setTimeout(() => invoke('move_window_to', { x, y }).catch(() => {}), 150)
    }
  }

  // Launching the app again while it runs restores this keyboard instead.
  unlistenRestore = await listen('osk-restore', () => {
    if (collapsed.value) setCollapsed(false)
  }).catch(() => null)
})

onBeforeUnmount(() => unlistenRestore?.())

// --- Dragging the overlay (by its header, or the minimized button) ---
let drag: { pointerX: number, pointerY: number, windowX: number, windowY: number } | null = null
let dragStart: { x: number, y: number } | null = null
let dragged = false
let pendingMove: { x: number, y: number } | null = null
let moveScheduled = false

// Pointer travel (px) before a press on the minimized button counts as a drag.
const DRAG_THRESHOLD = 4
const NO_DRAG = 'button, a, input, select, textarea, [role="combobox"], [role="slider"]'

const startDrag = async (event: PointerEvent) => {
  ;(event.currentTarget as Element).setPointerCapture(event.pointerId)
  dragStart = { x: event.screenX, y: event.screenY }
  dragged = false
  try {
    const [windowX, windowY] = await invoke<[number, number]>('window_position')
    drag = { pointerX: event.screenX, pointerY: event.screenY, windowX, windowY }
  } catch (error) {
    console.error('Error reading window position:', error)
  }
}

const onDragMove = (event: PointerEvent) => {
  if (!dragStart) return
  if (!dragged && Math.hypot(event.screenX - dragStart.x, event.screenY - dragStart.y) < DRAG_THRESHOLD) return
  dragged = true
  if (!drag) return
  pendingMove = {
    x: Math.round(drag.windowX + event.screenX - drag.pointerX),
    y: Math.round(drag.windowY + event.screenY - drag.pointerY)
  }
  // At most one move per frame.
  if (moveScheduled) return
  moveScheduled = true
  requestAnimationFrame(async () => {
    moveScheduled = false
    if (pendingMove) await invoke('move_window_to', pendingMove).catch(() => {})
  })
}

const endDrag = async () => {
  const moved = dragged && drag
  drag = dragStart = null
  if (!moved) return
  try {
    const [x, y] = await invoke<[number, number]>('window_position')
    localStorage.setItem('osk-position', `${x},${y}`)
  } catch {
    // Position is only remembered as a convenience.
  }
}

const onHeaderPointerDown = (event: PointerEvent) => {
  if (!isOverlay.value || event.button !== 0) return
  if ((event.target as Element).closest(NO_DRAG)) return
  startDrag(event)
}

const onPillPointerDown = (event: PointerEvent) => {
  if (event.button === 0) startDrag(event)
}

// A click on the minimized button restores the keyboard, unless it was dragged.
const onPillClick = () => {
  if (dragged) {
    dragged = false
    return
  }
  setCollapsed(false)
}

const setCollapsed = async (value: boolean) => {
  try {
    await invoke('set_collapsed', { collapsed: value })
    if (isOverlay.value) collapsed.value = value
    document.documentElement.classList.toggle('osk-collapsed', collapsed.value)
  } catch (error) {
    console.error('Error minimizing:', error)
  }
}

const quit = async () => {
  await invoke('quit')
}
</script>

<template>
  <UApp>
    <div
      v-if="collapsed"
      class="flex h-screen w-screen items-center justify-center"
    >
      <UButton
        icon="i-lucide-keyboard"
        size="xl"
        class="size-12 justify-center rounded-full cursor-move"
        aria-label="Show keyboard (drag to move)"
        @pointerdown="onPillPointerDown"
        @pointermove="onDragMove"
        @pointerup="endDrag"
        @pointercancel="endDrag"
        @click="onPillClick"
      />
    </div>

    <UHeader
      v-show="!collapsed"
      class="h-10"
      :class="{ 'cursor-move': isOverlay }"
      :toggle="false"
      @pointerdown="onHeaderPointerDown"
      @pointermove="onDragMove"
      @pointerup="endDrag"
      @pointercancel="endDrag"
    >
      <template #left>
        <UIcon
          v-if="isOverlay"
          name="i-lucide-grip-vertical"
          class="size-4 text-dimmed shrink-0"
        />
        <USelect
          v-model="selectedLayout"
          :items="layoutItems"
          icon="i-heroicons-language"
          variant="subtle"
          class="text-primary h-8 text-xs"
          size="xs"
        />
      </template>

      <template #right>
        <UPopover>
          <UButton
            icon="i-heroicons-cog-6-tooth"
            variant="ghost"
          />
          <template #content>
            <div class="flex flex-col items-center gap-4 p-4 rounded-lg shadow-md">
              <span class="text-sm">Preferences</span>
              <USeparator />
              <div class="flex w-full items-start gap-4">
                <div class="flex flex-col gap-2">
                  <span class="text-xs text-gray-500 h-8 flex items-center">Theme</span>
                  <span class="text-xs text-gray-500 h-8 flex items-center">Opacity</span>
                  <span class="text-xs text-gray-500 h-8 flex items-start pt-1 mt-2">Color</span>
                </div>
                <div class="flex flex-col gap-2">
                  <span class="text-xs text-gray-500 h-8 flex items-center">|</span>
                  <span class="text-xs text-gray-500 h-8 flex items-center">|</span>
                  <span class="text-xs text-gray-500 h-8 flex items-start pt-1 mt-2">|</span>
                </div>
                <div class="flex flex-col w-full gap-4">
                  <UColorModeButton class="h-6 w-8 mt-1" />
                  <USlider
                    v-model="opacity"
                    :min="50"
                    :max="100"
                    :step="5"
                    tooltip
                    class="w-24 h-8 ml-2"
                  />
                  <div class="flex flex-col w-full gap-2">
                    <div class="flex items-center gap-2">
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-red-500 hover:text-red-700 w-5 h-5 "
                        variant="link"
                        color="neutral"
                        @click="setPrimaryColor('red')"
                      />
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-orange-500 hover:text-orange-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('orange')"
                      />
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-yellow-500 hover:text-yellow-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('yellow')"
                      />
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-emerald-500 hover:text-emerald-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('emerald')"
                      />
                    </div>
                    <div class="flex items-center gap-2">
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-cyan-500 hover:text-cyan-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('cyan')"
                      />
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-blue-500 hover:text-blue-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('blue')"
                      />
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-violet-500 hover:text-violet-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('violet')"
                      />
                      <UButton
                        icon="i-heroicons-stop-solid"
                        class="text-pink-500 hover:text-pink-700 w-5 h-5"
                        variant="link"
                        @click="setPrimaryColor('pink')"
                      />
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </template>
        </UPopover>
        <template v-if="isOverlay">
          <UButton
            icon="i-lucide-minus"
            variant="ghost"
            color="neutral"
            aria-label="Minimize keyboard"
            @click="setCollapsed(true)"
          />
          <UButton
            icon="i-lucide-x"
            variant="ghost"
            color="neutral"
            aria-label="Close keyboard"
            @click="quit"
          />
        </template>
      </template>
    </UHeader>

    <UMain v-show="!collapsed">
      <NuxtPage />
    </UMain>
  </UApp>
</template>
