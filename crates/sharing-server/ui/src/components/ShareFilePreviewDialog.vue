<template>
  <Dialog
    v-model:visible="visibleProxy"
    modal
    block-scroll
    :closable="false"
    class="share-file-preview-dialog"
    :style="dialogStyle"
    :pt="dialogPt"
    @hide="onDialogHide"
  >
    <!-- 自定义标题栏：图标 + 文件名 + 关闭（避免与默认粗关闭条重复时由 closable=false 控制） -->
    <template #header>
      <div class="share-file-preview-dialog__header">
        <i :class="headerIconClass" class="share-file-preview-dialog__icon" aria-hidden="true" />
        <span class="share-file-preview-dialog__title" :title="fileName">{{ fileName }}</span>
        <Button
          type="button"
          icon="pi pi-times"
          text
          rounded
          class="share-file-preview-dialog__close"
          aria-label="关闭预览"
          @click="close"
        />
      </div>
    </template>

    <div class="share-file-preview-dialog__body">
      <!-- 加载中 -->
      <div v-if="loading" class="share-file-preview-dialog__center">
        <ProgressSpinner style="width: 3rem; height: 3rem" />
        <span class="share-file-preview-dialog__hint">正在加载预览…</span>
      </div>
      <!-- 错误 -->
      <Message v-else-if="errorText" severity="error" :closable="false" class="share-file-preview-dialog__msg">
        {{ errorText }}
      </Message>
      <!-- 文本过长提示 -->
      <Message
        v-else-if="truncatedNotice"
        severity="warn"
        :closable="false"
        class="share-file-preview-dialog__msg"
      >
        {{ truncatedNotice }}
      </Message>

      <template v-else>
        <!-- 图像：Blob URL -->
        <div v-if="kind === 'image'" class="share-file-preview-dialog__scroll">
          <img
            class="share-file-preview-dialog__img"
            :src="objectUrl ?? ''"
            :alt="fileName"
          />
        </div>
        <!-- 视频 -->
        <div v-else-if="kind === 'video'" class="share-file-preview-dialog__media-wrap">
          <video class="share-file-preview-dialog__video" :src="objectUrl ?? ''" controls playsinline />
        </div>
        <!-- 音频 -->
        <div v-else-if="kind === 'audio'" class="share-file-preview-dialog__media-wrap share-file-preview-dialog__media-wrap--audio">
          <audio class="share-file-preview-dialog__audio" :src="objectUrl ?? ''" controls />
        </div>
        <!-- PDF：vue-pdf-embed + pdf.js worker -->
        <div v-else-if="kind === 'pdf'" class="share-file-preview-dialog__pdf-wrap">
          <VuePdfEmbed v-if="pdfSource" :source="pdfSource" class="share-file-preview-dialog__pdf" />
        </div>
        <!-- Markdown：markdown-it + DOMPurify -->
        <div
          v-else-if="kind === 'markdown'"
          class="share-file-preview-dialog__scroll share-file-preview-dialog__md"
          v-html="safeMarkdownHtml"
        />
        <!-- 代码 / 纯文本：highlight.js -->
        <pre
          v-else
          class="share-file-preview-dialog__scroll share-file-preview-dialog__pre"
        ><code class="hljs" v-html="highlightedHtml" /></pre>
      </template>
    </div>
  </Dialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import Button from 'primevue/button'
import Dialog from 'primevue/dialog'
import Message from 'primevue/message'
import ProgressSpinner from 'primevue/progressspinner'
import MarkdownIt from 'markdown-it'
import DOMPurify from 'dompurify'
import hljs from 'highlight.js'
import VuePdfEmbed from 'vue-pdf-embed'
import * as pdfjsLib from 'pdfjs-dist'
// Vite 将 worker 打包为独立 URL，供 pdf.js 使用
import pdfWorkerSrc from 'pdfjs-dist/build/pdf.worker.min.mjs?url'
import { fetchItemsPreview } from '../api'
import { shareFileExtensionLower } from '../sharePreviewFormats'

// pdf.js 全局 worker（模块加载时执行一次即可）
pdfjsLib.GlobalWorkerOptions.workerSrc = pdfWorkerSrc

import 'highlight.js/styles/github-dark.css'
import 'vue-pdf-embed/dist/styles/annotationLayer.css'
import 'vue-pdf-embed/dist/styles/textLayer.css'

/** 预览分类：决定使用何种前端控件 */
type PreviewKind = 'image' | 'video' | 'audio' | 'pdf' | 'markdown' | 'code' | 'none'

const props = defineProps<{
  /** 是否显示弹窗 */
  visible: boolean
  /** API root 段，如 v%3A0 */
  root: string
  /** 虚拟路径，如 /a/b.png */
  itemPath: string
  /** 展示用文件名 */
  fileName: string
}>()

const emit = defineEmits<{
  'update:visible': [boolean]
  /** 需要访问码时交给父级打开访问码弹窗并设置 accessCodeRetry */
  'access-code-required': [paths: string[] | undefined]
}>()

