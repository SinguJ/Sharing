/**
 * 共享页地址工具
 *
 * 浏览器地址形态：/share/{root}/{segment1}/{segment2}/…
 * root 与每段虚拟路径均经 encodeURIComponent，避免冒号、空格、中文破坏路由。
 */

/**
 * 构建 Vue Router 的 **绝对** location.path（相对当前 history base，如 /share/）
 *
 * 必须以 `/` 开头；若省略，router.push 会把返回值当成相对路径，在子目录里点「首页」会叠出 v:0/v:0/…
 *
 * @param root 如 v:0
 * @param virtualPath 虚拟绝对路径，如 /docs/guide 或 /
 */
export function buildShareBrowsePath(root: string, virtualPath: string): string {
  const r = encodeURIComponent(root)
  const segs = (virtualPath || '/')
    .replace(/^\/+/, '')
    .split('/')
    .filter(Boolean)
    .map((s) => encodeURIComponent(s))
  const tail = segs.length > 0 ? `${r}/${segs.join('/')}` : r
  return `/${tail}`
}

/**
 * Vue Router 对 `:pathMatch(.*)*` 可能给出 string[] 或 string，统一为「已解码的」路径段
 */
export function pathMatchSegments(pathMatch: unknown): string[] {
  if (Array.isArray(pathMatch)) {
    return pathMatch
      .flatMap((p) => String(p).split('/'))
      .map((s) => s.trim())
      .filter(Boolean)
  }
  if (typeof pathMatch === 'string' && pathMatch.trim()) {
    return pathMatch.split('/').filter(Boolean)
  }
  return []
}

/**
 * 第一段为 root id，其余段拼成虚拟路径（以 / 开头）
 */
export function rootAndVirtualFromSegments(segments: string[]): {
  root: string | null
  virtualPath: string
} {
  if (segments.length === 0) return { root: null, virtualPath: '/' }
  const root = segments[0]
  if (segments.length === 1) return { root, virtualPath: '/' }
  return { root, virtualPath: '/' + segments.slice(1).join('/') }
}
