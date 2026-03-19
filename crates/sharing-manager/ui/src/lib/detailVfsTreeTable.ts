/**
 * VFS 设置详情页可编辑 TreeTable：在领域树基础上附带 mount 下标，供行内操作与双击打开配置。
 */
import type { Mount, TreeNode as DomainTreeNode, VirtualFileSystem } from '@/types/config'
import type { TreeNode as PrimeTreeNode } from 'primevue/treenode'
import {
  buildPathToMountIndex,
  isMountExpired,
  mountsToTree,
  normalizePath,
  sortTreeChildren,
} from '@/lib/vfsTree'

/** 详情页 TreeTable 行 data：与主界面类似，并增加 mountIndex 供权限/配置按钮使用 */
export interface VfsDetailTreeRowData {
  domainType: 'root' | 'vdir' | 'dir' | 'file'
  path: string
  /** 映射的真实路径，仅目录/文件映射行有值 */
  realPath: string
  accessCode?: string | null
  expiresAt?: string | null
  expired: boolean
  /** 对应 `vfs.mounts` 下标；根与虚拟目录为 null */
  mountIndex: number | null
}

/**
 * 将领域子节点映射为 TreeTable 节点（不含 root 类型）。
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
  const mountIdx =
    n.type === 'dir' || n.type === 'file' ? (pathToMount.get(key) ?? null) : null
  const realPath = n.type === 'dir' || n.type === 'file' ? (n.realPath || '').trim() : ''

  const sortedChildren = n.children?.length
    ? [...n.children].sort((a, b) => (a.id || '').localeCompare(b.id || ''))
    : []
  const children = sortedChildren.length
    ? sortedChildren.map((c) => mapDomainChild(c, mounts, pathToMount))
    : undefined

  const data: VfsDetailTreeRowData = {
    domainType: n.type,
    path: n.path,
    realPath,
    accessCode: n.accessCode,
    expiresAt: n.expiresAt,
    expired: isMountExpired(n.expiresAt),
    mountIndex: mountIdx !== undefined && mountIdx !== null && mountIdx >= 0 ? mountIdx : null,
  }

  return {
    key,
    label: n.name || n.id || key,
    data,
    children,
  }
}

/**
 * 构建当前 VFS 详情页 TreeTable 根列表（单根「/」）。
 */
export function buildVfsDetailTreeTableRoots(vfs: VirtualFileSystem): PrimeTreeNode[] {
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
      mountIndex: null,
    } satisfies VfsDetailTreeRowData,
    children: (domainRoot.children || [])
      .sort((a, b) => (a.id || '').localeCompare(b.id || ''))
      .map((c) => mapDomainChild(c, mounts, pathToMount)),
  }
  return [primeRoot]
}