/** 单文件文本预览最大字符数，避免超大文件卡死主线程 */
const MAX_TEXT_CHARS = 1_500_000

/** 扩展名 → highlight.js 语言别名（无映射时用 plaintext 或自动检测） */
const EXT_TO_HLJS_LANG: Record<string, string> = {
  js: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  ts: 'typescript',
  tsx: 'typescript',
  jsx: 'javascript',
  vue: 'xml',
  json: 'json',
  xml: 'xml',
  html: 'xml',
  htm: 'xml',
  css: 'css',
  md: 'markdown',
  markdown: 'markdown',
  yaml: 'yaml',
  yml: 'yaml',
  sh: 'bash',
  bat: 'dos',
  ps1: 'powershell',
  py: 'python',
  rs: 'rust',
  go: 'go',
  toml: 'ini',
  ini: 'ini',
  log: 'plaintext',
  csv: 'plaintext',
}

/** 按扩展名推断为「代码/文本」预览（与 sharePreviewFormats 白名单中文本类一致） */
const TEXT_LIKE_EXT = new Set([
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
])

const visibleProxy = computed({
  get: () => props.visible,
  set: (v: boolean) => emit('update:visible', v),
})

/** 弹窗占视口约 80%，窄边框由 pt + 下方样式控制 */
const dialogStyle = {
  width: '80vw',
  height: '80vh',
  maxWidth: '96vw',
  maxHeight: '96vh',
}

const dialogPt = {
  root: { class: 'share-file-preview-dialog-root' },
  /** 内容区占满除 header 外高度 */
  content: { class: 'share-file-preview-dialog-content' },
}

const loading = ref(false)
const errorText = ref('')
const truncatedNotice = ref('')
const kind = ref<PreviewKind>('none')
const objectUrl = ref<string | null>(null)
const pdfSource = ref<string | undefined>(undefined)
const safeMarkdownHtml = ref('')
const highlightedHtml = ref('')
/** 记录本组件创建的 Blob URL，关闭时 revoke */
const blobUrlsToRevoke = ref<string[]>([])

/** Markdown 渲染器（关闭 raw HTML，由 DOMPurify 二次净化） */
const mdRenderer = new MarkdownIt({
  html: false,
  linkify: true,
  typographer: true,
  highlight: (str, lang) => {
    if (lang && hljs.getLanguage(lang)) {
      return hljs.highlight(str, { language: lang }).value
    }
    return hljs.highlightAuto(str).value
  },
})

function close() {
  emit('update:visible', false)
}

function onDialogHide() {
  cleanupBlobUrls()
  resetState()
}

function cleanupBlobUrls() {
  for (const u of blobUrlsToRevoke.value) {
    try {
      URL.revokeObjectURL(u)
    } catch {
      /* ignore */
    }
  }
  blobUrlsToRevoke.value = []
  objectUrl.value = null
  pdfSource.value = undefined
}

function resetState() {
  loading.value = false
  errorText.value = ''
  truncatedNotice.value = ''
  kind.value = 'none'
  safeMarkdownHtml.value = ''
  highlightedHtml.value = ''
}

/**
 * 根据文件名与 Content-Type 决定预览分支。
 * 优先扩展名（服务端可能返回 application/octet-stream）。
 */
function classifyPreview(fileName: string, contentType: string): PreviewKind {
  const ext = shareFileExtensionLower(fileName)
  const ct = (contentType || '').toLowerCase()
  if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'bmp', 'ico'].includes(ext)) return 'image'
  if (['mp4', 'webm'].includes(ext)) return 'video'
  /* .ogg 容器可能为音频或视频，依据服务端 Content-Type 判定 */
  if (ext === 'ogg') {
    if (ct.startsWith('video/')) return 'video'
    return 'audio'
  }
  if (['mp3', 'wav'].includes(ext)) return 'audio'
  if (ext === 'pdf' || ct === 'application/pdf') return 'pdf'
  if (ext === 'md' || ext === 'markdown') return 'markdown'
  if (ct.startsWith('image/')) return 'image'
  if (ct.startsWith('video/')) return 'video'
  if (ct.startsWith('audio/')) return 'audio'
  if (ct.startsWith('text/') || TEXT_LIKE_EXT.has(ext)) return 'code'
  return 'code'
}

/** 标题栏左侧图标（PrimeIcons） */
const headerIconClass = computed(() => {
  const k = kind.value
  if (k === 'image') return 'pi pi-image'
  if (k === 'video') return 'pi pi-video'
  if (k === 'audio') return 'pi pi-volume-up'
  if (k === 'pdf') return 'pi pi-file-pdf'
  if (k === 'markdown') return 'pi pi-file-edit'
  if (k === 'code') return 'pi pi-code'
  return 'pi pi-file'
})

