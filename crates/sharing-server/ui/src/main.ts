/**
 * Sharing 共享页 - 入口
 * Vite + Vue 3 + TypeScript + PrimeVue Aura 主题（Sharing 语义色预设）
 */
import { createApp } from 'vue'
import PrimeVue from 'primevue/config'
import ToastService from 'primevue/toastservice'
import App from './App.vue'
import router from './router'
import { SharingAura } from './sharingAuraPreset'
import { initShareAppearance } from './theme'
import './share-base.css'
import './share-prime-overrides.css'
import 'primeicons/primeicons.css'

// 在应用渲染前同步 html 上的 `.share-dark`，与下方 darkModeSelector 一致
initShareAppearance()

const app = createApp(App)
app.use(PrimeVue, {
  theme: {
    preset: SharingAura,
    options: {
      prefix: 'p',
      // 与 theme.ts、share-base.css 中的 `html.share-dark` 联动，支持顶栏手动切换
      darkModeSelector: '.share-dark',
    },
  },
})
// 全局 Toast 服务：与 App.vue 中 <Toast /> 成对使用
app.use(ToastService)
app.use(router)
app.mount('#app')
// 与 share-base.css 中 body.share-page 规则配合，确保渐变背景与 min-height 生效（不依赖 :has 的浏览器支持）
document.body.classList.add('share-page')
