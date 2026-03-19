<script setup lang="ts">
/**
 * VFS 详情中的可交互树行：子目录、挂载、权限、设置、删除（逻辑对齐 ui-old）
 */
import { computed } from 'vue'
import Button from 'primevue/button'
import Tag from 'primevue/tag'
import ManagerPermSvg from '@/components/ManagerPermSvg.vue'
import type { TreeNode } from '@/types/config'
import { isMountExpired } from '@/lib/vfsTree'
import TreeTableRow from './TreeTableRow.vue'

const props = defineProps<{
  node: TreeNode
  depth: number
  vfsIndex: number
  pathToMount: Map<string, number>
  selectedPath: string
}>()

const emit = defineEmits<{
  selectPath: [path: string]
  addVdir: [vfsIndex: number, parentPath: string]
  addMount: [vfsIndex: number, parentPath: string]
  openPerms: [vfsIndex: number, mountIndex: number]
  openNodeConfig: [vfsIndex: number, mountIndex: number, path: string]
  openVdirConfig: [vfsIndex: number, path: string]
  permsStub: []
  removeNode: [path: string]
}>()

/** 随父组件 pathToMount 更新而更新 */
const mountIndex = computed(() => props.pathToMount.get(props.node.path) ?? -1)
const hasMount = computed(() => mountIndex.value >= 0)
const expired = computed(() => isMountExpired(props.node.expiresAt))
const canNest = computed(() => props.node.type === 'vdir' || props.node.type === 'dir')

function sortedChildren(n: TreeNode): TreeNode[] {
  if (!n.children?.length) return []
  return [...n.children].sort((a, b) => (a.id || '').localeCompare(b.id || ''))
}

function icon(n: TreeNode): string {
  if (n.type === 'dir') return '📁'
  if (n.type === 'file') return '📄'
  return '📂'
}

function rowClass(): string {
  const parts = ['tree-table-row']
  if (props.selectedPath === props.node.path) parts.push('selected')
  if (hasMount.value) parts.push('has-mount')
  if (expired.value) parts.push('expired')
  if (props.node.type === 'vdir') parts.push('tree-table-row--vdir')
  if (props.node.type === 'dir') parts.push('tree-table-row--dir')
  if (props.node.type === 'file') parts.push('tree-table-row--file')
  return parts.join(' ')
}

function typeBadge(): string {
  if (props.node.type === 'vdir') return '虚拟目录'
  if (props.node.type === 'dir') return '文件夹挂载'
  if (props.node.type === 'file') return '文件挂载'
  return ''
}
</script>

<template>
  <div>
    <div
      :class="rowClass()"
      :style="{ paddingLeft: 12 + depth * 20 + 'px' }"
      :title="expired ? '已过期未启用' : node.realPath ? `真实路径: ${node.realPath}` : undefined"
      @click.self="emit('selectPath', node.path)"
    >
      <span class="tree-table-label">
        <Tag
          v-if="typeBadge()"
          :value="typeBadge()"
          :severity="node.type === 'vdir' ? 'secondary' : node.type === 'dir' ? 'success' : 'warn'"
        />
        {{ icon(node) }} {{ node.name || node.id || node.path }}
        <i v-if="node.accessCode" class="pi pi-lock tree-access-icon" title="有访问码" aria-hidden="true" />
      </span>
      <span class="tree-table-actions" @click.stop>
        <Button
          v-if="canNest"
          icon="pi pi-folder-plus"
          text
          rounded
          severity="secondary"
          title="子目录"
          @click="emit('addVdir', vfsIndex, node.path)"
        />
        <Button
          v-if="canNest"
          icon="pi pi-link"
          text
          rounded
          severity="secondary"
          title="挂载"
          @click="emit('addMount', vfsIndex, node.path)"
        />
        <Button
          v-if="hasMount"
          text
          rounded
          severity="secondary"
          title="权限"
          @click="emit('openPerms', vfsIndex, mountIndex)"
        >
          <template #icon>
            <ManagerPermSvg name="perm-shield" class="tree-table-perm-btn-icon" />
          </template>
        </Button>
        <Button
          v-else-if="node.type === 'vdir'"
          text
          rounded
          severity="secondary"
          title="该节点尚未挂载，无可配置文件系统权限"
          @click="emit('permsStub')"
        >
          <template #icon>
            <ManagerPermSvg name="perm-shield" class="tree-table-perm-btn-icon" />
          </template>
        </Button>
        <Button
          v-if="hasMount"
          icon="pi pi-cog"
          text
          rounded
          severity="secondary"
          title="设置"
          @click="emit('openNodeConfig', vfsIndex, mountIndex, node.path)"
        />
        <Button
          v-else-if="node.type === 'vdir'"
          icon="pi pi-cog"
          text
          rounded
          severity="secondary"
          title="设置"
          @click="emit('openVdirConfig', vfsIndex, node.path)"
        />
        <Button
          icon="pi pi-trash"
          text
          rounded
          severity="danger"
          title="删除"
          @click="emit('removeNode', node.path)"
        />
      </span>
    </div>
    <TreeTableRow
      v-for="c in sortedChildren(node)"
      :key="c.path"
      :node="c"
      :depth="depth + 1"
      :vfs-index="vfsIndex"
      :path-to-mount="pathToMount"
      :selected-path="selectedPath"
      @select-path="(p) => emit('selectPath', p)"
      @add-vdir="(vi, pp) => emit('addVdir', vi, pp)"
      @add-mount="(vi, pp) => emit('addMount', vi, pp)"
      @open-perms="(vi, mi) => emit('openPerms', vi, mi)"
      @open-node-config="(vi, mi, p) => emit('openNodeConfig', vi, mi, p)"
      @open-vdir-config="(vi, p) => emit('openVdirConfig', vi, p)"
      @perms-stub="emit('permsStub')"
      @remove-node="(p) => emit('removeNode', p)"
    />
  </div>
</template>