async function runFetch() {
  cleanupBlobUrls()
  resetState()
  loading.value = true
  errorText.value = ''
  truncatedNotice.value = ''

  try {
    const { blob, contentType } = await fetchItemsPreview(props.root, props.itemPath)
    const k = classifyPreview(props.fileName, contentType)
    kind.value = k

    if (k === 'image' || k === 'video' || k === 'audio') {
      const url = URL.createObjectURL(blob)
      blobUrlsToRevoke.value.push(url)
      objectUrl.value = url
      loading.value = false
      return
    }

    if (k === 'pdf') {
      const url = URL.createObjectURL(blob)
      blobUrlsToRevoke.value.push(url)
      pdfSource.value = url
      loading.value = false
      return
    }

    const text = await blob.text()
    if (text.length > MAX_TEXT_CHARS) {
      truncatedNotice.value = `文件过大，已跳过预览（超过 ${MAX_TEXT_CHARS.toLocaleString()} 字符）。请下载后查看。`
      loading.value = false
      return
    }

    if (k === 'markdown') {
      const raw = mdRenderer.render(text)
      safeMarkdownHtml.value = DOMPurify.sanitize(raw)
      loading.value = false
      return
    }

    const ext = shareFileExtensionLower(props.fileName)
    const lang = EXT_TO_HLJS_LANG[ext] ?? (hljs.getLanguage(ext) ? ext : '')
    let highlighted: string
    if (lang && hljs.getLanguage(lang)) {
      highlighted = hljs.highlight(text, { language: lang }).value
    } else {
      highlighted = hljs.highlightAuto(text).value
    }
    highlightedHtml.value = highlighted
    loading.value = false
  } catch (e: unknown) {
    loading.value = false
    const err = e as Error & { protectedMountPaths?: string[] }
    if (err.message === 'ACCESS_CODE_REQUIRED') {
      emit('access-code-required', err.protectedMountPaths)
      errorText.value = '需要访问码，请在弹窗中填写后重试。'
      return
    }
    errorText.value = err.message || '预览加载失败'
  }
}

watch(
  () => [props.visible, props.root, props.itemPath, props.fileName] as const,
  ([vis]) => {
    if (vis) void runFetch()
    else {
      cleanupBlobUrls()
      resetState()
    }
  }
)

/** 父级在提交访问码后调用，重新拉取预览 */
function reload() {
  if (props.visible) void runFetch()
}

defineExpose({ reload })
</script>

<style scoped>
.share-file-preview-dialog__header {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  width: 100%;
  min-width: 0;
}

.share-file-preview-dialog__icon {
  font-size: 1.25rem;
  color: var(--p-primary-color);
  flex-shrink: 0;
}

.share-file-preview-dialog__title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
}

.share-file-preview-dialog__close {
  flex-shrink: 0;
  margin-left: auto;
}

.share-file-preview-dialog__body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  position: relative;
  overflow: hidden;
}

.share-file-preview-dialog__center {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1rem;
  flex: 1;
  min-height: 12rem;
}

.share-file-preview-dialog__hint {
  color: var(--p-text-muted-color);
  font-size: 0.9rem;
}

.share-file-preview-dialog__msg {
  margin: 0;
}

.share-file-preview-dialog__scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.share-file-preview-dialog__img {
  display: block;
  max-width: 100%;
  height: auto;
  margin: 0 auto;
}

.share-file-preview-dialog__media-wrap {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0.5rem;
}

.share-file-preview-dialog__media-wrap--audio {
  align-items: flex-start;
}

.share-file-preview-dialog__video {
  max-width: 100%;
  max-height: 100%;
  background: #000;
}

.share-file-preview-dialog__audio {
  width: 100%;
  max-width: 32rem;
}

.share-file-preview-dialog__pdf-wrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.share-file-preview-dialog__pdf {
  display: block;
  margin: 0 auto;
}

.share-file-preview-dialog__md :deep(h1),
.share-file-preview-dialog__md :deep(h2),
.share-file-preview-dialog__md :deep(h3) {
  margin-top: 1rem;
  margin-bottom: 0.5rem;
}

.share-file-preview-dialog__md :deep(p) {
  margin: 0.5rem 0;
  line-height: 1.55;
}

.share-file-preview-dialog__md :deep(pre) {
  overflow: auto;
  padding: 0.75rem;
  border-radius: var(--p-border-radius);
  background: var(--p-surface-100);
}

.share-file-preview-dialog__md :deep(code) {
  font-family: var(--p-font-family-mono, ui-monospace, monospace);
}

.share-file-preview-dialog__pre {
  margin: 0;
  padding: 0.75rem;
  font-size: 0.875rem;
  line-height: 1.45;
  background: var(--p-surface-950, #1e1e1e);
  color: var(--p-surface-0, #f5f5f5);
  border-radius: var(--p-border-radius);
}
</style>

<style>
/* 弹窗根：窄边框 + 内部纵向 flex，保证 body 可滚动 */
.share-file-preview-dialog-root.p-dialog {
  border: 1px solid var(--p-content-border-color);
  box-shadow: var(--p-overlay-shadow);
}

.share-file-preview-dialog-root .p-dialog-header {
  padding: 0.65rem 0.85rem;
  border-bottom: 1px solid var(--p-content-border-color);
}

.share-file-preview-dialog-content.p-dialog-content {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 0.75rem;
  overflow: hidden;
}
</style>
