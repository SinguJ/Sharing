/**
 * Sharing 管理端 - 前端入口
 * 与 sharing-server 的共享页一致：Vue 3 + Vite + TypeScript + PrimeVue（Aura）
 */
import { createApp } from 'vue'
import PrimeVue from 'primevue/config'
import Aura from '@primevue/themes/aura'
import App from './App.vue'
import './style.css'
import 'primeflex/primeflex.css'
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
app.mount('#app')
