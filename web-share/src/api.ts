/**
 * Sharing 共享页 API 封装
 * 对接后端 /api/roots、/api/list、/api/file、/api/zip、/api/platform、/api/download-sharing
 * 访问码支持 X-Access-Code 加密传输（优先）或 query/cookie 明文（兼容）
 */

import {
  buildPatchAccessHeaders,
  buildXAccessCodeHeader,
} from './accessCodeEncrypt'

export interface RootInfo {
  id: string
  name?: string
  /** @deprecated 使用 name */
  alias?: string
}

export interface DirEntry {
  name: string
  path: string
  is_dir: boolean
  size?: number
  modified?: string
}

export interface ListResponse {
  path: string
  entries: DirEntry[]
}

export interface PlatformInfo {
  os: string
  arch: string
  platform: string
}

/** 获取共享根目录列表 */
export async function fetchRoots(): Promise<RootInfo[]> {
  const res = await fetch('/api/roots')
  if (!res.ok) return [{ id: 'v:0', name: '默认' }]
  return res.json()
}

/** 设置访问码 Cookie（与后端 cookie 名称一致） */
export function setAccessCodeCookie(root: string, code: string) {
  const safeRoot = String(root).replace(':', '_')
  document.cookie = `sharing_code_${safeRoot}=${encodeURIComponent(code)}; path=/; max-age=86400`
}

/** 从 Cookie 读取访问码 */
export function getAccessCodeFromCookie(root: string): string | null {
  const safeRoot = String(root).replace(':', '_')
  const prefix = `sharing_code_${safeRoot}=`
  const match = document.cookie
    .split(';')
    .map((s) => s.trim())
    .find((s) => s.startsWith(prefix))
  if (!match) return null
  try {
    return decodeURIComponent(match.slice(prefix.length))
  } catch {
    return null
  }
}

