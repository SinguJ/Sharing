/**
 * Sharing 管理端 - 前端入口
 * 与 sharing-server 的共享页一致：Vue 3 + Vite + TypeScript + PrimeVue（Aura）
 */
import { createApp } from 'vue'
import PrimeVue from 'primevue/config'
import Aura from '@primevue/themes/aura'
import ToastService from 'primevue/toastservice'
import ConfirmationService from 'primevue/confirmationservice'
import App from './App.vue'
import './style.css'
import 'primeflex/primeflex.css'
import 'primeicons/primeicons.css'

const app = createApp(App)
app.use(ToastService)
app.use(ConfirmationService)
app.use(PrimeVue, {
  theme: {
    preset: Aura,
    options: {
      prefix: 'p',
      // 与 index.html 根节点 class 一致，全应用默认使用 Aura 暗色 token
      darkModeSelector: '.sharing-app-dark',
    },
  },
})
app.mount('#app')
