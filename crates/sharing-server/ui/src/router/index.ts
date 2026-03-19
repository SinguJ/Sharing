/**
 * Vue Router 配置
 *
 * base 为 /share/（与 Vite、Axum 静态回退一致），采用 HTML5 history。
 * 路径：/share/{root}/{…} 由单条 catch-all 解析，避免 :root 与多段路径匹配顺序问题。
 */
import { createRouter, createWebHistory } from 'vue-router'
import FileBrowser from '../views/FileBrowser.vue'

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: [
    // Vue Router 4 要求 path 以 / 开头；空串会抛错导致整页白屏
    { path: '/', name: 'share-home', component: FileBrowser },
    {
      path: '/:pathMatch(.*)*',
      name: 'share-browse',
      component: FileBrowser,
    },
  ],
})

export default router
