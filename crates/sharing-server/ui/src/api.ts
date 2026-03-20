/**
 * Sharing 共享页 API 封装
 *
 * RESTful 设计，对接：
 * - /api/system/platform、/api/system/client
 * - /api/search
 * - /api/roots、/api/roots/:root/protected-mounts、/api/roots/:root/items
 *
 * 访问码支持 X-Access-Code 加密传输
 */

import {
  buildPatchAccessHeaders,
  buildXAccessCodeHeaderPerMountPrefix,
} from './accessCodeEncrypt'

/**
 * 解析失败响应体为可读文案：优先 JSON 字段 `error` / `message`，否则退回纯文本
 * （后端常返回 `{"error":"路径不存在"}`，不能直接塞进 Error 整段 JSON）
 */
async function readHttpErrorMessage(res: Response): Promise<string> {
  const text = (await res.text()).trim()
  if (!text) return `请求失败（${res.status}）`
  try {
    const j = JSON.parse(text) as { error?: unknown; message?: unknown }
    if (typeof j.error === 'string' && j.error.length > 0) return j.error
    if (typeof j.message === 'string' && j.message.length > 0) return j.message
  } catch {
    /* 非 JSON，使用正文 */
  }
  return text
}

/**
 * 统一处理 HTTP 403：只读一次正文。
 *
 * 若先 `json()` 再 `readHttpErrorMessage`（内部 `text()`），会触发
 * 「Failed to execute 'text' on 'Response': body stream already read」。
 */
async function throwIf403Handled(res: Response): Promise<void> {
  if (res.status !== 403) return
  const text = (await res.text()).trim()
  let parsed: {
    require_code?: boolean
    protected_mount_paths?: string[]
    error?: unknown
    message?: unknown
  } = {}
  if (text) {
    try {
      parsed = JSON.parse(text) as typeof parsed
    } catch {
      /* 非 JSON，parsed 保持空 */
    }
  }
  if (parsed.require_code) {
    const err = new Error('ACCESS_CODE_REQUIRED') as Error & {
      protectedMountPaths?: string[]
    }
    err.protectedMountPaths = Array.isArray(parsed.protected_mount_paths)
      ? parsed.protected_mount_paths
      : undefined
    throw err
  }
  const fromJson =
    (typeof parsed.error === 'string' && parsed.error) ||
    (typeof parsed.message === 'string' && parsed.message)
  throw new Error(fromJson || text || '请求失败（403）')
}

export interface RootInfo {
  id: string
  name?: string
}

