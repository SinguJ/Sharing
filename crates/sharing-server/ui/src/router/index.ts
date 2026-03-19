/**
 * Vue Router 配置
 *
 * 整体流程（与 FileBrowser 一致）：
 * - 站点 `/` → 服务端 302 到 `/share`（Axum）
 * - `/share`（path `/`）：多 VFS 展示选择界面；唯一 VFS 则 replace 到 `/share/{root}`
 * - `/share/{root}/…`：pathMatch 捕获后续段，第一段为 root（如 v%3A0）
 *
 * base 为 /share/（Vite、Axum SPA 回退一致），HTML5 history。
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
