<template>
  <div class="file-browser">
    <!-- 顶栏：站点式标题区，与下方工具卡片分层 -->
    <header class="page-header">
      <h1 class="page-title">Sharing</h1>
      <p class="page-subtitle">浏览、搜索与下载共享文件</p>
    </header>

    <!-- 工具条卡片：面包屑单独一行，搜索与操作第二行（窄屏自动折行） -->
    <section class="toolbar-panel surface-card">
      <div class="toolbar-row breadcrumb-row">
        <Breadcrumb :model="breadcrumbItems" class="breadcrumb-root" />
      </div>
      <div v-if="currentRoot" class="toolbar-row controls-row">
        <div class="search-group">
          <!-- PrimeVue 4 推荐 IconField + InputIcon，避免旧版 p-input-icon-left 与主题错位 -->
          <IconField class="search-field">
            <InputIcon>
              <i class="pi pi-search" />
            </InputIcon>
            <InputText
              v-model="searchQuery"
              placeholder="搜索文件名…"
              class="search-input"
              @input="debouncedSearch"
            />
          </IconField>
          <InputText
            v-model="searchExt"
            placeholder="扩展名，如 jpg,png"
            class="ext-input"
            @input="debouncedSearch"
          />
        </div>
        <div class="toolbar-actions">
          <Button
            icon="pi pi-upload"
            text
            size="small"
            title="上传文件"
            :disabled="uploading"
            @click="triggerFileUpload"
          />
          <Button
            icon="pi pi-folder-open"
            text
            size="small"
            title="上传目录（ZIP）"
            :disabled="uploading"
            @click="triggerDirUpload"
          />
          <input
            ref="fileInputRef"
            type="file"
            class="hidden-input"
            multiple
            @change="onFileSelected"
          />
          <input
            ref="dirInputRef"
            type="file"
            class="hidden-input"
            accept=".zip"
            @change="onDirSelected"
          />
          <Button
            v-if="showWantSharing"
            label="我也想要 Sharing"
            icon="pi pi-download"
            text
            size="small"
            @click="downloadSharing"
          />
          <Button
            icon="pi pi-refresh"
            text
            size="small"
            title="刷新"
            :disabled="uploading"
            @click="() => loadList()"
          />
        </div>
      </div>
    </section>

    <!-- 多目录选择：卡片式布局，带文件夹图标 -->
    <div
      v-if="roots.length > 1 && !currentRoot"
      class="root-selector surface-card"
    >
      <h2 class="root-selector-title">选择共享目录</h2>
      <p class="root-selector-desc">请选择一个目录开始浏览</p>
      <div class="root-cards">
        <button
          v-for="r in roots"
          :key="r.id"
          type="button"
          class="root-card"
          @click="selectRoot(r.id)"
        >
          <i class="pi pi-folder root-card-icon" />
          <span class="root-card-name">{{ r.name || '目录 ' + r.id }}</span>
        </button>
      </div>
    </div>

    <div v-else class="content surface-card">
      <div v-if="loading" class="loading">
        <ProgressSpinner />
      </div>
      <div v-else-if="error" class="error" role="alert">
        <i class="pi pi-exclamation-circle error-icon" aria-hidden="true" />
        <p class="error-text">{{ error }}</p>
      </div>
      <div v-else class="file-list">
        <!-- 空目录提示 -->
        <div v-if="entries.length === 0" class="empty-state">
          <i class="pi pi-inbox empty-state-icon" aria-hidden="true" />
          <p class="empty-state-text">此目录为空</p>
        </div>
        <div
          v-for="entry in entries"
          :key="entry.path"
          class="file-item"
          :class="{ 'file-item-dir': entry.is_dir }"
          @click="entry.is_dir ? navigate(entry.path) : null"
        >
          <div class="file-item-main">
            <i :class="entry.is_dir ? 'pi pi-folder' : 'pi pi-file'" />
            <span class="name">{{ entry.name }}</span>
            <span v-if="!entry.is_dir && entry.size" class="meta">{{
              formatSize(entry.size)
            }}</span>
          </div>
          <!-- 固定操作列宽度，避免图标按钮在 flex 下抖动错位 -->
          <div class="file-item-actions">
            <a
              v-if="entry.is_dir"
              :href="itemsContentUrl(currentRoot!, entry.path)"
              :download="entry.name + '.zip'"
              class="btn-download"
              title="打包下载"
              @click.stop
            >
              <i class="pi pi-download" />
            </a>
            <template v-else>
              <a
                :href="itemsPreviewUrl(currentRoot!, entry.path)"
                target="_blank"
                rel="noopener"
                class="btn-download"
                title="预览"
                @click.stop
              >
                <i class="pi pi-eye" />
              </a>
              <a
                :href="itemsContentUrl(currentRoot!, entry.path)"
                :download="entry.name"
                class="btn-download"
                title="下载"
                @click.stop
              >
                <i class="pi pi-download" />
              </a>
            </template>
          </div>
        </div>
      </div>
    </div>

    <Dialog
      v-model:visible="accessCodeVisible"
      class="access-dialog"
      header="访问码"
      modal
      :closable="false"
    >
      <div class="dialog-body">
        <p class="dialog-hint">该目录需要访问码才能访问，请输入：</p>
        <InputText
          v-model="accessCodeInput"
          placeholder="访问码"
          class="access-code-input"
          @keyup.enter="submitAccessCode"
        />
      </div>
      <template #footer>
        <Button label="取消" text @click="accessCodeVisible = false" />
        <Button label="确定" @click="submitAccessCode" />
      </template>
    </Dialog>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import Breadcrumb from 'primevue/breadcrumb'
