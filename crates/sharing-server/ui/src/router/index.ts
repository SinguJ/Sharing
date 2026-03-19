/**
 * Vue Router 配置
 * base 为 /share，与后端路由一致
 * 使用 hash 模式以便路径（含 /）放在 hash 中
 */
import { createRouter, createWebHashHistory } from 'vue-router'
import FileList from '../views/FileBrowser.vue'

const router = createRouter({
  history: createWebHashHistory('/share'),
  routes: [
    { path: '/', component: FileList },
    { path: '/:pathMatch(.*)', component: FileList },
  ],
})

export default router
