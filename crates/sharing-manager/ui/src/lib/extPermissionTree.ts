/**
 * 权限配置里「扩展名白名单 / 预览扩展名」用的 TreeSelect 选项与键值转换。
 *
 * 一级为类型分组（代码、图片等），二级为具体扩展名；键前缀用于与自定义输入区分。
 */
import type { TreeNode } from 'primevue/treenode'

/** PrimeVue TreeSelect 勾选模式下的选中键结构 */
export type ExtTreeSelectionKeys = Record<
  string,
  { checked?: boolean; partialChecked?: boolean } | boolean | undefined
>

/**
 * 预置分组树：供上传白名单、下载白名单、预览扩展名等 TreeSelect 复用。
 */
export const EXTENSION_CATEGORY_TREE: TreeNode[] = [
  {
    key: 'cat:code',
    label: '代码',
    selectable: false,
    children: [
      { key: 'ext:.js', label: '.js', leaf: true },
      { key: 'ext:.ts', label: '.ts', leaf: true },
      { key: 'ext:.tsx', label: '.tsx', leaf: true },
      { key: 'ext:.jsx', label: '.jsx', leaf: true },
      { key: 'ext:.vue', label: '.vue', leaf: true },
      { key: 'ext:.rs', label: '.rs', leaf: true },
      { key: 'ext:.py', label: '.py', leaf: true },
      { key: 'ext:.go', label: '.go', leaf: true },
      { key: 'ext:.java', label: '.java', leaf: true },
      { key: 'ext:.c', label: '.c', leaf: true },
      { key: 'ext:.cpp', label: '.cpp', leaf: true },
      { key: 'ext:.h', label: '.h', leaf: true },
      { key: 'ext:.cs', label: '.cs', leaf: true },
      { key: 'ext:.rb', label: '.rb', leaf: true },
      { key: 'ext:.php', label: '.php', leaf: true },
      { key: 'ext:.swift', label: '.swift', leaf: true },
      { key: 'ext:.kt', label: '.kt', leaf: true },
    ],
  },
  {
    key: 'cat:image',
    label: '图片',
    selectable: false,
    children: [
      { key: 'ext:.jpg', label: '.jpg', leaf: true },
      { key: 'ext:.jpeg', label: '.jpeg', leaf: true },
      { key: 'ext:.png', label: '.png', leaf: true },
      { key: 'ext:.gif', label: '.gif', leaf: true },
      { key: 'ext:.webp', label: '.webp', leaf: true },
      { key: 'ext:.svg', label: '.svg', leaf: true },
      { key: 'ext:.bmp', label: '.bmp', leaf: true },
      { key: 'ext:.ico', label: '.ico', leaf: true },
    ],
  },
  {
    key: 'cat:video',
    label: '视频',
    selectable: false,
    children: [
      { key: 'ext:.mp4', label: '.mp4', leaf: true },
      { key: 'ext:.webm', label: '.webm', leaf: true },
      { key: 'ext:.mkv', label: '.mkv', leaf: true },
      { key: 'ext:.mov', label: '.mov', leaf: true },
      { key: 'ext:.avi', label: '.avi', leaf: true },
    ],
  },
  {
    key: 'cat:audio',
    label: '音频',
    selectable: false,
    children: [
      { key: 'ext:.mp3', label: '.mp3', leaf: true },
      { key: 'ext:.wav', label: '.wav', leaf: true },
      { key: 'ext:.flac', label: '.flac', leaf: true },
      { key: 'ext:.aac', label: '.aac', leaf: true },
      { key: 'ext:.ogg', label: '.ogg', leaf: true },
    ],
  },
  {
    key: 'cat:doc',
    label: '文档',
    selectable: false,
    children: [
      { key: 'ext:.pdf', label: '.pdf', leaf: true },
      { key: 'ext:.doc', label: '.doc', leaf: true },
      { key: 'ext:.docx', label: '.docx', leaf: true },
      { key: 'ext:.xls', label: '.xls', leaf: true },
      { key: 'ext:.xlsx', label: '.xlsx', leaf: true },
      { key: 'ext:.ppt', label: '.ppt', leaf: true },
      { key: 'ext:.pptx', label: '.pptx', leaf: true },
      { key: 'ext:.txt', label: '.txt', leaf: true },
      { key: 'ext:.md', label: '.md', leaf: true },
      { key: 'ext:.rtf', label: '.rtf', leaf: true },
    ],
  },
  {
    key: 'cat:archive',
    label: '压缩包',
    selectable: false,
    children: [
      { key: 'ext:.zip', label: '.zip', leaf: true },
      { key: 'ext:.rar', label: '.rar', leaf: true },
      { key: 'ext:.7z', label: '.7z', leaf: true },
      { key: 'ext:.tar', label: '.tar', leaf: true },
      { key: 'ext:.gz', label: '.gz', leaf: true },
    ],
  },
]

