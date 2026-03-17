<template>
  <div class="file-browser">
    <div class="toolbar">
      <Breadcrumb :model="breadcrumbItems" />
      <div v-if="currentRoot" class="search-bar">
        <span class="p-input-icon-left">
          <i class="pi pi-search" />
          <InputText
            v-model="searchQuery"
            placeholder="搜索文件名…"
            class="search-input"
            @input="debouncedSearch"
          />
        </span>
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

    <div v-if="roots.length > 1 && !currentRoot" class="root-selector">
      <p>选择共享目录：</p>
      <ul>
        <li v-for="r in roots" :key="r.id">
          <a href="#" @click.prevent="selectRoot(r.id)">{{
            r.alias || '目录 ' + r.id
          }}</a>
        </li>
      </ul>
    </div>

    <div v-else class="content">
      <div v-if="loading" class="loading">
        <ProgressSpinner />
      </div>
      <div v-else-if="error" class="error">
        {{ error }}
      </div>
      <div v-else class="file-list">
        <div
          v-for="entry in entries"
          :key="entry.path"
          class="file-item"
          @click="entry.is_dir ? navigate(entry.path) : null"
        >
          <div class="file-item-main">
            <i :class="entry.is_dir ? 'pi pi-folder' : 'pi pi-file'" />
            <span class="name">{{ entry.name }}</span>
            <span v-if="!entry.is_dir && entry.size" class="meta">{{
              formatSize(entry.size)
            }}</span>
          </div>
          <a
            v-if="entry.is_dir"
            :href="zipUrl(currentRoot!, entry.path)"
            :download="entry.name + '.zip'"
            class="btn-download"
            title="打包下载"
            @click.stop
          >
            <i class="pi pi-download" />
          </a>
          <template v-else>
            <a
              :href="previewUrl(currentRoot!, entry.path)"
              target="_blank"
              rel="noopener"
              class="btn-download"
              title="预览"
              @click.stop
            >
              <i class="pi pi-eye" />
            </a>
            <a
              :href="fileUrl(currentRoot!, entry.path)"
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

    <Dialog
      v-model:visible="accessCodeVisible"
      header="访问码"
      modal
      :closable="false"
    >
      <p>该目录需要访问码才能访问，请输入：</p>
      <InputText
        v-model="accessCodeInput"
        placeholder="访问码"
        class="w-full"
        @keyup.enter="submitAccessCode"
      />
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
import InputText from 'primevue/inputtext'
import ProgressSpinner from 'primevue/progressspinner'
import type { RootInfo, DirEntry } from '../api'
import {
  fetchRoots,
  fetchList,
  fetchSearch,
  fileUrl,
  zipUrl,
  previewUrl,
  setAccessCodeCookie,
  fetchPlatform,
  uploadFile,
  uploadDir as apiUploadDir,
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
    const data = await fetchSearch(currentRoot.value, q || undefined, ext || undefined)
    entries.value = data.entries
  } catch (e: unknown) {
    const msg = e instanceof Error ? e.message : String(e)
    if (msg === 'ACCESS_CODE_REQUIRED') {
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
    currentRoot.value = String(roots.value[0].id ?? roots.value[0].index ?? '0')
  }
}

async function loadList(retryWithCode?: string | null) {
  if (!currentRoot.value) return
  loading.value = true
  error.value = ''
  try {
    const data = await fetchList(
      currentRoot.value,
      currentPath.value,
      retryWithCode ?? undefined
    )
    entries.value = data.entries
  } catch (e: unknown) {
    const msg = e instanceof Error ? e.message : String(e)
    if (msg === 'ACCESS_CODE_REQUIRED') {
      accessCodeVisible.value = true
      accessCodeInput.value = ''
      accessCodeRetry = () => loadList(accessCodeInput.value)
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

function selectRoot(id: string) {
  currentRoot.value = id
  router.replace('/')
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

/** 文件选择后上传 */
async function onFileSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const files = input.files
  if (!files?.length || !currentRoot.value) return
  uploading.value = true
  try {
    for (let i = 0; i < files.length; i++) {
      await uploadFile(currentRoot.value, currentPath.value, files[i])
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
  try {
    await apiUploadDir(currentRoot.value, currentPath.value, file)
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
    const r = await fetch('/api/download-sharing')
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
    currentRoot.value = String(roots.value[0].id ?? roots.value[0].index ?? '0')
  }
  if (currentRoot.value) loadList()
})
</script>

<style scoped>
.file-browser {
  max-width: 900px;
  margin: 0 auto;
  padding: 1.5rem 2rem;
}

.toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 1rem;
  flex-wrap: wrap;
  gap: 0.5rem;
}

.search-bar {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.search-bar .search-input {
  width: 180px;
  padding: 0.35rem 0.5rem 0.35rem 2rem;
}

.search-bar .ext-input {
  width: 120px;
  padding: 0.35rem 0.5rem;
}

.toolbar-actions {
  display: flex;
  gap: 0.25rem;
}

.root-selector ul {
  list-style: none;
  padding: 0;
  margin: 0;
}
.root-selector li {
  padding: 0.5rem 0;
}
.root-selector a {
  color: var(--p-primary-color);
  text-decoration: none;
}
.root-selector a:hover {
  text-decoration: underline;
}

.content {
  background: var(--p-surface-100);
  border-radius: 8px;
  border: 1px solid var(--p-surface-border);
  overflow: hidden;
}

.loading {
  padding: 2rem;
  display: flex;
  justify-content: center;
  align-items: center;
}

.error {
  padding: 2rem;
  color: var(--p-red-500);
}

.file-list {
  padding: 0;
}

.file-item {
  display: flex;
  align-items: center;
  padding: 0.75rem 1rem;
  border-bottom: 1px solid var(--p-surface-border);
  cursor: pointer;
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
}

.file-item-main .name {
  flex: 1;
}

.file-item-main .meta {
  color: var(--p-text-muted-color);
  font-size: 0.85rem;
}

.btn-download {
  padding: 0.25rem 0.5rem;
  color: var(--p-primary-color);
  text-decoration: none;
  border-radius: 4px;
}

.btn-download:hover {
  background: var(--p-primary-color);
  color: white;
}

.w-full {
  width: 100%;
}

.hidden-input {
  position: absolute;
  width: 0;
  height: 0;
  opacity: 0;
  pointer-events: none;
}
</style>
