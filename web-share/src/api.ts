/**
 * Sharing 共享页 API 封装
 * 对接后端 /api/roots、/api/list、/api/file、/api/zip、/api/platform、/api/download-sharing
 */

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

/** 请求目录列表（支持访问码：403 时需弹窗输入并重试） */
export async function fetchList(
  root: string,
  path: string,
  codeFromPrompt?: string | null
): Promise<ListResponse> {
  const params = new URLSearchParams({ root: String(root) })
  if (path) params.set('path', path)
  if (codeFromPrompt) params.set('code', codeFromPrompt)
  const res = await fetch(`/api/list?${params}`, { credentials: 'include' })
  if (res.status === 403) {
    const body = await res.json().catch(() => ({}))
    if (body.require_code) {
      throw new Error('ACCESS_CODE_REQUIRED')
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

/** 单文件上传，overwrite 为 true 时覆盖已存在文件 */
export async function uploadFile(
  root: string,
  path: string,
  file: File,
  overwrite = false
): Promise<{ ok: boolean; path?: string }> {
  const form = new FormData()
  form.append('root', root)
  form.append('path', path)
  if (overwrite) form.append('overwrite', 'true')
  form.append('file', file)
  const res = await fetch('/api/file', {
    method: 'POST',
    body: form,
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; path?: string; error?: string }
  if (!res.ok) throw new Error(data.error || '上传失败')
  return { ok: !!data.ok, path: data.path }
}

/** 获取预览 URL（inline 展示，需配置 preview_extensions） */
export function previewUrl(root: string, path: string): string {
  return `/api/preview?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`
}

/** 删除文件或目录 */
export async function deleteEntry(
  root: string,
  path: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const res = await fetch('/api/delete', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ root, path, code: code ?? undefined }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '删除失败')
  return { ok: !!data.ok }
}

/** 重命名文件或目录 */
export async function renameEntry(
  root: string,
  path: string,
  newName: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const res = await fetch('/api/rename', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ root, path, new_name: newName, code: code ?? undefined }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '重命名失败')
  return { ok: !!data.ok }
}

/** 移动文件或目录 */
export async function moveEntry(
  root: string,
  path: string,
  target: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const res = await fetch('/api/move', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ root, path, target, code: code ?? undefined }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '移动失败')
  return { ok: !!data.ok }
}

/** 文件检索（基于索引，支持文件名、扩展名筛选） */
export async function fetchSearch(
  root: string,
  q?: string | null,
  ext?: string | null
): Promise<{ entries: DirEntry[] }> {
  const params = new URLSearchParams({ root: String(root) })
  if (q?.trim()) params.set('q', q.trim())
  if (ext?.trim()) params.set('ext', ext.trim())
  const res = await fetch(`/api/search?${params}`, { credentials: 'include' })
  if (res.status === 403) {
    const body = await res.json().catch(() => ({}))
    if (body.require_code) {
      throw new Error('ACCESS_CODE_REQUIRED')
    }
  }
  if (!res.ok) throw new Error(await res.text())
  return res.json()
}

/** RESTful：GET /api/roots/:root/items - 目录列表或文件元数据 */
export async function fetchItems(
  root: string,
  path: string,
  codeFromPrompt?: string | null
): Promise<{ type: string; path?: string; children?: DirEntry[]; name?: string; size?: number; modified?: string }> {
  const params = new URLSearchParams()
  if (path) params.set('path', path)
  if (codeFromPrompt) params.set('code', codeFromPrompt)
  const q = params.toString()
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items${q ? `?${q}` : ''}`, {
    credentials: 'include',
  })
  if (res.status === 403) {
    const body = await res.json().catch(() => ({}))
    if (body.require_code) throw new Error('ACCESS_CODE_REQUIRED')
  }
  if (!res.ok) throw new Error(await res.text())
  return res.json()
}

/** RESTful：POST copy - 复制到目标目录 */
export async function postCopy(
  root: string,
  targetPath: string,
  sourcePath: string
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: targetPath })
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action: 'copy', source_path: sourcePath }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '复制失败')
  return { ok: !!data.ok }
}

/** RESTful：POST mkdir - 创建目录 */
export async function postMkdir(
  root: string,
  parentPath: string,
  folderName: string
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: parentPath })
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ action: 'mkdir', folder_name: folderName }),
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '创建目录失败')
  return { ok: !!data.ok }
}

/** RESTful：POST touch - 创建空文件 */
export async function postTouch(
  root: string,
  parentPath: string,
  fileName: string
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: parentPath })
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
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

/** RESTful：PATCH 重命名或移动，overwrite 为 true 时覆盖已存在目标 */
export async function patchItems(
  root: string,
  fromPath: string,
  toPath: string,
  overwrite = false,
  code?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ from: fromPath, to: toPath })
  if (overwrite) params.set('overwrite', 'true')
  if (code) params.set('code', code)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'PATCH',
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '操作失败')
  return { ok: !!data.ok }
}

/** RESTful：DELETE 删除 */
export async function deleteItems(
  root: string,
  path: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path })
  if (code) params.set('code', code)
  const res = await fetch(`/api/roots/${encodeURIComponent(root)}/items?${params}`, {
    method: 'DELETE',
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '删除失败')
  return { ok: !!data.ok }
}

/** 目录上传（ZIP 文件） */
export async function uploadDir(
  root: string,
  path: string,
  zipFile: File
): Promise<{ ok: boolean }> {
  const form = new FormData()
  form.append('root', root)
  form.append('path', path)
  form.append('file', zipFile)
  const res = await fetch('/api/dir-upload', {
    method: 'POST',
    body: form,
    credentials: 'include',
  })
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '上传失败')
  return { ok: !!data.ok }
}
