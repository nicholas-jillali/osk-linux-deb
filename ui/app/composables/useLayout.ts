export const useLayout = () => {
  const savedLayout = typeof localStorage !== 'undefined' ? localStorage.getItem('osk-layout') : null
  const selectedLayout = useState<string>('selectedLayout', () => savedLayout || 'En (QWERTY)')
  
  // Watch for changes and save to localStorage
  watch(selectedLayout, (newLayout) => {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('osk-layout', newLayout)
    }
  })
  
  const getLayoutFile = () => {
    switch (selectedLayout.value) {
      case 'Fr (AZERTY)':
        return '/azerty.json'
      case 'En (QWERTY)':
      default:
        return '/qwerty.json'
    }
  }
  
  return {
    selectedLayout,
    getLayoutFile
  }
}
