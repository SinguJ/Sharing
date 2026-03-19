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
// 与 share-base.css 中 body.share-page 规则配合，确保渐变背景与 min-height 生效（不依赖 :has 的浏览器支持）
document.body.classList.add('share-page')
