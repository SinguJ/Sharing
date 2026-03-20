/**
 * 主界面只读 TreeTable：由 virtual_dirs + mounts 构建带根行的层级数据。
 */
import type { DirPermissions, Mount, TreeNode as DomainTreeNode, VirtualFileSystem } from '@/types/config'
import type { TreeNode as PrimeTreeNode } from 'primevue/treenode'
import { buildPathToMountIndex, isMountExpired, mountsToTree, normalizePath, sortTreeChildren } from '@/lib/vfsTree'

/** 挂在 TreeTable 行 node.data 上，供列模板与权限图标组件使用 */
export interface MainVfsTableRowData {
  domainType: 'root' | 'vdir' | 'dir' | 'file'
  path: string
  /** 真实路径，仅挂载目录/文件；根与虚拟目录为空串 */
  realPath: string
  accessCode?: string | null
  expiresAt?: string | null
  expired: boolean
  /** 仅挂载行有对象；根与虚拟目录为 null */
  permissions: DirPermissions | null
}

/**
 * 将领域子节点（非 root）映射为 TreeTable 节点。
 */
function mapDomainChild(
  n: DomainTreeNode,
  mounts: Mount[],
  pathToMount: Map<string, number>,
): PrimeTreeNode {
  if (n.type === 'root') {
    throw new Error('mapDomainChild 不应接收 root')
  }
  const key = normalizePath(n.path).replace(/\/$/, '') || '/'
  const mountIdx = n.type === 'dir' || n.type === 'file' ? pathToMount.get(key) : undefined
  const perms =
    mountIdx !== undefined && mounts[mountIdx] ? mounts[mountIdx].permissions : null
  const realPath = n.type === 'dir' || n.type === 'file' ? (n.realPath || '').trim() : ''

  const sortedChildren = n.children?.length
    ? [...n.children].sort((a, b) => (a.id || '').localeCompare(b.id || ''))
    : []
  const children = sortedChildren.length
    ? sortedChildren.map((c) => mapDomainChild(c, mounts, pathToMount))
    : undefined

  const data: MainVfsTableRowData = {
    domainType: n.type,
    path: n.path,
    realPath,
    accessCode: n.accessCode,
    expiresAt: n.expiresAt,
    expired: isMountExpired(n.expiresAt),
    permissions: perms,
  }

  return {
    key,
    label: n.name || n.id || key,
    data,
    children,
  }
}

/**
 * 构建单棵 VFS 的 TreeTable 根数组（仅含一个「/」根节点，子树为其下虚拟路径）。
 */
export function buildMainVfsTreeTableRoots(vfs: VirtualFileSystem): PrimeTreeNode[] {
  const domainRoot = mountsToTree(vfs.mounts || [], vfs.virtual_dirs || [])
  sortTreeChildren(domainRoot)
  const mounts = vfs.mounts || []
  const pathToMount = buildPathToMountIndex(mounts)

  const primeRoot: PrimeTreeNode = {
    key: '/',
    label: '/',
    data: {
      domainType: 'root',
      path: '/',
      realPath: '',
      accessCode: null,
      expiresAt: null,
      expired: false,
      permissions: null,
    } satisfies MainVfsTableRowData,
    children: (domainRoot.children || [])
      .sort((a, b) => (a.id || '').localeCompare(b.id || ''))
      .map((c) => mapDomainChild(c, mounts, pathToMount)),
  }
  return [primeRoot]
}

/**
 * 默认展开根节点，并展开下一层中有子节点的节点，避免首屏全折叠。
 */
export function expandedKeysForMainVfsTable(forest: PrimeTreeNode[]): Record<string, boolean> {
  const out: Record<string, boolean> = {}
  if (!forest.length) return out
  const root = forest[0]
  out[root.key] = true
  for (const c of root.children || []) {
    if (c.children && c.children.length > 0) {
      out[c.key] = true
    }
  }
  return out
}