export interface DirEntry {
  name: string
  path: string
  is_dir: boolean
  size?: number
  modified?: string
  /** 进入该路径是否需要访问码（服务端根据挂载配置计算） */
  access_code_required?: boolean
  /** 须满足的受保护挂载虚拟路径序列（与加密头顺序一致，供本地校验是否已存码） */
  protected_mount_paths?: string[]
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

/** 设置访问码 Cookie */
export function setAccessCodeCookie(root: string, code: string) {
  const safeRoot = String(root).replace(':', '_')
  document.cookie = `sharing_code_${safeRoot}=${encodeURIComponent(code)}; path=/; max-age=86400`
}

/** sessionStorage 键：按 root 存各挂载路径对应的访问码（支持多级不同密码） */
const MOUNT_CODES_STORAGE_PREFIX = 'sharing_mount_codes_v1_'

/** 读取已保存的「挂载虚拟路径 → 访问码」映射（仅当前标签页会话） */
export function getMountAccessCodesMap(root: string): Record<string, string> {
  if (typeof sessionStorage === 'undefined') return {}
  try {
    const raw = sessionStorage.getItem(
      MOUNT_CODES_STORAGE_PREFIX + String(root).replace(/:/g, '_')
    )
    if (!raw) return {}
    const j = JSON.parse(raw) as unknown
    if (!j || typeof j !== 'object' || Array.isArray(j)) return {}
    return j as Record<string, string>
  } catch {
    return {}
  }
}

/** 合并写入各挂载访问码（不清空未出现在 partial 中的已有键） */
export function mergeMountAccessCodes(
  root: string,
  partial: Record<string, string>
): void {
  if (typeof sessionStorage === 'undefined') return
  const cur = getMountAccessCodesMap(root)
  const next = { ...cur }
  for (const [k, v] of Object.entries(partial)) {
    if (v.trim()) next[k] = v.trim()
  }
  sessionStorage.setItem(
    MOUNT_CODES_STORAGE_PREFIX + String(root).replace(/:/g, '_'),
    JSON.stringify(next)
  )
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

/** 获取路径上受保护挂载列表 */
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
 * 构建 X-Access-Code 请求头
 *
 * 门链以 protected-mounts 接口为准（全长）；403 响应里的路径可能是「当前待输入的后缀」，
 * 不能用来决定发几个 token，否则多级时会少发前缀导致永远 403。
 * 已保存的码按顺序加密；遇第一个未保存的码则停止（发前缀），服务端校验后返回下一道门。
 */
export async function buildAccessHeaders(
  root: string,
  path: string,
  accessCode?: string | null,
  _protectedPathsFrom403?: string[] | null
): Promise<Record<string, string>> {
  const single = accessCode ?? getAccessCodeFromCookie(root)
  const byMount = getMountAccessCodesMap(root)

  const protectedPaths = await fetchProtectedMounts(root, path)
  if (protectedPaths.length === 0) return {}

  const header = await buildXAccessCodeHeaderPerMountPrefix(
    protectedPaths,
    path || '/',
    (mp) => {
      const fromMap = byMount[mp]?.trim()
      if (fromMap) return fromMap
      // 仅单门时允许 Cookie/单次明文兜底（多门必须按挂载路径分别存 session）
      if (protectedPaths.length === 1 && single?.trim()) return single.trim()
      return null
    }
  )
  if (!header) return {}
  return { 'X-Access-Code': header }
}

/** 构建 PATCH 双 Header */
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
  if (headers['X-Access-Code-Target'])
    out['X-Access-Code-Target'] = headers['X-Access-Code-Target']
  return out
}

/** 获取平台信息 */
export async function fetchPlatform(): Promise<PlatformInfo> {
  const res = await fetch('/api/system/platform')
  if (!res.ok) throw new Error('Failed to fetch platform')
  return res.json()
}

/**
 * GET /api/roots/:root/items - 目录列表或文件元数据
 * 返回 type、path、children（目录）或 name、size、modified（文件）
 */
export async function fetchItems(
  root: string,
  path: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<{
  type: string
  path?: string
  children?: Array<{ type: string; name: string; path: string; size?: number; modified?: string }>
  name?: string
  size?: number
  modified?: string
}> {
  const params = new URLSearchParams()
  if (path) params.set('path', path)
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const q = params.toString()
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items${q ? `?${q}` : ''}`,
    {
      credentials: 'include',
      headers: { ...accessHeaders },
    }
  )
  await throwIf403Handled(res)
  if (!res.ok) throw new Error(await readHttpErrorMessage(res))
  return res.json()
}

/** 将 fetchItems 的 children 转为 DirEntry[]（供 FileBrowser 使用） */
export function itemsToEntries(
  children: Array<{
    type: string
    name: string
    path: string
    size?: number
    modified?: string
    access_code_required?: boolean
    protected_mount_paths?: string[]
  }>
): DirEntry[] {
  return (children ?? []).map((c) => ({
    name: c.name,
    path: c.path,
    is_dir: c.type === 'directory',
    size: c.size,
    modified: c.modified,
    access_code_required: c.access_code_required === true,
    protected_mount_paths: Array.isArray(c.protected_mount_paths)
      ? c.protected_mount_paths
      : undefined,
  }))
}

/** 获取 content 下载 URL（文件流式 / 目录 ZIP） */
export function itemsContentUrl(root: string, path: string): string {
  return `/api/roots/${encodeURIComponent(root)}/items/content?path=${encodeURIComponent(path)}`
}

/** 获取 preview 预览 URL */
export function itemsPreviewUrl(root: string, path: string): string {
  return `/api/roots/${encodeURIComponent(root)}/items/preview?path=${encodeURIComponent(path)}`
}

/** 弹窗预览：fetch 成功时的载荷（带鉴权头，供 Blob / PDF / 文本分支使用） */
export interface ItemsPreviewResult {
  blob: Blob
  /** 主 MIME，不含 charset 等参数 */
  contentType: string
  /** 后端 `X-Preview-Strategy`，如 `passthrough` */
  previewStrategy: string | null
}

/**
 * GET items/preview：在线预览字节流（与列表相同的 Cookie + X-Access-Code 规则）
 *
 * 403 且 `require_code` 时抛出 `ACCESS_CODE_REQUIRED`（与 fetchItems 一致），供弹窗触发访问码流程。
 */
export async function fetchItemsPreview(
  root: string,
  path: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<ItemsPreviewResult> {
  const params = new URLSearchParams({ path })
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const url = `/api/roots/${encodeURIComponent(root)}/items/preview?${params}`
  const res = await fetch(url, {
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  await throwIf403Handled(res)
  if (!res.ok) throw new Error(await readHttpErrorMessage(res))
  const blob = await res.blob()
  const rawCt = res.headers.get('content-type')?.trim() || 'application/octet-stream'
  const contentType = rawCt.split(';')[0]?.trim() || 'application/octet-stream'
  const previewStrategy = res.headers.get('X-Preview-Strategy')
  return { blob, contentType, previewStrategy }
}

/**
 * GET items/content（目录 ZIP / 文件流）拉取为 Blob
 *
 * 用于目录打包：避免 `<a download>` 长时间无响应；可配合 UI 显示加载态。
 * 携带与 fetchItems 相同的访问码头（Cookie 不足时由 buildAccessHeaders 补全）。
 */
export async function fetchItemsContentBlob(
  root: string,
  path: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<Blob> {
  const params = new URLSearchParams({ path })
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const url = `/api/roots/${encodeURIComponent(root)}/items/content?${params}`
  const res = await fetch(url, {
    credentials: 'include',
    headers: { ...accessHeaders },
  })
  if (!res.ok) {
    throw new Error(await readHttpErrorMessage(res))
  }
  return res.blob()
}

/**
 * 向后端申请一次性 `grant`（须已携带与列表相同的鉴权头），用于无法在 `<a href>` 上带 `X-Access-Code` 时的原生下载 URL
 */
async function mintItemsContentDownloadGrant(
  root: string,
  path: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<string> {
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items/content-grant`,
    {
      method: 'POST',
      credentials: 'include',
      headers: {
        'Content-Type': 'application/json',
        ...accessHeaders,
      },
      body: JSON.stringify({ path }),
    }
  )
  await throwIf403Handled(res)
  if (!res.ok) {
    throw new Error(await readHttpErrorMessage(res))
  }
  const j = (await res.json()) as { grant?: string }
  if (!j.grant || typeof j.grant !== 'string') {
    throw new Error('服务端未返回 grant')
  }
  return j.grant
}

/**
 * 同源触发浏览器原生下载（chunked 写盘，不经 JS 整包 Blob）
 */
function triggerNativeContentDownload(
  pathAndQuery: string,
  filename: string
): void {
  const url = new URL(pathAndQuery, window.location.origin).href
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.rel = 'noopener noreferrer'
  document.body.appendChild(a)
  a.click()
  a.remove()
}

/**
 * GET items/content：目录 ZIP / 单文件等二进制下载
 *
 * 策略（尽量真流式、少占内存）：
 * 1. **无需 `X-Access-Code`**：直接 `<a download>` 同源 URL，由浏览器原生管线拉流。
 * 2. **需要加密头且处于安全上下文**：`showSaveFilePicker` → `fetch` → `pipeTo`（先选保存路径再写）。
 * 3. **需要加密头但无 File System Access**（如局域网 HTTP、Firefox）：`POST content-grant` 换 `grant` 再 `<a download>`。
 * 4. 以上皆不可时的最后手段：`fetchItemsContentBlob`（整包缓冲）。
 */
export async function downloadItemsContentViaStream(
  root: string,
  path: string,
  suggestedFilename: string,
  codeFromPrompt?: string | null,
  protectedFrom403?: string[] | null
): Promise<void> {
  const accessHeaders = await buildAccessHeaders(
    root,
    path,
    codeFromPrompt,
    protectedFrom403
  )
  const params = new URLSearchParams({ path })
  const relContent = `/api/roots/${encodeURIComponent(root)}/items/content?${params.toString()}`

  if (Object.keys(accessHeaders).length === 0) {
    triggerNativeContentDownload(relContent, suggestedFilename)
    return
  }

  const w = window as Window & {
    showSaveFilePicker?: (options?: {
      suggestedName?: string
      types?: Array<{ description: string; accept: Record<string, string[]> }>
    }) => Promise<FileSystemFileHandle>
  }

  const pickFs = w.showSaveFilePicker
  if (
    typeof window !== 'undefined' &&
    window.isSecureContext === true &&
    typeof pickFs === 'function'
  ) {
    let handle: FileSystemFileHandle
    try {
      handle = await pickFs({
        suggestedName: suggestedFilename,
        types: [
          {
            description: 'ZIP 归档',
            accept: { 'application/zip': ['.zip'] },
          },
        ],
      })
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') return
      throw e
    }

    const url = relContent
    const writable = await handle.createWritable()

    let res: Response
    try {
      res = await fetch(url, {
        credentials: 'include',
        headers: { ...accessHeaders },
      })
    } catch (e) {
      await writable.abort().catch(() => {})
      throw e
    }

    try {
      await throwIf403Handled(res)
      if (!res.ok) {
        await writable.abort().catch(() => {})
        throw new Error(await readHttpErrorMessage(res))
      }
      if (!res.body) {
        await writable.abort().catch(() => {})
        throw new Error('响应无 body，无法流式写入')
      }
      await res.body.pipeTo(writable)
    } catch (e) {
      await writable.abort().catch(() => {})
      throw e
    }
    return
  }

  try {
    const grant = await mintItemsContentDownloadGrant(
      root,
      path,
      codeFromPrompt,
      protectedFrom403
    )
    const withGrant = `${relContent}&grant=${encodeURIComponent(grant)}`
    triggerNativeContentDownload(withGrant, suggestedFilename)
  } catch {
    // grant 失败（网络等）时最后退回整包 Blob，避免完全无法下载
    const blob = await fetchItemsContentBlob(
      root,
      path,
      codeFromPrompt,
      protectedFrom403
    )
    const u = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = u
    a.download = suggestedFilename
    a.click()
    URL.revokeObjectURL(u)
  }
}

/**
 * POST /api/roots/:root/items - 单文件上传
 * Query: path, overwrite?；Body: multipart file
 */
export async function postUpload(
  root: string,
  path: string,
  file: File,
  overwrite = false,
  accessCode?: string | null
): Promise<{ ok: boolean; path?: string }> {
  const params = new URLSearchParams({ path: path || '/' })
  if (overwrite) params.set('overwrite', 'true')
  const accessHeaders = await buildAccessHeaders(root, path, accessCode)
  const form = new FormData()
  form.append('file', file)
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'POST',
      body: form,
      credentials: 'include',
      headers: { ...accessHeaders },
    }
  )
  const data = (await res.json()) as { ok?: boolean; path?: string; error?: string }
  if (!res.ok) throw new Error(data.error || '上传失败')
  return { ok: !!data.ok, path: data.path }
}

