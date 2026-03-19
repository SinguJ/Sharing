<script setup lang="ts">
/**
 * 主界面只读文件树：递归展示虚拟路径结构
 */
import type { TreeNode } from '@/types/config'
import { isMountExpired } from '@/lib/vfsTree'
import MainTreeRow from './MainTreeRow.vue'

const props = defineProps<{
  node: TreeNode
  depth?: number
}>()

const depth = props.depth ?? 0

function sortedChildren(n: TreeNode): TreeNode[] {
  if (!n.children?.length) return []
  return [...n.children].sort((a, b) => (a.id || '').localeCompare(b.id || ''))
}

function icon(n: TreeNode): string {
  if (n.type === 'dir') return '📁'
  if (n.type === 'file') return '📄'
  return '📂'
}
</script>

<template>
  <template v-if="node.type === 'root'">
    <MainTreeRow
      v-for="c in sortedChildren(node)"
      :key="c.path"
      :node="c"
      :depth="0"
    />
  </template>
  <template v-else>
    <div
      class="tree-node"
      :style="{ paddingLeft: depth + 'rem' }"
      :class="{ expired: isMountExpired(node.expiresAt) }"
    >
      {{ icon(node) }} {{ node.name || node.id || node.path }}
      <span v-if="node.accessCode" title="有访问码">🔒</span>
    </div>
    <MainTreeRow
      v-for="c in sortedChildren(node)"
      :key="c.path"
      :node="c"
      :depth="depth + 1"
    />
  </template>
</template>
