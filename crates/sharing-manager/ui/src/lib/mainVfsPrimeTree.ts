/**
 * 将主界面只读用的领域树（virtual_dirs + mounts）转换为 PrimeVue Tree 的节点结构。
 */
import type { TreeNode as DomainTreeNode } from '@/types/config'
import type { TreeNode as PrimeTreeNode } from 'primevue/treenode'
import { isMountExpired, normalizePath } from '@/lib/vfsTree'

/** 挂在 Prime TreeNode.data 上，供 #vdir / #dir / #file 模板展示访问码、过期态等 */
export interface MainVfsTreePayload {
  path: string
  accessCode?: string | null
  expiresAt?: string | null
  expired: boolean
}

/**
 * 单棵子树映射（不含 type === root 的节点）。
 */
function mapDomainChild(n: DomainTreeNode): PrimeTreeNode {
  if (n.type === 'root') {
    throw new Error('主界面 Tree 不应直接映射 root 节点')
  }
  const key = normalizePath(n.path).replace(/\/$/, '') || '/'
  const expired = isMountExpired(n.expiresAt)
  const icon =
    n.type === 'file' ? 'pi pi-file' : n.type === 'vdir' ? 'pi pi-folder-open' : 'pi pi-folder'

  const sortedChildren = n.children?.length
    ? [...n.children].sort((a, b) => (a.id || '').localeCompare(b.id || ''))
    : []
  const children = sortedChildren.length ? sortedChildren.map((c) => mapDomainChild(c)) : undefined

  return {
    key,
    label: n.name || n.id || key,
    type: n.type,
    icon,
    data: {
      path: n.path,
      accessCode: n.accessCode,
      expiresAt: n.expiresAt,
      expired,
    } satisfies MainVfsTreePayload,
    children,
  }
}

/**
 * 将 mountsToTree 得到的根节点下的 children 转为 PrimeVue Tree 的 value 数组。
 */
export function domainTreeRootChildrenToPrime(children: DomainTreeNode[]): PrimeTreeNode[] {
  if (!children?.length) return []
  return [...children]
    .sort((a, b) => (a.id || '').localeCompare(b.id || ''))
    .map((c) => mapDomainChild(c))
}

/**
 * 默认展开所有「有子节点」的第一层节点，初次进入或切换 VFS 标签时避免全折叠。
 */
export function expandedKeysForFirstLevel(nodes: PrimeTreeNode[]): Record<string, boolean> {
  const out: Record<string, boolean> = {}
  for (const n of nodes) {
    if (n.children && n.children.length > 0) {
      out[n.key] = true
    }
  }
  return out
}