import Button from 'primevue/button'
import Dialog from 'primevue/dialog'
import IconField from 'primevue/iconfield'
import InputIcon from 'primevue/inputicon'
import InputText from 'primevue/inputtext'
import ProgressSpinner from 'primevue/progressspinner'
import type { RootInfo, DirEntry } from '../api'
import {
  fetchRoots,
  fetchItems,
  itemsToEntries,
  itemsContentUrl,
  itemsPreviewUrl,
  setAccessCodeCookie,
  getAccessCodeFromCookie,
  fetchPlatform,
  postUpload,
  postExtractZip,
  fetchSearch,
} from '../api'

const route = useRoute()
const router = useRouter()

const roots = ref<RootInfo[]>([])
const currentRoot = ref<string | null>(null)
const entries = ref<DirEntry[]>([])
const loading = ref(false)
const error = ref('')
const showWantSharing = ref(false)
const accessCodeVisible = ref(false)
const accessCodeInput = ref('')
/** 403 时保存的 protected_mount_paths，用于重试时避免额外请求 */
let lastProtectedPaths: string[] | null = null
let accessCodeRetry: (() => void) | null = null
const fileInputRef = ref<HTMLInputElement | null>(null)
const dirInputRef = ref<HTMLInputElement | null>(null)
const uploading = ref(false)
const searchQuery = ref('')
const searchExt = ref('')
let searchTimer: ReturnType<typeof setTimeout> | null = null

/** 防抖执行检索：有搜索词时调用 fetchSearch，否则恢复目录列表 */
function debouncedSearch() {
  if (searchTimer) clearTimeout(searchTimer)
  searchTimer = setTimeout(runSearch, 350)
}

async function runSearch() {
  searchTimer = null
  if (!currentRoot.value) return
  const q = searchQuery.value.trim()
  const ext = searchExt.value.trim()
  if (!q && !ext) {
    await loadList()
    return
  }
  loading.value = true
  error.value = ''
  try {
    const data = await fetchSearch(
      currentRoot.value!,
      q || undefined,
      ext || undefined,
      undefined,
      lastProtectedPaths ?? undefined
    )
    entries.value = data.entries
    lastProtectedPaths = null
  } catch (e: unknown) {
    const err = e as Error & { protectedMountPaths?: string[] }
    const msg = err.message
    if (msg === 'ACCESS_CODE_REQUIRED') {
      lastProtectedPaths = err.protectedMountPaths ?? null
      accessCodeVisible.value = true
      accessCodeInput.value = ''
      accessCodeRetry = () => runSearch()
    } else {
      error.value = '检索失败: ' + msg
    }
  } finally {
    loading.value = false
  }
}

