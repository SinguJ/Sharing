<template>
  <div class="share-app">
    <!-- Toast：供 FileBrowser 等子路由提示「不支持预览」等轻量反馈 -->
    <Toast position="top-center" />
    <router-view />
  </div>
</template>

<script setup lang="ts">
import Toast from 'primevue/toast'
</script>

<style scoped>
.share-app {
  min-height: 100vh;
}
</style>