/** 所有预置叶子扩展名（带点，小写），用于打开弹窗时拆分到树与自定义框 */
export const ALL_PRESET_EXTENSIONS: readonly string[] = (() => {
  const set = new Set<string>()
  for (const g of EXTENSION_CATEGORY_TREE) {
    for (const c of g.children || []) {
      if (c.key?.startsWith('ext:')) {
        set.add(c.key.slice('ext:'.length))
      }
    }
  }
  return Array.from(set)
})()

const presetSet = new Set(ALL_PRESET_EXTENSIONS)

/** 规范扩展名为小写且以 `.` 开头 */
export function normalizeExtToken(raw: string): string {
  const t = raw.trim().toLowerCase()
  if (!t) return ''
  return t.startsWith('.') ? t : `.${t}`
}

/**
 * 扩展名列表 → TreeSelect 勾选键（仅预置叶子会出现在 keys 中）。
 */
export function extListToTreeKeys(exts: string[] | null | undefined): ExtTreeSelectionKeys {
  const keys: ExtTreeSelectionKeys = {}
  if (!exts?.length) return keys
  for (const e of exts) {
    const n = normalizeExtToken(e)
    if (!n || !presetSet.has(n)) continue
    keys[`ext:${n}`] = { checked: true, partialChecked: false }
  }
  return keys
}

/**
 * TreeSelect 勾选键 → 扩展名列表（仅 `ext:` 前缀且 checked 的叶子）。
 */
export function treeKeysToExtList(keys: ExtTreeSelectionKeys | null | undefined): string[] {
  if (!keys) return []
  const out: string[] = []
  for (const k of Object.keys(keys)) {
    if (!k.startsWith('ext:')) continue
    const v = keys[k]
    const checked = typeof v === 'object' && v !== null ? v.checked === true : v === true
    if (checked) out.push(k.slice('ext:'.length))
  }
  return out
}

/**
 * 将配置中的扩展名拆成「预置树可选」与「自定义逗号串」。
 */
export function partitionExtsForTree(
  exts: string[] | null | undefined,
): { presetInTree: string[]; customStr: string } {
  if (!exts?.length) return { presetInTree: [], customStr: '' }
  const inTree: string[] = []
  const custom: string[] = []
  for (const e of exts) {
    const n = normalizeExtToken(e)
    if (!n) continue
    if (presetSet.has(n)) inTree.push(n)
    else custom.push(n)
  }
  return { presetInTree: inTree, customStr: custom.join(', ') }
}

/** 合并树选结果与自定义输入，去重后返回可写入配置的列表或 null */
export function mergeExtLists(
  fromTree: string[],
  customCommaSeparated: string,
): string[] | null {
  const fromCustom = customCommaSeparated
    .split(',')
    .map((x) => normalizeExtToken(x))
    .filter(Boolean)
  const set = new Set<string>([...fromTree, ...fromCustom])
  const arr = Array.from(set).sort()
  return arr.length ? arr : null
}