/**
 * POST /api/roots/:root/items - ZIP 解压（目录上传）
 * Query: path；Body: multipart file + extract=true
 */
export async function postExtractZip(
  root: string,
  path: string,
  zipFile: File,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: path || '/' })
  const accessHeaders = await buildAccessHeaders(root, path, accessCode)
  const form = new FormData()
  form.append('file', zipFile)
  form.append('extract', 'true')
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'POST',
      body: form,
      credentials: 'include',
      headers: { ...accessHeaders },
    }
  )
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '上传失败')
  return { ok: !!data.ok }
}

/** POST copy - 支持 overwrite 覆盖已存在的目标 */
export async function postCopy(
  root: string,
  targetPath: string,
  sourcePath: string,
  overwrite = false,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: targetPath })
  if (overwrite) params.set('overwrite', 'true')
  const accessHeaders = await buildAccessHeaders(root, targetPath, accessCode)
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', ...accessHeaders },
      body: JSON.stringify({ action: 'copy', source_path: sourcePath }),
      credentials: 'include',
    }
  )
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '复制失败')
  return { ok: !!data.ok }
}

/** POST mkdir */
export async function postMkdir(
  root: string,
  parentPath: string,
  folderName: string,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: parentPath })
  const accessHeaders = await buildAccessHeaders(root, parentPath, accessCode)
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', ...accessHeaders },
      body: JSON.stringify({ action: 'mkdir', folder_name: folderName }),
      credentials: 'include',
    }
  )
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '创建目录失败')
  return { ok: !!data.ok }
}

