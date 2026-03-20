/**
 * 共享页「在线预览」扩展名白名单（前端维护）
 *
 * 说明：服务端在 `preview_extensions` 非空时为白名单；未配置或空列表则不限制扩展名。
 * 此处仅决定是否在双击时尝试预览，避免明显不可内联的类型发起无效请求，并在不支持时给出统一提示。
 */

/** 小写扩展名集合（不含点） */
const PREVIEWABLE_EXTENSIONS = new Set<string>([
  // 文本与标记
  'txt',
  'md',
  'markdown',
  'json',
  'xml',
  'html',
  'htm',
  'css',
  'js',
  'mjs',
  'cjs',
  'ts',
  'tsx',
  'jsx',
  'vue',
  'log',
  'csv',
  'yaml',
  'yml',
  'toml',
  'ini',
  'cfg',
  'conf',
  'sh',
  'bat',
  'ps1',
  // 图片
  'png',
  'jpg',
  'jpeg',
  'gif',
  'webp',
  'svg',
  'bmp',
  'ico',
  // 文档
  'pdf',
  // 浏览器可内联播放的音视频（能否播放仍取决于浏览器与编码）
  'mp4',
  'webm',
  'ogg',
  'mp3',
  'wav',
])

/**
 * 从文件名解析小写扩展名（仅最后一段，无点则空串）
 */
export function shareFileExtensionLower(name: string): string {
  const i = name.lastIndexOf('.')
  if (i < 0 || i === name.length - 1) return ''
  return name.slice(i + 1).toLowerCase()
}

/** 是否允许在共享页尝试双击在线预览（前端策略） */
export function isShareFilePreviewable(name: string): boolean {
  const ext = shareFileExtensionLower(name)
  if (!ext) return false
  return PREVIEWABLE_EXTENSIONS.has(ext)
}
