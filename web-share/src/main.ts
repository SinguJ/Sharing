/**
 * Sharing 共享页 - 入口
 * Vite + Vue 3 + TypeScript + PrimeVue Aura 主题
 */
import { createApp } from 'vue'
import PrimeVue from 'primevue/config'
import Aura from '@primevue/themes/aura'
import App from './App.vue'
import router from './router'
import './share-base.css'
import 'primeicons/primeicons.css'

const app = createApp(App)
app.use(PrimeVue, {
  theme: {
    preset: Aura,
    options: {
      prefix: 'p',
      darkModeSelector: 'system',
    },
  },
})
app.use(router)
app.mount('#app')