const currentPath = computed(() => {
  const p = route.params.pathMatch
  if (typeof p === 'string' && p) return decodeURIComponent(p)
  if (Array.isArray(p) && p.length) return p.map(decodeURIComponent).join('/')
  return ''
})

const breadcrumbItems = computed(() => {
  const path = currentPath.value
  const parts = path ? path.split('/').filter(Boolean) : []
  const items: { label: string; route?: { path: string } }[] = [{ label: '/' }]
  let acc = ''
  for (const p of parts) {
    acc += (acc ? '/' : '') + p
    items.push({
      label: p,
      route: {
        path: '/' + acc.split('/').map(encodeURIComponent).join('/'),
      },
    })
  }
  return items
})

function formatSize(bytes: number): string {
  if (bytes < 1024) return bytes + ' B'
  if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KB'
  return (bytes / (1024 * 1024)).toFixed(1) + ' MB'
}

async function loadRoots() {
  roots.value = await fetchRoots()
  if (roots.value.length === 1 && !currentRoot.value) {
    currentRoot.value = String(roots.value[0].id ?? 'v:0')
  }
}

async function loadList(retryWithCode?: string | null, protectedPaths?: string[] | null) {
  if (!currentRoot.value) return
  loading.value = true
  error.value = ''
  try {
    const data = await fetchItems(
      currentRoot.value,
      currentPath.value,
      retryWithCode ?? undefined,
      protectedPaths ?? lastProtectedPaths ?? undefined
    )
    entries.value = data.type === 'directory' && data.children
      ? itemsToEntries(data.children)
      : []
    lastProtectedPaths = null
  } catch (e: unknown) {
    const err = e as Error & { protectedMountPaths?: string[] }
    const msg = err.message
    if (msg === 'ACCESS_CODE_REQUIRED') {
      lastProtectedPaths = err.protectedMountPaths ?? null
      accessCodeVisible.value = true
      accessCodeInput.value = ''
      accessCodeRetry = () => loadList(accessCodeInput.value, lastProtectedPaths ?? undefined)
    } else {
      error.value = '加载失败: ' + msg
    }
  } finally {
    loading.value = false
  }
}

function submitAccessCode() {
  if (currentRoot.value && accessCodeInput.value.trim()) {
    setAccessCodeCookie(currentRoot.value, accessCodeInput.value.trim())
    accessCodeVisible.value = false
    accessCodeRetry?.()
  }
}

/**
 * 选择共享根目录
 * 1. 更新当前根目录状态
 * 2. 将 root 写入 URL 查询参数，便于刷新后保持选择
 * 3. 显式调用 loadList 确保立即加载目录内容（不依赖 watch 时机）
 */
function selectRoot(id: string) {
  currentRoot.value = id
  router.replace({ path: '/', query: { root: id } })
  loadList()
}

function navigate(path: string) {
  const encoded = path
    .split('/')
    .map(encodeURIComponent)
    .join('/')
  router.replace('/' + encoded)
}

async function initWantSharing() {
  try {
    const [server, client] = await Promise.all([
      fetchPlatform(),
      Promise.resolve(detectClientPlatform())
    ])
    showWantSharing.value =
      server.os === client.os && server.arch === client.arch
  } catch {
    showWantSharing.value = false
  }
}

function detectClientPlatform(): { os: string; arch: string } {
  const ua = navigator.userAgent.toLowerCase()
  let os = 'unknown'
  if (ua.includes('windows') || ua.includes('win32')) os = 'windows'
  else if (ua.includes('macintosh') || ua.includes('mac os')) os = 'macos'
  else if (ua.includes('linux')) os = 'linux'

  let arch = 'unknown'
  if (ua.includes('x64') || ua.includes('x86_64') || ua.includes('win64') || ua.includes('wow64'))
    arch = 'x86_64'
  else if (ua.includes('aarch64') || ua.includes('arm64')) arch = 'aarch64'
  else if (ua.includes('x86') || ua.includes('i686')) arch = 'x86'
  else if (os !== 'unknown') arch = 'x86_64'

  return { os, arch }
}

