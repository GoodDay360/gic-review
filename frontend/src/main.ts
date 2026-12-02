import 'virtual:catppuccin.css'
import './styles/main.css'
import 'animate.css'
import 'aos/dist/aos.css'

import AOS from 'aos'
import { createPinia } from 'pinia'
import { createApp } from 'vue'

import App from './App.vue'
import { vuetify } from './plugins/vuetify'
import router from './router'
import { useThemeStore } from './stores/theme'

const app = createApp(App)
app.use(createPinia())
app.use(vuetify)
useThemeStore().init()
app.use(router)
app.mount('#app')

// Animate on scroll: elements with `data-aos` fade in once as they scroll into view.
// AOS watches the DOM, so content loaded later (infinite lists, route changes) works too.
AOS.init({
  once: true,
  duration: 550,
  easing: 'ease-out-cubic',
  offset: 40,
  disable: () => window.matchMedia('(prefers-reduced-motion: reduce)').matches,
})
router.afterEach(() => setTimeout(() => AOS.refresh(), 50))

// AOS finds new `data-aos` elements with a MutationObserver on <html>. Some "focus mode
// bypass" userscripts make observe() on document/<html> silently do nothing, so cards loaded
// after the first paint never get picked up and stay invisible (opacity 0). Watch #app (an
// element they leave alone) as a backup and hand AOS any element it has not set up yet.
// In a normal browser AOS has already set them up, so this does nothing.
const appRoot = document.getElementById('app')
if (appRoot) {
  let pending: ReturnType<typeof setTimeout> | undefined
  new MutationObserver(() => {
    if (pending !== undefined) return
    pending = setTimeout(() => {
      pending = undefined
      if (document.querySelector('[data-aos]:not(.aos-init)')) AOS.refreshHard()
    }, 120)
  }).observe(appRoot, { childList: true, subtree: true })
}