/** 获取路径上受保护挂载列表（用于生成加密 Header） */
export async function fetchProtectedMounts(
  root: string,
  path: string
): Promise<string[]> {
  const params = new URLSearchParams({ path: path || '/' })
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/protected-mounts?${params}`,
    { credentials: 'include' }
  )
  if (!res.ok) return []
  const data = (await res.json()) as { protected_mount_paths?: string[] }
  return data.protected_mount_paths ?? []
}

/**
 * 构建请求的 Headers：若有访问码则添加 X-Access-Code（加密），否则返回空对象
 * @param protectedPathsFrom403 可选，403 响应中的 protected_mount_paths，用于重试时避免额外请求
 */
export async function buildAccessHeaders(
  root: string,
  path: string,
  accessCode?: string | null,
  protectedPathsFrom403?: string[] | null
): Promise<Record<string, string>> {
  const code = accessCode ?? getAccessCodeFromCookie(root)
  if (!code) return {}

  const protectedPaths =
    protectedPathsFrom403 && protectedPathsFrom403.length > 0
      ? protectedPathsFrom403
      : await fetchProtectedMounts(root, path)
  if (protectedPaths.length === 0) return {}

  const header = await buildXAccessCodeHeader(code, protectedPaths, path || '/')
  if (!header) return {}
  return { 'X-Access-Code': header }
}

/**
 * 构建 PATCH 请求的 Headers：X-Access-Code、X-Access-Code-Target
 * 若有访问码且 from/to 路径有受保护挂载，则加密并返回；否则返回空对象
 */
export async function buildPatchAccessHeadersAsync(
  root: string,
  fromPath: string,
  toPath: string,
  accessCode?: string | null
): Promise<Record<string, string>> {
  const code = accessCode ?? getAccessCodeFromCookie(root)
  if (!code) return {}

  const [fromProtected, toProtected] = await Promise.all([
    fetchProtectedMounts(root, fromPath),
    fetchProtectedMounts(root, toPath),
  ])
  if (fromProtected.length === 0 && toProtected.length === 0) return {}

  const headers = await buildPatchAccessHeaders(
    code,
    fromProtected,
    toProtected,
    fromPath || '/',
    toPath || '/'
  )
  const out: Record<string, string> = {}
  if (headers['X-Access-Code']) out['X-Access-Code'] = headers['X-Access-Code']
  if (headers['X-Access-Code-Target']) out['X-Access-Code-Target'] = headers['X-Access-Code-Target']
  return out
}

/**
 * 请求目录列表（支持访问码）
 * 优先使用 X-Access-Code 加密 Header；403 时抛出 ACCESS_CODE_REQUIRED，可由调用方弹窗输入后重试
 * @param protectedFrom403 可选，403 响应中的 protected_mount_paths，用于重试时避免额外请求
 */
export async function fetchList(
  root: string,
  path: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<ListResponse> {
  const params = new URLSearchParams({ root: String(root) })
  if (path) params.set('path', path)
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const res = await fetch(`/api/list?${params}`, {
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  if (res.status === 403) {
    const body = (await res.json().catch(() => ({}))) as {
      require_code?: boolean
      protected_mount_paths?: string[]
    }
    if (body.require_code) {
      const err = new Error('ACCESS_CODE_REQUIRED') as Error & {
        protectedMountPaths?: string[]
      }
      err.protectedMountPaths = body.protected_mount_paths
      throw err
    }
  }
  if (!res.ok) throw new Error(await res.text())
  return res.json()
}

/** 获取文件下载 URL */
export function fileUrl(root: string, path: string): string {
  return `/api/file?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`
}

/** 获取目录打包下载 URL */
export function zipUrl(root: string, path: string): string {
  return `/api/zip?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`
}

/** 获取平台信息 */
export async function fetchPlatform(): Promise<PlatformInfo> {
  const res = await fetch('/api/platform')
  if (!res.ok) throw new Error('Failed to fetch platform')
  return res.json()
}

/** 单文件上传，overwrite 为 true 时覆盖已存在文件；支持 X-Access-Code 加密 */
export async function uploadFile(
  root: string,
  path: string,
  file: File,
  overwrite = false,
  accessCode?: string | null
): Promise<{ ok: boolean; path?: string }> {
  const form = new FormData()
  form.append('root', root)
  form.append('path', path)
  if (overwrite) form.append('overwrite', 'true')
  form.append('file', file)
  const accessHeaders = await buildAccessHeaders(root, path, accessCode)
  const res = await fetch('/api/file', {
    method: 'POST',
    body: form,
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  const data = (await res.json()) as { ok?: boolean; path?: string; error?: string }
  if (!res.ok) throw new Error(data.error || '上传失败')
  return { ok: !!data.ok, path: data.path }
}

/** 获取预览 URL（inline 展示，需配置 preview_extensions） */
export function previewUrl(root: string, path: string): string {
  return `/api/preview?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`
}

/** 删除文件或目录；优先使用 X-Access-Code 加密（不再传 code 明文） */
export async function deleteEntry(
  root: string,
  path: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const accessHeaders = await buildAccessHeaders(root, path, code)
  const res = await fetch('/api/delete', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...accessHeaders },
    body: JSON.stringify({ root, path }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '删除失败')
  return { ok: !!data.ok }
}

/** 重命名文件或目录；优先使用 X-Access-Code 加密（ legacy API 仅校验源路径） */
export async function renameEntry(
  root: string,
  path: string,
  newName: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const accessHeaders = await buildAccessHeaders(root, path, code)
  const res = await fetch('/api/rename', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...accessHeaders },
    body: JSON.stringify({ root, path, new_name: newName }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '重命名失败')
  return { ok: !!data.ok }
}

/** 移动文件或目录；优先使用 X-Access-Code 加密（ legacy API 仅校验源路径） */
export async function moveEntry(
  root: string,
  path: string,
  target: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const accessHeaders = await buildAccessHeaders(root, path, code)
  const res = await fetch('/api/move', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...accessHeaders },
    body: JSON.stringify({ root, path, target }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '移动失败')
  return { ok: !!data.ok }
}

/**
 * 文件检索（基于索引，支持文件名、扩展名筛选）
 * 检索路径为根目录 /，优先使用 X-Access-Code 加密 Header
 * @param protectedFrom403 可选，403 响应中的 protected_mount_paths
 */
export async function fetchSearch(
  root: string,
  q?: string | null,
  ext?: string | null,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<{ entries: DirEntry[] }> {
  const params = new URLSearchParams({ root: String(root) })
  if (q?.trim()) params.set('q', q.trim())
  if (ext?.trim()) params.set('ext', ext.trim())
  const accessHeaders = await buildAccessHeaders(
    root,
    '/',
    codeFromPrompt,
    protectedFrom403
  )
  const res = await fetch(`/api/search?${params}`, {
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  if (res.status === 403) {
    const body = (await res.json().catch(() => ({}))) as {
      require_code?: boolean
      protected_mount_paths?: string[]
    }
    if (body.require_code) {
      const err = new Error('ACCESS_CODE_REQUIRED') as Error & {
        protectedMountPaths?: string[]
      }
      err.protectedMountPaths = body.protected_mount_paths
      throw err
    }
  }
  if (!res.ok) throw new Error(await res.text())
  return res.json()
}

/**
 * RESTful：GET /api/roots/:root/items - 目录列表或文件元数据
 * 优先使用 X-Access-Code 加密 Header
 */
export async function fetchItems(
  root: string,
  path: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<{ type: string; path?: string; children?: DirEntry[]; name?: string; size?: number; modified?: string }> {
  const params = new URLSearchParams()
  if (path) params.set('path', path)
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const q = params.toString()
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items${q ? `?${q}` : ''}`, {
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  if (res.status === 403) {
    const body = (await res.json().catch(() => ({}))) as {
      require_code?: boolean
      protected_mount_paths?: string[]
    }
    if (body.require_code) {
      const err = new Error('ACCESS_CODE_REQUIRED') as Error & {
        protectedMountPaths?: string[]
      }
      err.protectedMountPaths = body.protected_mount_paths
      throw err
    }
  }
  if (!res.ok) throw new Error(await res.text())
  return res.json()
}

/** RESTful：POST copy - 复制到目标目录；支持 X-Access-Code 加密 */
export async function postCopy(
  root: string,
  targetPath: string,
  sourcePath: string,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: targetPath })
  const accessHeaders = await buildAccessHeaders(root, targetPath, accessCode)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...accessHeaders },
    body: JSON.stringify({ action: 'copy', source_path: sourcePath }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '复制失败')
  return { ok: !!data.ok }
}