/** 触发文件选择（单文件/多文件） */
function triggerFileUpload() {
  if (!currentRoot.value) return
  fileInputRef.value?.click()
}

/** 触发目录上传（ZIP） */
function triggerDirUpload() {
  if (!currentRoot.value) return
  dirInputRef.value?.click()
}

/** 文件选择后上传（409 时弹窗确认是否覆盖） */
async function onFileSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const files = input.files
  if (!files?.length || !currentRoot.value) return
  uploading.value = true
  const code = getAccessCodeFromCookie(currentRoot.value)
  try {
    for (let i = 0; i < files.length; i++) {
      try {
        await postUpload(currentRoot.value, currentPath.value, files[i], false, code)
      } catch (upErr) {
        const msg = upErr instanceof Error ? upErr.message : String(upErr)
        if (msg.includes('已存在') || msg.includes('overwrite')) {
          if (confirm(`${files[i].name} 已存在，是否覆盖？`)) {
            await postUpload(currentRoot.value, currentPath.value, files[i], true, code)
          }
        } else {
          throw upErr
        }
      }
    }
    input.value = ''
    await loadList()
  } catch (err) {
    alert(err instanceof Error ? err.message : String(err))
  } finally {
    uploading.value = false
  }
}

/** 目录（ZIP）选择后上传 */
async function onDirSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file || !currentRoot.value) return
  uploading.value = true
  const code = getAccessCodeFromCookie(currentRoot.value)
  try {
    await postExtractZip(currentRoot.value, currentPath.value, file, code)
    input.value = ''
    await loadList()
  } catch (err) {
    alert(err instanceof Error ? err.message : String(err))
  } finally {
    uploading.value = false
  }
}

async function downloadSharing() {
  try {
    const r = await fetch('/api/system/client')
    const blob = await r.blob()
    if (!r.ok) {
      const err = await blob.text()
      const j = JSON.parse(err)
      alert((j as { error?: string }).error || '下载失败')
      return
    }
    const cd = r.headers.get('Content-Disposition')
    const m = cd?.match(/filename="?([^";\n]+)"?/)
    const filename = m ? m[1] : 'Sharing'
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = filename
    a.click()
    URL.revokeObjectURL(a.href)
  } catch (e) {
    alert('下载失败: ' + (e instanceof Error ? e.message : String(e)))
  }
}

// 切换目录或路径时：有搜索词则执行检索，否则加载目录列表
watch(
  [currentRoot, currentPath],
  () => {
    if (!currentRoot.value) return
    if (searchQuery.value.trim() || searchExt.value.trim()) {
      runSearch()
    } else {
      loadList()
    }
  },
  { immediate: false }
)

onMounted(async () => {
  await loadRoots()
  await initWantSharing()
  if (roots.value.length > 1) {
    const hashRoot = route.query.root as string | undefined
    if (hashRoot) {
      currentRoot.value = hashRoot
    }
  } else if (roots.value.length === 1) {
    currentRoot.value = String(roots.value[0].id ?? 'v:0')
  }
  if (currentRoot.value) loadList()
})
</script>

<style scoped>
/* 页面主容器：与 share-base 中 #app > .share-app 的 max-width 对齐 */
.file-browser {
  max-width: 1200px;
  margin: 0 auto;
  padding: 1.25rem 0 2rem;
  box-sizing: border-box;
}

/* ---------- 顶栏标题 ---------- */
.page-header {
  margin-bottom: 1.25rem;
}

.page-title {
  margin: 0;
  font-size: 1.75rem;
  font-weight: 700;
  letter-spacing: -0.02em;
  color: var(--p-text-color);
}

