<script setup lang="ts">
/**
 * 主界面 TreeTable「权限」列：仅用图标表示布尔权限，颜色区分允许/禁止，title 为中文说明。
 */
import { computed } from 'vue'
import type { DirPermissions } from '@/types/config'

const props = defineProps<{
  permissions: DirPermissions
}>()

type PermItem = { title: string; icon: string; on: boolean }

const items = computed<PermItem[]>(() => {
  const p = props.permissions
  return [
    { title: '文件下载', icon: 'pi pi-download', on: p.download },
    { title: '目录下载', icon: 'pi pi-folder-open', on: p.dir_download },
    { title: '预览', icon: 'pi pi-eye', on: p.preview },
    { title: '文件上传', icon: 'pi pi-upload', on: p.upload },
    { title: '目录上传', icon: 'pi pi-folder-plus', on: p.dir_upload },
    { title: '删除', icon: 'pi pi-trash', on: p.delete },
    { title: '重命名', icon: 'pi pi-pencil', on: p.rename },
    { title: '移动', icon: 'pi pi-arrows-h', on: p.move },
  ]
})
</script>

<template>
  <span class="main-vfs-perm-icons" role="group" aria-label="文件系统权限">
    <i
      v-for="(it, idx) in items"
      :key="idx"
      :class="[it.icon, it.on ? 'main-vfs-perm-icons__i--on' : 'main-vfs-perm-icons__i--off']"
      class="main-vfs-perm-icons__i"
      :title="it.title + (it.on ? '：允许' : '：禁止')"
    />
  </span>
</template>
