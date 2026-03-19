<script setup lang="ts">
/**
 * 主界面 TreeTable「权限」列：仅用图标表示布尔权限，颜色区分允许/禁止，title 为中文说明。
 * 单行排布与固定槽位由 `.main-vfs-treetable` 上 `--main-vfs-perm-slot` / `--main-vfs-perm-gap` 控制；列宽在 App.vue 的 Column style 中指定。
 */
import { computed } from 'vue'
import type { DirPermissions } from '@/types/config'
import ManagerPermSvg from '@/components/ManagerPermSvg.vue'

type PermItemPrime = { title: string; on: boolean; kind: 'prime'; icon: string }
type PermItemSvg = { title: string; on: boolean; kind: 'svg'; svg: 'dir-download' | 'dir-upload' | 'rename' }
type PermItem = PermItemPrime | PermItemSvg

const props = defineProps<{
  permissions: DirPermissions
}>()

const items = computed<PermItem[]>(() => {
  const p = props.permissions
  return [
    { title: '文件下载', kind: 'prime', icon: 'pi pi-download', on: p.download },
    { title: '目录下载', kind: 'svg', svg: 'dir-download', on: p.dir_download },
    { title: '预览', kind: 'prime', icon: 'pi pi-eye', on: p.preview },
    { title: '文件上传', kind: 'prime', icon: 'pi pi-upload', on: p.upload },
    { title: '目录上传', kind: 'svg', svg: 'dir-upload', on: p.dir_upload },
    { title: '删除', kind: 'prime', icon: 'pi pi-trash', on: p.delete },
    { title: '重命名', kind: 'svg', svg: 'rename', on: p.rename },
    { title: '移动', kind: 'prime', icon: 'pi pi-arrows-h', on: p.move },
  ]
})
</script>

<template>
  <span class="main-vfs-perm-icons" role="group" aria-label="文件系统权限">
    <template v-for="(it, idx) in items" :key="idx">
      <ManagerPermSvg
        v-if="it.kind === 'svg'"
        :name="it.svg"
        class="main-vfs-perm-icons__i"
        :class="it.on ? 'main-vfs-perm-icons__i--on' : 'main-vfs-perm-icons__i--off'"
        :title="it.title + (it.on ? '：允许' : '：禁止')"
      />
      <i
        v-else
        :class="[it.icon, it.on ? 'main-vfs-perm-icons__i--on' : 'main-vfs-perm-icons__i--off']"
        class="main-vfs-perm-icons__i"
        :title="it.title + (it.on ? '：允许' : '：禁止')"
      />
    </template>
  </span>
</template>