.page-subtitle {
  margin: 0.35rem 0 0;
  font-size: 0.95rem;
  color: var(--p-text-muted-color);
}

/* ---------- 通用表面卡片（工具条 / 目录选择 / 列表） ----------
 * 浅色：用 surface-0 纯白铺在淡渐变页面上，避免 surface-100 与 #eef1f7 渐变「糊成一片」
 * 深色：单独指定 surface-900，避免部分 token 下出现浅灰卡片贴在深渐变上发闷、对比不足
 */
.surface-card {
  background: var(--p-surface-0);
  border: 1px solid var(--p-surface-200);
  border-radius: 12px;
  overflow: hidden;
  box-shadow:
    0 1px 2px rgba(15, 23, 42, 0.05),
    0 6px 24px rgba(15, 23, 42, 0.06);
}

@media (prefers-color-scheme: dark) {
  .surface-card {
    background: var(--p-surface-900);
    border-color: var(--p-surface-700);
    box-shadow:
      0 1px 0 rgba(255, 255, 255, 0.04) inset,
      0 8px 32px rgba(0, 0, 0, 0.5);
  }
}

/* ---------- 工具条面板（与 .surface-card 同用） ---------- */
.toolbar-panel {
  padding: 1rem 1.25rem;
  margin-bottom: 1.25rem;
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.toolbar-row {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-width: 0;
}

.breadcrumb-row {
  align-items: flex-start;
}

.controls-row {
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 1rem;
}

.search-group {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
  flex: 1 1 280px;
  min-width: 0;
}

/* IconField 在 flex 内占满可用宽度，避免搜索框过窄 */
.search-field {
  flex: 1 1 200px;
  min-width: 0;
  max-width: 420px;
}

.search-field .search-input {
  width: 100%;
}

.ext-input {
  flex: 1 1 160px;
  min-width: 140px;
  max-width: 260px;
}

.toolbar-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 0.125rem;
  flex-shrink: 0;
}

/* 面包屑：透明背景、可换行，链接颜色跟随主题 */
:deep(.breadcrumb-root.p-breadcrumb) {
  width: 100%;
  padding: 0;
  border: none;
  background: transparent;
}

:deep(.breadcrumb-root .p-breadcrumb-list) {
  flex-wrap: wrap;
  gap: 0.25rem;
}

:deep(.breadcrumb-root .p-breadcrumb-item-label),
:deep(.breadcrumb-root a.p-breadcrumb-item-label) {
  color: var(--p-text-color);
  font-weight: 500;
}

:deep(.breadcrumb-root .p-breadcrumb-separator),
:deep(.breadcrumb-root .p-breadcrumb-separator-icon) {
  color: var(--p-text-muted-color);
}

/* ---------- 多根目录选择 ---------- */
.root-selector {
  padding: 2.5rem 1.5rem;
  text-align: center;
}

.root-selector-title {
  font-size: 1.5rem;
  font-weight: 600;
  color: var(--p-text-color);
  margin: 0 0 0.5rem;
}

.root-selector-desc {
  color: var(--p-text-muted-color);
  margin: 0 0 2rem;
  font-size: 0.95rem;
}

.root-cards {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 1rem;
}

.root-card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.75rem;
  padding: 1.5rem 2rem;
  min-width: 140px;
  /* 外层已是白/深主卡片：内层用略灰的 surface-50，形成「按钮块」层次 */
  background: var(--p-surface-50);
  border: 1px solid var(--p-surface-200);
  border-radius: 12px;
  cursor: pointer;
  transition:
    background 0.2s ease,
    border-color 0.2s ease,
    box-shadow 0.2s ease,
    transform 0.2s ease;
}

.root-card:hover {
  background: var(--p-surface-100);
  border-color: var(--p-primary-color);
  transform: translateY(-2px);
  box-shadow: 0 6px 20px rgba(15, 23, 42, 0.1);
}