/** RESTful：POST mkdir - 创建目录；支持 X-Access-Code 加密 */
export async function postMkdir(
  root: string,
  parentPath: string,
  folderName: string,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: parentPath })
  const accessHeaders = await buildAccessHeaders(root, parentPath, accessCode)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...accessHeaders },
    body: JSON.stringify({ action: 'mkdir', folder_name: folderName }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '创建目录失败')
  return { ok: !!data.ok }
}

/** RESTful：POST touch - 创建空文件；支持 X-Access-Code 加密 */
export async function postTouch(
  root: string,
  parentPath: string,
  fileName: string,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: parentPath })
  const accessHeaders = await buildAccessHeaders(root, parentPath, accessCode)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...accessHeaders },
    body: JSON.stringify({ action: 'touch', file_name: fileName }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '创建文件失败')
  return { ok: !!data.ok }
}

/** RESTful：content 下载 URL */
export function itemsContentUrl(root: string, path: string): string {
  return `/api/roots/${encodeURIComponent(root)}/items/content?path=${encodeURIComponent(path)}`
}

/** RESTful：preview 预览 URL */
export function itemsPreviewUrl(root: string, path: string): string {
  return `/api/roots/${encodeURIComponent(root)}/items/preview?path=${encodeURIComponent(path)}`
}

/** RESTful：PATCH 重命名或移动，overwrite 为 true 时覆盖已存在目标；支持 X-Access-Code 双 Header */
export async function patchItems(
  root: string,
  fromPath: string,
  toPath: string,
  overwrite = false,
  code?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ from: fromPath, to: toPath })
  if (overwrite) params.set('overwrite', 'true')
  const accessHeaders = await buildPatchAccessHeadersAsync(root, fromPath, toPath, code)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'PATCH',
    headers: { ...accessHeaders },
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '操作失败')
  return { ok: !!data.ok }
}

/** RESTful：DELETE 删除；优先使用 X-Access-Code 加密 */
export async function deleteItems(
  root: string,
  path: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path })
  const accessHeaders = await buildAccessHeaders(root, path, code)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'DELETE',
    headers: { ...accessHeaders },
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '删除失败')
  return { ok: !!data.ok }
}

/** 目录上传（ZIP 文件）；支持 X-Access-Code 加密 */
export async function uploadDir(
  root: string,
  path: string,
  zipFile: File,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const form = new FormData()
  form.append('root', root)
  form.append('path', path)
  form.append('file', zipFile)
  const accessHeaders = await buildAccessHeaders(root, path, accessCode)
  const res = await fetch('/api/dir-upload', {
    method: 'POST',
    body: form,
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '上传失败')
  return { ok: !!data.ok }
}
