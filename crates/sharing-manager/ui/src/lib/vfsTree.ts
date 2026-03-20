/**
 * 虚拟路径规范化、挂载重叠检测、树构建 — 逻辑自旧版 ui-old/js/app.js 迁移
 */
import type { Mount, TreeNode, VirtualDir } from '@/types/config'

/** 统一虚拟路径格式：以 / 开头，合并重复斜杠 */
export function normalizePath(p: string): string {
  const s = String(p || '')
    .trim()
    .replace(/\/+/g, '/')
  return s.startsWith('/') ? s : '/' + s
}

/** 判断挂载是否过期 */
export function isMountExpired(expiresAt: string | null | undefined): boolean {
  if (!expiresAt) return false
  return new Date(expiresAt) < new Date()
}

/** 检查新挂载路径是否与已有挂载覆盖（前缀关系） */
export function checkMountOverlap(
  virtualPath: string,
  mounts: Mount[],
  excludeMountIndex: number,
): Mount | null {
  const a = normalizePath(virtualPath)
  for (let i = 0; i < mounts.length; i++) {
    if (i === excludeMountIndex) continue
    const b = normalizePath(mounts[i].virtual_path)
    if (a === b || a.startsWith(b + '/') || b.startsWith(a + '/')) {
      return mounts[i]
    }
  }
  return null
}

/** path -> mount 下标 */
export function buildPathToMountIndex(mounts: Mount[]): Map<string, number> {
  const map = new Map<string, number>()
  mounts.forEach((m, i) => {
    const p = normalizePath(m.virtual_path).replace(/\/$/, '') || '/'
    map.set(p, i)
  })
  return map
}

/**
 * 将 virtual_dirs 与 mounts 合并为单棵树（根为 type root）
 */
export function mountsToTree(mounts: Mount[], virtualDirs: VirtualDir[]): TreeNode {
  const root: TreeNode = { type: 'root', id: '', name: '/', path: '/', children: [] }
  const pathToNode = new Map<string, TreeNode>()
  pathToNode.set('/', root)

  for (const vd of virtualDirs || []) {
    const p = normalizePath(vd.path).replace(/\/$/, '') || '/'
    if (p === '/') continue
    const segs = p.slice(1).split('/')
    let parentPath = '/'
    let parent = root
    for (const seg of segs) {
      const fullPath = parentPath === '/' ? '/' + seg : parentPath + '/' + seg
      let node = pathToNode.get(fullPath)
      if (!node) {
        node = {
          type: 'vdir',
          id: seg,
          name: vd.name || seg,
          path: fullPath,
          accessCode: vd.access_code || null,
          children: [],
        }
        pathToNode.set(fullPath, node)
        parent.children.push(node)
      }
      parent = node
      parentPath = fullPath
    }
  }

  for (const m of mounts || []) {
    if (!m.enabled) continue
    const pathNorm = normalizePath(m.virtual_path).replace(/\/$/, '') || '/'
    const segments = pathNorm === '/' ? [] : pathNorm.slice(1).split('/')
    let parentPath = '/'
    let parent = root

    for (let i = 0; i < segments.length; i++) {
      const seg = segments[i]
      const fullPath = parentPath === '/' ? '/' + seg : parentPath + '/' + seg
      let node = pathToNode.get(fullPath)
      const isLast = i === segments.length - 1

      if (!node) {
        if (isLast) {
          const looksLikeFile = !!m.real_is_file
          node = {
            type: looksLikeFile ? 'file' : 'dir',
            id: seg,
            name: m.name || seg,
            path: fullPath,
            realPath: m.real_path,
            accessCode: m.access_code || null,
            expiresAt: m.expires_at || null,
            children: [],
          }
        } else {
          node = { type: 'vdir', id: seg, name: seg, path: fullPath, children: [] }
        }
        pathToNode.set(fullPath, node)
        parent.children.push(node)
      } else if (isLast) {
        const looksLikeFile = !!m.real_is_file
        node.type = looksLikeFile ? 'file' : 'dir'
        node.realPath = m.real_path
        node.accessCode = m.access_code || null
        node.expiresAt = m.expires_at || null
        if (m.name) node.name = m.name
      }
      parent = node
      parentPath = fullPath
    }
  }
  return root
}

/** 对树子节点按 id 排序（展示稳定） */
export function sortTreeChildren(node: TreeNode): void {
  if (!node.children?.length) return
  node.children.sort((a, b) => (a.id || '').localeCompare(b.id || ''))
  node.children.forEach(sortTreeChildren)
}