@media (prefers-color-scheme: dark) {
  .root-card {
    background: var(--p-surface-800);
    border-color: var(--p-surface-600);
  }

  .root-card:hover {
    background: var(--p-surface-700);
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.45);
  }
}

.root-card-icon {
  font-size: 2.5rem;
  color: var(--p-primary-color);
}

.root-card-name {
  font-weight: 500;
  color: var(--p-text-color);
}

/* ---------- 文件列表主卡片 ---------- */
.content {
  min-height: 12rem;
}

.loading {
  padding: 2.5rem;
  display: flex;
  justify-content: center;
  align-items: center;
}

/* 错误态：独立提示块，避免整段 JSON/长文案贴在白底上难以辨认 */
.error {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  margin: 1rem 1.25rem 1.25rem;
  padding: 1rem 1.1rem;
  border-radius: 10px;
  border: 1px solid color-mix(in srgb, var(--p-red-500) 32%, transparent);
  background: color-mix(in srgb, var(--p-red-500) 10%, var(--p-surface-0));
  color: var(--p-red-600);
}

.error-icon {
  flex-shrink: 0;
  margin-top: 0.15rem;
  font-size: 1.25rem;
  color: var(--p-red-500);
}

.error-text {
  margin: 0;
  line-height: 1.5;
  font-size: 0.95rem;
}

@media (prefers-color-scheme: dark) {
  .error {
    background: color-mix(in srgb, var(--p-red-500) 14%, var(--p-surface-900));
    color: var(--p-red-300);
    border-color: color-mix(in srgb, var(--p-red-400) 35%, transparent);
  }

  .error-icon {
    color: var(--p-red-400);
  }
}

.file-list {
  padding: 0;
}

/* 空目录：居中、弱化色、保证与卡片背景对比可读 */
.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 3rem 1.5rem;
  gap: 0.75rem;
  text-align: center;
}

.empty-state-icon {
  font-size: 2.75rem;
  color: var(--p-text-muted-color);
  opacity: 0.9;
}

.empty-state-text {
  margin: 0;
  font-size: 1rem;
  color: var(--p-text-muted-color);
}

.file-item {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-height: 3rem;
  padding: 0.625rem 1rem;
  border-bottom: 1px solid var(--p-surface-border);
  cursor: pointer;
  color: var(--p-text-color);
}

.file-item:last-child {
  border-bottom: none;
}

.file-item:hover {
  background: var(--p-surface-hover);
}

.file-item-main {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-width: 0;
}

.file-item-main > i {
  flex-shrink: 0;
  color: var(--p-text-muted-color);
}

.file-item-main .name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.file-item-main .meta {
  flex-shrink: 0;
  color: var(--p-text-muted-color);
  font-size: 0.85rem;
}

/* 操作列：固定宽度，图标垂直水平对齐 */
.file-item-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 0.125rem;
  width: 5.5rem;
  flex-shrink: 0;
}

.file-item-dir .file-item-actions {
  width: 2.75rem;
}

.btn-download {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 2.25rem;
  height: 2.25rem;
  padding: 0;
  color: var(--p-primary-color);
  text-decoration: none;
  border-radius: 8px;
}

.btn-download:hover {
  background: var(--p-primary-color);
  color: var(--p-primary-contrast-color);
}

/* ---------- 访问码对话框 ---------- */
.dialog-body {
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.dialog-hint {
  margin: 0;
  color: var(--p-text-color);
}

.access-code-input {
  width: 100%;
  box-sizing: border-box;
}

:deep(.access-dialog .p-dialog-footer) {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}

.hidden-input {
  position: absolute;
  width: 0;
  height: 0;
  opacity: 0;
  pointer-events: none;
}

@media (max-width: 640px) {
  .page-title {
    font-size: 1.5rem;
  }

  .toolbar-panel {
    padding: 0.875rem 1rem;
  }

  .search-field {
    max-width: none;
    flex-basis: 100%;
  }

  .ext-input {
    max-width: none;
    flex-basis: 100%;
  }

  .toolbar-actions {
    width: 100%;
    justify-content: flex-start;
  }
}
</style>