/** POST touch */
export async function postTouch(
  root: string,
  parentPath: string,
  fileName: string,
  accessCode?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path: parentPath })
  const accessHeaders = await buildAccessHeaders(root, parentPath, accessCode)
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', ...accessHeaders },
      body: JSON.stringify({ action: 'touch', file_name: fileName }),
      credentials: 'include',
    }
  )
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '创建文件失败')
  return { ok: !!data.ok }
}

/** PATCH 重命名或移动 */
export async function patchItems(
  root: string,
  fromPath: string,
  toPath: string,
  overwrite = false,
  code?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ from: fromPath, to: toPath })
  if (overwrite) params.set('overwrite', 'true')
  const accessHeaders = await buildPatchAccessHeadersAsync(
    root,
    fromPath,
    toPath,
    code
  )
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'PATCH',
      headers: { ...accessHeaders },
      credentials: 'include',
    }
  )
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '操作失败')
  return { ok: !!data.ok }
}

/** DELETE */
export async function deleteItems(
  root: string,
  path: string,
  code?: string | null
): Promise<{ ok: boolean }> {
  const params = new URLSearchParams({ path })
  const accessHeaders = await buildAccessHeaders(root, path, code)
  const res = await fetch(
    `/api/roots/${encodeURIComponent(root)}/items?${params}`,
    {
      method: 'DELETE',
      headers: { ...accessHeaders },
      credentials: 'include',
    }
  )
  const data = (await res.json()) as { ok?: boolean; error?: string }
  if (!res.ok) throw new Error(data.error || '删除失败')
  return { ok: !!data.ok }
}

/**
 * GET /api/search - 文件检索
 * Query: q, root?, ext?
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
  await throwIf403Handled(res)
  if (!res.ok) throw new Error(await readHttpErrorMessage(res))
  const data = (await res.json()) as { entries?: DirEntry[] }
  const entries = (data.entries ?? []).map((e) => ({
    ...e,
    is_dir: (e as DirEntry & { is_dir?: boolean }).is_dir ?? false,
  }))
  return { entries }
}
