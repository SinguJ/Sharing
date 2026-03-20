/**
 * 访问码 AES-GCM 加密
 *
 * 与后端 access.rs 格式一致：
 * - plaintext = access_code | timestamp_utc | access_code_mount_path | request_path
 * - Key = SHA-256(access_code)
 * - Nonce = 16 字符 a-zA-Z0-9，取前 12 字节用于 AES-GCM
 * - 输出格式：base64(ciphertext)@nonce
 */

const SEP = new Uint8Array([0x01])

/** 生成 16 位随机 nonce（a-zA-Z0-9） */
function randomNonce(): string {
  const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'
  let s = ''
  for (let i = 0; i < 16; i++) {
    s += chars.charAt(Math.floor(Math.random() * chars.length))
  }
  return s
}

/** 合并 Uint8Array */
function concat(...arr: Uint8Array[]): Uint8Array {
  const total = arr.reduce((n, a) => n + a.length, 0)
  const out = new Uint8Array(total)
  let offset = 0
  for (const a of arr) {
    out.set(a, offset)
    offset += a.length
  }
  return out
}

/** SHA-256 派生密钥 */
async function deriveKey(accessCode: string): Promise<ArrayBuffer> {
  const data = new TextEncoder().encode(accessCode)
  const hash = await crypto.subtle.digest('SHA-256', data)
  return hash
}

/** 加密单条凭证 */
export async function encryptAccessToken(
  accessCode: string,
  mountPath: string,
  requestPath: string
): Promise<string> {
  const nonce = randomNonce()
  const ts = Math.floor(Date.now() / 1000).toString()

  const enc = new TextEncoder()
  const p0 = enc.encode(accessCode)
  const p1 = enc.encode(ts)
  const p2 = enc.encode(mountPath)
  const p3 = enc.encode(requestPath)

  const plaintext = concat(p0, SEP, p1, SEP, p2, SEP, p3)

  const keyBuffer = await deriveKey(accessCode)
  const cryptoKey = await crypto.subtle.importKey(
    'raw',
    keyBuffer,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt']
  )

  const nonceBytes = new TextEncoder().encode(nonce).slice(0, 12)
  const iv = new Uint8Array(12)
  iv.set(nonceBytes)

  const ciphertext = await crypto.subtle.encrypt(
    {
      name: 'AES-GCM',
      iv,
      tagLength: 128,
    },
    cryptoKey,
    plaintext
  )

  const bytes = new Uint8Array(ciphertext)
  let binary = ''
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i])
  }
  const b64 = btoa(binary)
  return `${b64}@${nonce}`
}

/** 为单路径生成 X-Access-Code Header 值 */
export async function buildXAccessCodeHeader(
  accessCode: string,
  protectedMountPaths: string[],
  requestPath: string
): Promise<string> {
  if (protectedMountPaths.length === 0) return ''

  const tokens: string[] = []
  for (const mp of protectedMountPaths) {
    const t = await encryptAccessToken(accessCode, mp, requestPath)
    tokens.push(t)
  }
  return tokens.join(',')
}

/**
 * 多级受保护挂载：每个挂载点可能对应不同访问码，须分别加密生成 token。
 * resolveCode 返回 null/空则无法组头（由调用方退回无头请求以触发 403 弹窗）。
 */
export async function buildXAccessCodeHeaderPerMount(
  protectedMountPaths: string[],
  requestPath: string,
  resolveCode: (mountPath: string) => string | null | undefined
): Promise<string> {
  if (protectedMountPaths.length === 0) return ''
  const tokens: string[] = []
  for (const mp of protectedMountPaths) {
    const code = resolveCode(mp)?.trim()
    if (!code) return ''
    tokens.push(await encryptAccessToken(code, mp, requestPath))
  }
  return tokens.join(',')
}

/**
 * 按门链顺序生成加密头，遇到第一个本地未保存的访问码即停止（只发已解锁的前缀）。
 * 与服务端「前缀合法则 403 提示下一道门」配套。
 */
export async function buildXAccessCodeHeaderPerMountPrefix(
  protectedMountPaths: string[],
  requestPath: string,
  resolveCode: (mountPath: string) => string | null | undefined
): Promise<string> {
  if (protectedMountPaths.length === 0) return ''
  const tokens: string[] = []
  for (const mp of protectedMountPaths) {
    const code = resolveCode(mp)?.trim()
    if (!code) break
    tokens.push(await encryptAccessToken(code, mp, requestPath))
  }
  return tokens.join(',')
}

/** 为 PATCH 生成 X-Access-Code 与 X-Access-Code-Target */
export async function buildPatchAccessHeaders(
  accessCode: string,
  fromMountPaths: string[],
  toMountPaths: string[],
  fromPath: string,
  toPath: string
): Promise<{ 'X-Access-Code': string; 'X-Access-Code-Target': string }> {
  const src: string[] = []
  const tgt: string[] = []

  for (const mp of fromMountPaths) {
    src.push(await encryptAccessToken(accessCode, mp, fromPath))
  }
  for (const mp of toMountPaths) {
    tgt.push(await encryptAccessToken(accessCode, mp, toPath))
  }

  return {
    'X-Access-Code': src.join(','),
    'X-Access-Code-Target': tgt.join(','),
  }
}
