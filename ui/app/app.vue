<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core';

useHead({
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

const title = 'Nuxt Starter Template'
const description = 'A production-ready starter template powered by Nuxt UI. Build beautiful, accessible, and performant applications in minutes, not hours.'

useSeoMeta({
  title,
  description,
  ogTitle: title,
  ogDescription: description,
  ogImage: 'https://ui.nuxt.com/assets/templates/nuxt/starter-light.png',
  twitterImage: 'https://ui.nuxt.com/assets/templates/nuxt/starter-light.png',
  twitterCard: 'summary_large_image'
})

const { selectedLayout } = useLayout()

const layoutItems = ref([
  'En (QWERTY)', 'Fr (AZERTY)'
])

// Load saved preferences from localStorage
const savedOpacity = localStorage.getItem('osk-opacity')
const opacity = ref(savedOpacity ? parseInt(savedOpacity) : 90)

const appConfig = useAppConfig()

const savedColor = localStorage.getItem('osk-primary-color')
if (savedColor) {
  appConfig.ui.colors.primary = savedColor
}

const setPrimaryColor = (color: string) => {
  appConfig.ui.colors.primary = color
  localStorage.setItem('osk-primary-color', color)
}

// Watch opacity changes and update window opacity via Tauri command
watch(opacity, async (newOpacity) => {
  localStorage.setItem('osk-opacity', newOpacity.toString())
  try {
    await invoke('set_window_opacity', { opacity: newOpacity / 100 })
  } catch (error) {
    console.error('Error setting opacity:', error)
  }
}, { immediate: true })
</script>

<template>
  <UApp>
    <UHeader class="h-10" :toggle="false">
      <template #left>
        <USelect v-model="selectedLayout" :items="layoutItems" icon="i-heroicons-language" variant="subtle"
          class="text-primary h-8 text-xs" size="xs" />
      </template>

      <template #right>
        <UPopover>
          <UButton icon="i-heroicons-cog-6-tooth" variant="ghost" />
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
                  <USlider v-model="opacity" :min="50" :max="100" :step="5" tooltip class="w-24 h-8 ml-2" />
                  <div class="flex flex-col w-full gap-2">
                    <div class="flex items-center gap-2">
                      <UButton icon="i-heroicons-stop-solid" class="text-red-500 hover:text-red-700 w-5 h-5 "
                        variant="link" color="neutral" @click="setPrimaryColor('red')" />
                      <UButton icon="i-heroicons-stop-solid" class="text-orange-500 hover:text-orange-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('orange')" />
                      <UButton icon="i-heroicons-stop-solid" class="text-yellow-500 hover:text-yellow-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('yellow')" />
                      <UButton icon="i-heroicons-stop-solid" class="text-emerald-500 hover:text-emerald-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('emerald')" />
                    </div>
                    <div class="flex items-center gap-2">
                      <UButton icon="i-heroicons-stop-solid" class="text-cyan-500 hover:text-cyan-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('cyan')" />
                      <UButton icon="i-heroicons-stop-solid" class="text-blue-500 hover:text-blue-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('blue')" />
                      <UButton icon="i-heroicons-stop-solid" class="text-violet-500 hover:text-violet-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('violet')" />
                      <UButton icon="i-heroicons-stop-solid" class="text-pink-500 hover:text-pink-700 w-5 h-5"
                        variant="link" @click="setPrimaryColor('pink')" />
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </template>
        </UPopover>
      </template>
    </UHeader>

    <UMain>
      <NuxtPage />
    </UMain>
  </UApp>
</template>
