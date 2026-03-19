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
      // 固定浅色主题：避免与 body 浅色背景叠加后出现「系统深色 Prime 组件 + 浅色页面」的割裂
      darkModeSelector: false,
    },
  },
})
app.mount('#app')
