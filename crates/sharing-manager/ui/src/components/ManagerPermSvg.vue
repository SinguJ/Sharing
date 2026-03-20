<script setup lang="ts">
/**
 * 管理端自定义权限相关描边图标（与 PrimeIcons 并列使用，stroke 继承 currentColor）
 */
defineProps<{
  /** 图标变体：目录下载/上传、重命名、配置权限（盾牌） */
  name: 'dir-download' | 'dir-upload' | 'rename' | 'perm-shield'
}>()
</script>

<template>
  <!-- 目录下载：文件夹 + 向下箭头 -->
  <svg
    v-if="name === 'dir-download'"
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    class="manager-perm-svg"
    aria-hidden="true"
  >
    <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
    <polyline points="12 11 12 17" />
    <polyline points="9 14 12 17 15 14" />
  </svg>
  <!-- 目录上传：文件夹 + 向上箭头 -->
  <svg
    v-else-if="name === 'dir-upload'"
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    class="manager-perm-svg"
    aria-hidden="true"
  >
    <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
    <polyline points="12 17 12 11" />
    <polyline points="9 14 12 11 15 14" />
  </svg>
  <!-- 重命名 -->
  <svg
    v-else-if="name === 'rename'"
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    class="manager-perm-svg"
    aria-hidden="true"
  >
    <path d="M4 7V4h16v3" />
    <path d="M9 20h6" />
    <path d="M12 4v16" />
    <path d="M14 12h6" />
    <path d="M17 9v6" />
  </svg>
  <!-- 配置权限：盾牌 + 锁眼示意 -->
  <svg
    v-else-if="name === 'perm-shield'"
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    class="manager-perm-svg"
    aria-hidden="true"
  >
    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
    <circle cx="12" cy="10" r="2" />
    <line x1="12" y1="12" x2="12" y2="15" />
  </svg>
</template>

<style scoped>
.manager-perm-svg {
  display: inline-block;
  vertical-align: middle;
  width: 1em;
  height: 1em;
  flex-shrink: 0;
}
</style>
