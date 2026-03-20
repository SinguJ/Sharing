/**
 * Sharing 共享页：明暗主题与 documentElement 上的 `.share-dark` 同步
 *
 * - PrimeVue 在 main.ts 中配置 `darkModeSelector: '.share-dark'`，依赖此类名切换语义 token。
 * - 首次无本地偏好时跟随 `prefers-color-scheme`；用户点击顶栏切换后写入 localStorage 固定偏好。
 */
const STORAGE_KEY = 'sharing-ui-theme'

/** 是否为深色：以 html 根节点是否带 `.share-dark` 为准（与 PrimeVue 一致） */
export function isShareDarkMode(): boolean {
  return document.documentElement.classList.contains('share-dark')
}

/**
 * 应用初始主题：有存储则用存储，否则按系统配色方案决定是否加 `.share-dark`
 * 需在 Vue 挂载前调用，避免首屏闪动错误主题
 */
export function initShareAppearance(): void {
  const root = document.documentElement
  const stored = localStorage.getItem(STORAGE_KEY)
  if (stored === 'light') {
    root.classList.remove('share-dark')
    return
  }
  if (stored === 'dark') {
    root.classList.add('share-dark')
    return
  }
  // 无本地记录：跟随系统
  const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches
  root.classList.toggle('share-dark', prefersDark)
}

/**
 * 在明暗之间切换，并持久化用户选择（之后不再自动跟随系统，除非用户清除存储）
 */
export function toggleShareDarkMode(): void {
  const root = document.documentElement
  const nextDark = !root.classList.contains('share-dark')
  root.classList.toggle('share-dark', nextDark)
  localStorage.setItem(STORAGE_KEY, nextDark ? 'dark' : 'light')
}
