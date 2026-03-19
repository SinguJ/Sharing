<template>
  <div class="file-browser">
    <!-- 顶栏：参考 PrimeVue Menubar — 左（图标/程序名/文件系统菜单）、中（当前根）、右（搜索/主题/下载） -->
    <div class="top-menubar-shell surface-card">
      <Menubar :model="[]" class="share-top-menubar">
        <template #start>
          <div class="top-menubar-start">
            <!-- 应用图标：主色描边 + 浅色填充，与 Aura token 一致 -->
            <svg
              class="app-logo-svg"
              width="32"
              height="32"
              viewBox="0 0 24 24"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
              aria-hidden="true"
            >
              <path
                d="M4 12c0-4 3-7 7-7h2c4 0 7 3 7 7s-3 7-7 7h-2c-4 0-7-3-7-7z"
                stroke="var(--p-primary-color)"
                stroke-width="1.75"
                stroke-linejoin="round"
                fill="color-mix(in srgb, var(--p-primary-color) 18%, transparent)"
              />
              <path
                d="M9 12h6M12 9v6"
                stroke="var(--p-text-color)"
                stroke-width="1.75"
                stroke-linecap="round"
              />
            </svg>
            <span class="app-brand-name">Sharing</span>
            <Button
              type="button"
              label="文件系统"
              icon="pi pi-server"
              text
              class="fs-menu-trigger"
              :disabled="roots.length === 0"
              @click="onFsMenuButtonClick"
            />
            <!-- 弹出层：列出全部根目录，当前项通过 styleClass 高亮 -->
            <Menu ref="fsMenuRef" :model="fsMenuItems" popup />
          </div>
        </template>
        <template #end>
          <div class="top-menubar-end">
            <IconField class="nav-search-field">
              <InputIcon>
                <i class="pi pi-search" />
              </InputIcon>
              <InputText
                v-model="searchQuery"
                placeholder="搜索文件名…"
                class="nav-search-input"
                @input="debouncedSearch"
              />
            </IconField>
            <Button
              type="button"
              :icon="isDarkUi ? 'pi pi-sun' : 'pi pi-moon'"
              text
              rounded
              class="nav-icon-btn"
              :title="isDarkUi ? '切换为浅色' : '切换为深色'"
              @click="onToggleTheme"
            />
            <Button
              type="button"
              icon="pi pi-download"
              text
              rounded
              class="nav-icon-btn"
              title="下载 Sharing 客户端"
              :disabled="!showWantSharing"
              @click="downloadSharing"
            />
          </div>
        </template>
      </Menubar>
      <!-- 绝对居中展示当前文件系统名称，窄屏隐藏以免与两侧挤压 -->
      <div class="top-menubar-center" aria-live="polite">
        {{ currentRootDisplayName }}
      </div>
    </div>

    <!-- 多目录选择：卡片式布局，带文件夹图标 -->
    <div
      v-if="showRootSelector"
      class="root-selector surface-card"
    >
      <h2 class="root-selector-title">选择共享目录</h2>
      <p class="root-selector-desc">请选择一个目录开始浏览</p>
      <div class="root-cards">
        <!-- 每项：Card 提供层次与圆角，Button 提供焦点环与键盘操作 -->
        <Card
          v-for="r in roots"
          :key="String(r.id ?? 'v:0')"
          class="root-option-card"
          :pt="{
            root: { class: 'root-option-card-root' },
            body: { class: 'root-option-card-body' },
          }"
        >
          <template #content>
            <Button
              type="button"
              class="root-card-action"
              outlined
              severity="secondary"
              @click="selectRoot(String(r.id ?? 'v:0'))"
            >
              <i class="pi pi-folder root-card-icon" aria-hidden="true" />
              <span class="root-card-name">{{ r.name || '目录 ' + r.id }}</span>
            </Button>
          </template>
        </Card>
      </div>
    </div>

    <!--
      仅在地址栏已包含 root 段（如 /share/v%3A0/...）时展示浏览器；
      /share 枢纽：多根→上一块卡片；单根→下方短暂加载直至 replace 到 /share/{root}
    -->
    <div v-else-if="effectiveRoot" class="content surface-card browse-main-panel">
      <div class="browse-panel-toolbar">
        <div class="toolbar-row breadcrumb-row">
          <Breadcrumb
            :home="breadcrumbHome"
            :model="breadcrumbItems"
            class="breadcrumb-root"
          >
            <!--
              自定义项：省略号为纯文本；
              其余项须同时支持「仅图标」（Home）与「文字段」，否则 Home 会因无 label 而空白。
            -->
            <template #item="{ item, label, props }">
              <span
                v-if="isBreadcrumbEllipsisItem(item)"
                class="share-breadcrumb-ellipsis"
                v-bind="props.label"
                aria-hidden="true"
                title="中间路径已省略，请通过首页或逐层「..」返回"
              >{{ label }}</span>
              <a v-else v-bind="props.action">
                <span v-if="item.icon" v-bind="props.icon" />
                <span v-if="label != null && String(label).length > 0" v-bind="props.label">{{ label }}</span>
              </a>
            </template>
          </Breadcrumb>
        </div>
        <div class="toolbar-row controls-row">
          <div class="search-group">
            <InputText
              v-model="searchExt"
              placeholder="扩展名，如 jpg,png"
              class="ext-input ext-input--wide"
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
              icon="pi pi-refresh"
              text
              size="small"
              title="刷新"
              :disabled="uploading"
              @click="() => loadList()"
            />
          </div>
        </div>
      </div>

      <div class="browse-panel-table">
        <div v-if="loading" class="loading">
          <ProgressSpinner />
        </div>
        <!-- 错误态：PrimeVue Message 统一 severity 样式与无障碍语义 -->
        <div v-else-if="error" class="share-state-padding" role="alert">
          <Message severity="error" :closable="false" class="share-inline-message">
            {{ error }}
          </Message>
        </div>
        <!-- 文件列表：DataTable 提供行结构、空状态插槽与后续扩展（排序等） -->
        <DataTable
          v-else
          v-model:selection="selectedRows"
          :value="displayEntries"
          data-key="path"
          row-hover
          :row-class="fileRowClass"
          class="share-file-table"
          @row-dblclick="onFileRowDblClick"
        >
        <!-- 多选：仅通过复选列切换选中，避免与后续双击打开目录/预览冲突 -->
        <Column
          selection-mode="multiple"
          :exportable="false"
          header-style="width: 3rem; box-sizing: border-box"
        />
        <template #empty>
          <div class="share-empty-wrap share-empty-in-table">
            <Message severity="secondary" :closable="false" class="share-empty-message">
              此目录为空
            </Message>
          </div>
        </template>
        <Column field="name" header="名称">
          <template #body="{ data }">
            <div class="file-cell-main">
              <!-- 受保护目录：未存访问码为锁 + 淡黄底；已存为开锁图标，行样式与普通目录一致 -->
              <i :class="dirEntryIconClass(data)" aria-hidden="true" />
              <span class="name">{{ data.name }}</span>
            </div>
          </template>
        </Column>
        <Column header="大小" class="share-col-size">
          <template #body="{ data }">
            <span v-if="!data.is_dir && data.size" class="meta">{{
              formatSize(data.size)
            }}</span>
          </template>
        </Column>
        <Column
          class="share-col-actions"
          header=""
          :header-style="{ width: '5.75rem', boxSizing: 'border-box' }"
        >
          <template #body="{ data }">
            <div class="file-item-actions" @click.stop>
              <!-- 使用 Button as="a"：与全局 Button 样式一致，并保留 download / target 等原生链接语义 -->
              <!-- 目录 ZIP：服务端可能长时间打包，用 fetch+Blob 并显示 loading，避免「假死」无反馈 -->
              <Button
                v-if="data.is_dir && !isParentEntry(data)"
                variant="text"
                rounded
                icon="pi pi-download"
                :loading="zipBusyPath === data.path"
                title="打包下载"
                aria-label="打包下载"
                @click="downloadDirectoryZip(data)"
              />
              <template v-else-if="!isParentEntry(data)">
                <Button
                  as="a"
                  variant="text"
                  rounded
                  icon="pi pi-download"
                  :href="itemsContentUrl(effectiveRoot!, data.path)"
                  :download="data.name"
                  title="下载"
                  aria-label="下载"
                />
              </template>
            </div>
          </template>
        </Column>
        </DataTable>
      </div>
    </div>

    <!-- 枢纽页：根列表尚未写入 URL（典型为单根即将 replace） -->
    <div v-else class="share-hub-loading surface-card">
      <ProgressSpinner />
      <p class="share-hub-loading-text">{{ hubLoadingHint }}</p>
    </div>

    <!-- 双击可预览文件：弹窗内分类渲染（图像/音视频/PDF/Markdown/代码高亮） -->
    <ShareFilePreviewDialog
      ref="previewDialogRef"
      v-model:visible="previewOpen"
      :root="previewRoot"
      :item-path="previewItemPath"
      :file-name="previewFileName"
      @access-code-required="onPreviewAccessCodeRequired"
    />

    <Dialog
      v-model:visible="accessCodeVisible"
      class="access-dialog"
      header="访问码"
      modal
      :closable="false"
    >
      <div class="dialog-body">
        <p class="dialog-hint">
          多级访问码按<strong>从外到内</strong>依次校验（先通过外层门，再开内层门）。每次只需填写<strong>当前提示</strong>的一道门；若从深层路径进入且多门未开，确认后会继续弹出下一道，直至全部通过。路径与 Sharing 管理端挂载配置一致。
        </p>
        <div
          v-for="mp in accessDialogPaths"
          :key="mp"
          class="access-code-field"
        >
          <label class="access-code-label">{{ formatAccessGateLabel(mp) }}</label>
          <InputText
            v-model="accessCodesByMount[mp]"
            type="password"
            placeholder="访问码"
            class="access-code-input"
            autocomplete="off"
            @keyup.enter="submitAccessCode"
          />
        </div>
      </div>
      <template #footer>
        <Button label="取消" text @click="cancelAccessCodeDialog" />
        <Button label="确定" @click="submitAccessCode" />
      </template>
    </Dialog>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, reactive, watch, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import Breadcrumb from 'primevue/breadcrumb'
import Button from 'primevue/button'
import Card from 'primevue/card'
import Column from 'primevue/column'
import DataTable from 'primevue/datatable'
import Dialog from 'primevue/dialog'
import IconField from 'primevue/iconfield'
import InputIcon from 'primevue/inputicon'
import InputText from 'primevue/inputtext'
import Menubar from 'primevue/menubar'
import Menu from 'primevue/menu'
import Message from 'primevue/message'
import ProgressSpinner from 'primevue/progressspinner'
import { useToast } from 'primevue/usetoast'
import type { MenuItem } from 'primevue/menuitem'
import { isShareDarkMode, toggleShareDarkMode } from '../theme'
import type { RootInfo, DirEntry } from '../api'
import ShareFilePreviewDialog from '../components/ShareFilePreviewDialog.vue'
import {
  fetchRoots,
  fetchItems,
  itemsToEntries,
  itemsContentUrl,
  setAccessCodeCookie,
  getAccessCodeFromCookie,
  fetchPlatform,
  postUpload,
  postExtractZip,
  fetchSearch,
  fetchItemsContentBlob,
  getMountAccessCodesMap,
  mergeMountAccessCodes,
} from '../api'
import {
  buildShareBrowsePath,
  pathMatchSegments,
  rootAndVirtualFromSegments,
} from '../shareUrl'
import { isShareFilePreviewable } from '../sharePreviewFormats'

const route = useRoute()
const router = useRouter()
const toast = useToast()

const roots = ref<RootInfo[]>([])
/** 目录打包下载进行中：记录 path，用于按钮 loading */
const zipBusyPath = ref<string | null>(null)
const entries = ref<DirEntry[]>([])
/**
 * 访问码写入 session 后强制刷新行 class（sessionStorage 非响应式，需手动 bump）
 */
const accessUiTick = ref(0)
/** 表格多选行（切换目录或刷新列表时清空，避免残留选中态） */
const selectedRows = ref<DirEntry[]>([])
const loading = ref(false)
const error = ref('')
const showWantSharing = ref(false)
const accessCodeVisible = ref(false)
/** 403 响应中的 protected_mount_paths，决定弹窗内输入框数量与加密头顺序 */
const lastProtectedPaths = ref<string[] | null>(null)
/** 各挂载虚拟路径对应的访问码（与弹窗输入框绑定） */
const accessCodesByMount = reactive<Record<string, string>>({})
/** 弹窗中展示的挂载路径列表（模板用） */
const accessDialogPaths = computed(() => lastProtectedPaths.value ?? [])
let accessCodeRetry: (() => void) | null = null
const fileInputRef = ref<HTMLInputElement | null>(null)
const dirInputRef = ref<HTMLInputElement | null>(null)
/** 弹窗预览：子组件 ref，访问码提交后调用 reload */
const previewDialogRef = ref<InstanceType<typeof ShareFilePreviewDialog> | null>(null)
const previewOpen = ref(false)
const previewRoot = ref('')
const previewItemPath = ref('')
const previewFileName = ref('')
const uploading = ref(false)
const searchQuery = ref('')
const searchExt = ref('')
let searchTimer: ReturnType<typeof setTimeout> | null = null

/** 文件系统下拉菜单实例（PrimeVue Menu popup） */
const fsMenuRef = ref<InstanceType<typeof Menu> | null>(null)
/** 顶栏主题图标状态：与 html.share-dark 同步 */
const isDarkUi = ref(false)

/**
 * 当前选中的根目录在界面上的展示名称（用于顶栏居中）
 * 无选中时提示用户选择，避免空白
 */
/**
 * 表格首行「..」使用的虚拟 path，避免与真实文件路径冲突。
 * 检索模式下不插入此行，以免与跨目录搜索结果语义冲突。
 */
const PARENT_ENTRY_PATH = '__share_parent__'

/** 从 URL pathMatch 解析出的段（/share 之后） */
const routeSegments = computed(() => pathMatchSegments(route.params.pathMatch))

/** URL 中的 root 与虚拟路径；停在 /share 枢纽且无 path 段时为 null */
const parsedUrlPath = computed(() => rootAndVirtualFromSegments(routeSegments.value))

/**
 * 当前 API 使用的 root：仅当地址栏已包含 /share/{root}/… 的第一段（不在枢纽页用单根兜底，避免在 /share 误列目录）
 */
const effectiveRoot = computed((): string | null => parsedUrlPath.value.root)

/**
 * 当前虚拟路径（传给 items?path=）：仅在有 URL root 时有效
 */
const effectiveVirtualPath = computed((): string =>
  parsedUrlPath.value.root ? parsedUrlPath.value.virtualPath : '/'
)

/**
 * 多虚拟文件系统且当前 URL 仍为 /share（无 root 段）→ 选择界面
 */
const showRootSelector = computed(
  () => roots.value.length > 1 && !parsedUrlPath.value.root
)

/**
 * 目录浏览列表：非检索时在首行插入「..」，便于双击返回上一级或多根时回到选根界面。
 */
const displayEntries = computed((): DirEntry[] => {
  const searching =
    searchQuery.value.trim().length > 0 || searchExt.value.trim().length > 0
  if (searching) return entries.value
  const parentRow: DirEntry = {
    name: '..',
    path: PARENT_ENTRY_PATH,
    is_dir: true,
  }
  return [parentRow, ...entries.value]
})

/** 是否为合成的上一级占位行 */
function isParentEntry(row: DirEntry): boolean {
  return row.path === PARENT_ENTRY_PATH
}

/**
 * 本地是否已为该目录路径所需的全部受保护挂载保存访问码（sessionStorage 映射 + 仅一段时的 Cookie 兜底）。
 */
function isDirAccessUnlocked(data: DirEntry): boolean {
  if (!data.access_code_required) return true
  const mpaths = data.protected_mount_paths
  const er = effectiveRoot.value
  if (!er || !mpaths?.length) return false
  const map = getMountAccessCodesMap(er)
  const cookie = getAccessCodeFromCookie(er)
  return mpaths.every((mp) => {
    if (map[mp]?.trim()) return true
    if (mpaths.length === 1 && cookie?.trim()) return true
    return false
  })
}

/** 名称列图标：受保护目录用锁/开锁，其余同原文件夹/文件（依赖 accessUiTick 以在写入 session 后刷新） */
function dirEntryIconClass(data: DirEntry): string {
  void accessUiTick.value
  if (isParentEntry(data)) return 'pi pi-folder'
  if (data.is_dir && data.access_code_required) {
    return isDirAccessUnlocked(data) ? 'pi pi-lock-open' : 'pi pi-lock'
  }
  if (data.is_dir) return 'pi pi-folder'
  return 'pi pi-file'
}

/** 枢纽页单根等待跳转时的提示文案 */
const hubLoadingHint = computed(() => {
  if (roots.value.length === 0) return '正在加载共享目录…'
  return '正在进入文件系统…'
})

const currentRootDisplayName = computed(() => {
  const id = parsedUrlPath.value.root
  if (id) {
    const hit = roots.value.find((x) => String(x.id ?? 'v:0') === id)
    return hit?.name || id
  }
  if (roots.value.length > 1) return '选择共享目录'
  return 'Sharing'
})

/**
 * 文件系统菜单项：一项对应一个 root；当前 root 附加 styleClass 供样式高亮
 */
const fsMenuItems = computed((): MenuItem[] =>
  roots.value.map((r) => {
    const id = String(r.id ?? 'v:0')
    return {
      label: r.name || `目录 ${id}`,
      styleClass:
        effectiveRoot.value === id ? 'share-fs-menu-item--active' : undefined,
      command: () => {
        selectRoot(id)
        fsMenuRef.value?.hide()
      },
    }
  })
)

/** 点击「文件系统」按钮时展开/收起弹出菜单 */
function onFsMenuButtonClick(event: Event) {
  fsMenuRef.value?.toggle(event)
}

/** 顶栏明暗切换：写入 localStorage 并刷新图标状态 */
function onToggleTheme() {
  toggleShareDarkMode()
  isDarkUi.value = isShareDarkMode()
}

/** 防抖执行检索：有搜索词时调用 fetchSearch，否则恢复目录列表 */
function debouncedSearch() {
  if (searchTimer) clearTimeout(searchTimer)
  searchTimer = setTimeout(runSearch, 350)
}

/** 弹窗内展示用：服务端用 "/" 表示 VFS 根级访问码，避免标签只显示一个斜杠 */
function formatAccessGateLabel(mp: string): string {
  if (mp === '/') return '共享根（本虚拟文件系统）'
  return mp
}

/** 打开访问码弹窗前：按 403 返回的当前待填门路径生成输入框，并从 session 预填已保存的访问码 */
function prepareAccessCodeDialog(paths: string[] | null | undefined) {
  const list = (paths ?? []).filter((p) => p && p.length > 0)
  lastProtectedPaths.value = list.length > 0 ? list : null
  const root = effectiveRoot.value
  const stored = root ? getMountAccessCodesMap(root) : {}
  for (const k of Object.keys(accessCodesByMount)) {
    delete accessCodesByMount[k]
  }
  for (const mp of list) {
    accessCodesByMount[mp] = stored[mp] ?? ''
  }
}

/**
 * 预览接口返回需访问码：打开同一访问码弹窗，确认后仅重试预览子组件（不刷新整表）。
 */
function onPreviewAccessCodeRequired(paths: string[] | undefined) {
  const list = paths?.filter((p) => p.length > 0)
  if (list?.length) {
    prepareAccessCodeDialog(list)
  } else if (lastProtectedPaths.value?.length) {
    prepareAccessCodeDialog(lastProtectedPaths.value)
  } else {
    prepareAccessCodeDialog([])
  }
  accessCodeVisible.value = true
  accessCodeRetry = () => {
    previewDialogRef.value?.reload()
  }
}

async function runSearch() {
  searchTimer = null
  if (!effectiveRoot.value) return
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
      effectiveRoot.value!,
      q || undefined,
      ext || undefined,
      undefined,
      lastProtectedPaths.value ?? undefined
    )
    entries.value = data.entries
    lastProtectedPaths.value = null
  } catch (e: unknown) {
    const err = e as Error & { protectedMountPaths?: string[] }
    const msg = err.message
    if (msg === 'ACCESS_CODE_REQUIRED') {
      const paths = err.protectedMountPaths?.filter((p) => p.length > 0)
      if (paths?.length) {
        prepareAccessCodeDialog(paths)
      } else if (lastProtectedPaths.value?.length) {
        prepareAccessCodeDialog(lastProtectedPaths.value)
      } else {
        prepareAccessCodeDialog([])
      }
      accessCodeVisible.value = true
      accessCodeRetry = () => runSearch()
    } else {
      error.value = '检索失败: ' + msg
    }
  } finally {
    loading.value = false
  }
}

/** 面包屑首页：PrimeVue Home 图标，回到当前 root 的虚拟根 / */
const breadcrumbHome = computed(
  (): MenuItem => ({
    icon: 'pi pi-home',
    /** 供读屏与悬停提示（自定义 #item 时 label 常为空） */
    title: '共享根目录',
    command: () => {
      const er = effectiveRoot.value
      if (!er) return
      router.push({ path: buildShareBrowsePath(er, '/') })
    },
  })
)

/**
 * 面包屑路径段上限（**不含** Home；Home 始终单独一项）。
 * - 虚拟路径段数 ≤ 该值：不插入「...」，全部展示。
 * - 超过该值：`Home > ... >` 尾部最多仍保留本值那么多个段；多出的前缀从最左侧逐段藏入「...」，
 *   每下钻一级通常只多藏一段，观感连续。
 */
const BREADCRUMB_MAX_VISIBLE_SEGMENTS = 5

/**
 * 超过上限后的尾部可见段数：恒为 min(上限, total-1)，保证至少折叠掉最左 1 段。
 */
function breadcrumbSuffixLenAfterCollapse(total: number): number {
  if (total <= BREADCRUMB_MAX_VISIBLE_SEGMENTS) return total
  return Math.min(BREADCRUMB_MAX_VISIBLE_SEGMENTS, total - 1)
}

/** 标记为省略占位项（模板中渲染为不可点击的 span） */
function isBreadcrumbEllipsisItem(item: MenuItem): boolean {
  return !!(item as MenuItem & { ellipsis?: boolean }).ellipsis
}

/** 面包屑除首页外的路径段；过深时形如 Home > … > 父 > 父 > 当前 */
const breadcrumbItems = computed((): MenuItem[] => {
  const er = effectiveRoot.value
  if (!er) return []
  const vp = effectiveVirtualPath.value.replace(/^\/+/, '')
  const parts = vp ? vp.split('/').filter(Boolean) : []
  if (parts.length === 0) return []

  const mkItem = (endExclusive: number): MenuItem => {
    const segmentPath = '/' + parts.slice(0, endExclusive).join('/')
    return {
      label: parts[endExclusive - 1],
      command: () =>
        router.push({ path: buildShareBrowsePath(er, segmentPath) }),
    }
  }

  const suffixLen = breadcrumbSuffixLenAfterCollapse(parts.length)
  if (suffixLen >= parts.length) {
    return parts.map((_, i) => mkItem(i + 1))
  }

  const hiddenPrefix = parts.length - suffixLen
  const items: MenuItem[] = [
    {
      label: '...',
      ellipsis: true,
    } as MenuItem & { ellipsis: boolean },
  ]
  for (let i = hiddenPrefix; i < parts.length; i++) {
    items.push(mkItem(i + 1))
  }
  return items
})

function formatSize(bytes: number): string {
  if (bytes < 1024) return bytes + ' B'
  if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KB'
  return (bytes / (1024 * 1024)).toFixed(1) + ' MB'
}

/**
 * 目录/文件行样式；受保护且本地未存码时附加淡黄底（accessUiTick 用于 session 更新后重算行 class）。
 */
function fileRowClass(data: DirEntry) {
  void accessUiTick.value
  if (isParentEntry(data)) return 'share-row-dir'
  if (data.is_dir) {
    if (data.access_code_required && !isDirAccessUnlocked(data)) {
      return 'share-row-dir share-row-dir-protected-locked'
    }
    return 'share-row-dir'
  }
  return 'share-row-file'
}

/**
 * 双击：「..」→ 根目录回枢纽选根页（多根）或停留由路由处理；目录→进入子路径；
 * 文件→仅当扩展名在前端白名单内时打开预览，否则 Toast 提示不支持。
 */
function onFileRowDblClick(e: { data: DirEntry }) {
  const row = e.data
  if (isParentEntry(row)) {
    goParentOrRootSelector()
    return
  }
  if (row.is_dir) {
    navigate(row.path)
    return
  }
  const er = effectiveRoot.value
  if (!er) return
  if (isShareFilePreviewable(row.name)) {
    previewRoot.value = er
    previewItemPath.value = row.path
    previewFileName.value = row.name
    previewOpen.value = true
  } else {
    toast.add({
      severity: 'warn',
      summary: '不支持在线预览',
      detail: '该文件类型未列入可预览列表，请使用下载按钮获取文件。',
      life: 4500,
    })
  }
}

/** 在虚拟根目录双击「..」：进入 /share 枢纽（多根显示选根卡片）；否则进入上一级路径 */
function goParentOrRootSelector() {
  const er = effectiveRoot.value
  if (!er) return
  const vpRaw = effectiveVirtualPath.value.replace(/\/+$/, '') || '/'
  if (vpRaw === '/' || vpRaw === '') {
    router.push({ path: '/' })
    return
  }
  const parts = vpRaw.split('/').filter(Boolean)
  parts.pop()
  const parentPath = parts.length > 0 ? '/' + parts.join('/') : '/'
  navigate(parentPath)
}

async function loadRoots() {
  roots.value = await fetchRoots()
}

async function loadList(retryWithCode?: string | null, protectedPaths?: string[] | null) {
  if (!effectiveRoot.value) return
  loading.value = true
  error.value = ''
  try {
    const data = await fetchItems(
      effectiveRoot.value,
      effectiveVirtualPath.value,
      retryWithCode ?? undefined,
      protectedPaths ?? lastProtectedPaths.value ?? undefined
    )
    entries.value = data.type === 'directory' && data.children
      ? itemsToEntries(data.children)
      : []
    lastProtectedPaths.value = null
  } catch (e: unknown) {
    const err = e as Error & { protectedMountPaths?: string[] }
    const msg = err.message
    if (msg === 'ACCESS_CODE_REQUIRED') {
      const paths = err.protectedMountPaths?.filter((p) => p.length > 0)
      if (paths?.length) {
        prepareAccessCodeDialog(paths)
      } else if (lastProtectedPaths.value?.length) {
        prepareAccessCodeDialog(lastProtectedPaths.value)
      } else {
        prepareAccessCodeDialog([])
      }
      accessCodeVisible.value = true
      accessCodeRetry = () =>
        loadList(undefined, lastProtectedPaths.value ?? undefined)
    } else {
      error.value = '加载失败: ' + msg
    }
  } finally {
    loading.value = false
  }
}

function submitAccessCode() {
  const root = effectiveRoot.value
  const paths = lastProtectedPaths.value
  if (!root || !paths?.length) return
  const partial: Record<string, string> = {}
  for (const mp of paths) {
    const v = (accessCodesByMount[mp] ?? '').trim()
    if (!v) {
      toast.add({
        severity: 'warn',
        summary: '访问码未填全',
        detail: `请填写「${formatAccessGateLabel(mp)}」的访问码`,
        life: 4000,
      })
      return
    }
    partial[mp] = v
  }
  mergeMountAccessCodes(root, partial)
  setAccessCodeCookie(root, partial[paths[0]] ?? '')
  accessUiTick.value++
  accessCodeVisible.value = false
  accessCodeRetry?.()
}

/** 取消：清空待重试状态并回退到上一级 URL，避免「已进子路径但列表未加载」时再次双击不触发请求 */
function cancelAccessCodeDialog() {
  accessCodeVisible.value = false
  accessCodeRetry = null
  lastProtectedPaths.value = null
  for (const k of Object.keys(accessCodesByMount)) {
    delete accessCodesByMount[k]
  }
  revertUrlAfterAccessCodeCancelled()
}

function revertUrlAfterAccessCodeCancelled() {
  const er = effectiveRoot.value
  if (!er) return
  const vpRaw = effectiveVirtualPath.value.replace(/\/+$/, '') || '/'
  if (vpRaw === '/' || vpRaw === '') return
  const parts = vpRaw.split('/').filter(Boolean)
  if (parts.length === 0) return
  parts.pop()
  const parentPath = parts.length > 0 ? '/' + parts.join('/') : '/'
  router.replace({ path: buildShareBrowsePath(er, parentPath) })
}

/**
 * 选择共享根目录
 * 1. 更新当前根目录状态
 * 2. 将 root 写入 URL 查询参数，便于刷新后保持选择
 * 3. 显式调用 loadList 确保立即加载目录内容（不依赖 watch 时机）
 */
function selectRoot(id: string) {
  router.replace({ path: buildShareBrowsePath(id, '/') })
}

/** 进入子目录：写入 /share/{root}/... ；若目标与当前 URL 一致则强制重新拉列表（用于取消访问码后重试） */
function navigate(virtualPath: string) {
  const er = effectiveRoot.value
  if (!er) return
  const norm = (p: string) => {
    const t = p.replace(/\/+$/, '')
    return t ? t : '/'
  }
  if (norm(effectiveVirtualPath.value) === norm(virtualPath)) {
    void loadList(undefined, lastProtectedPaths.value ?? undefined)
    return
  }
  router.push({ path: buildShareBrowsePath(er, virtualPath) })
}

/** 异步打包下载目录，带加载态与访问码头 */
async function downloadDirectoryZip(data: DirEntry) {
  const er = effectiveRoot.value
  if (!er) return
  zipBusyPath.value = data.path
  try {
    const blob = await fetchItemsContentBlob(
      er,
      data.path,
      undefined,
      lastProtectedPaths.value ?? undefined
    )
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `${data.name}.zip`
    a.click()
    URL.revokeObjectURL(url)
  } catch (e) {
    alert(e instanceof Error ? e.message : String(e))
  } finally {
    zipBusyPath.value = null
  }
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
  if (!effectiveRoot.value) return
  fileInputRef.value?.click()
}

/** 触发目录上传（ZIP） */
function triggerDirUpload() {
  if (!effectiveRoot.value) return
  dirInputRef.value?.click()
}

/** 文件选择后上传（409 时弹窗确认是否覆盖） */
async function onFileSelected(e: Event) {
  const input = e.target as HTMLInputElement
  const files = input.files
  if (!files?.length || !effectiveRoot.value) return
  uploading.value = true
  const code = getAccessCodeFromCookie(effectiveRoot.value)
  try {
    for (let i = 0; i < files.length; i++) {
      try {
        await postUpload(
          effectiveRoot.value,
          effectiveVirtualPath.value,
          files[i],
          false,
          code
        )
      } catch (upErr) {
        const msg = upErr instanceof Error ? upErr.message : String(upErr)
        if (msg.includes('已存在') || msg.includes('overwrite')) {
          if (confirm(`${files[i].name} 已存在，是否覆盖？`)) {
            await postUpload(
              effectiveRoot.value,
              effectiveVirtualPath.value,
              files[i],
              true,
              code
            )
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
  if (!file || !effectiveRoot.value) return
  uploading.value = true
  const code = getAccessCodeFromCookie(effectiveRoot.value)
  try {
    await postExtractZip(
      effectiveRoot.value,
      effectiveVirtualPath.value,
      file,
      code
    )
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

// 切换 root / 虚拟路径时：有搜索词则检索，否则列目录
watch(
  [effectiveRoot, effectiveVirtualPath],
  () => {
    selectedRows.value = []
    if (!effectiveRoot.value) return
    if (searchQuery.value.trim() || searchExt.value.trim()) {
      runSearch()
    } else {
      loadList()
    }
  },
  { immediate: true }
)

// 检索结果或条目集变化时清空多选，避免选中项与当前列表不一致
watch(entries, () => {
  selectedRows.value = []
})

// 「..」行不参与多选，避免表头全选选中占位行
watch(
  selectedRows,
  (sel) => {
    if (!sel?.length) return
    const next = sel.filter((r) => !isParentEntry(r))
    if (next.length !== sel.length) selectedRows.value = next
  },
  { deep: true }
)

onMounted(async () => {
  isDarkUi.value = isShareDarkMode()
  await loadRoots()
  await initWantSharing()
  /** 旧书签 ?root= 迁移到路径形态 /share/{root} */
  const legacyRoot = route.query.root as string | undefined
  if (legacyRoot && routeSegments.value.length === 0) {
    router.replace({ path: buildShareBrowsePath(legacyRoot, '/') })
    return
  }
  /**
   * /share 枢纽：仅一个虚拟文件系统时重定向到 /share/{root}（root 须编码，如 v%3A0）
   * 多根时留在 /share，由 showRootSelector 展示选择界面
   */
  if (roots.value.length === 1 && routeSegments.value.length === 0) {
    const id = String(roots.value[0].id ?? 'v:0')
    router.replace({ path: buildShareBrowsePath(id, '/') })
  }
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

/* ---------- 顶栏 Menubar 容器：卡片包一层，内部 Menubar 去边框以免双层线框 ---------- */
.top-menubar-shell {
  position: relative;
  margin-bottom: 1.25rem;
  padding: 0.2rem 0.35rem;
  overflow: visible;
}

:deep(.share-top-menubar.p-menubar) {
  width: 100%;
  border: none;
  background: transparent;
  padding-inline: 0.25rem;
}

.top-menubar-start {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  flex-wrap: wrap;
  min-width: 0;
}

.app-logo-svg {
  flex-shrink: 0;
  display: block;
}

.app-brand-name {
  font-weight: 700;
  font-size: 1.1rem;
  letter-spacing: -0.02em;
  color: var(--p-text-color);
  white-space: nowrap;
}

.fs-menu-trigger {
  flex-shrink: 0;
}

.top-menubar-end {
  display: flex;
  align-items: center;
  gap: 0.35rem;
  flex-wrap: wrap;
  justify-content: flex-end;
}

.nav-search-field {
  width: 10.5rem;
  min-width: 7rem;
  max-width: 14rem;
}

.nav-search-input {
  width: 100%;
}

.nav-icon-btn {
  flex-shrink: 0;
}

/* 顶栏正中：当前文件系统名称（与 Menubar 同行、绝对居中） */
.top-menubar-center {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  pointer-events: none;
  font-weight: 600;
  font-size: 0.95rem;
  color: var(--p-text-color);
  max-width: min(40vw, 260px);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

@media (max-width: 720px) {
  .top-menubar-center {
    display: none;
  }
}

/* 文件系统菜单：当前根目录条目高亮 */
:deep(.share-fs-menu-item--active) {
  background: var(--p-highlight-background);
  color: var(--p-highlight-color);
  font-weight: 600;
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

/* 用户手动深色（html.share-dark）时与系统媒体查询等效，避免仅组件 token 变深、卡片仍浅 */
:global(html.share-dark) .surface-card {
  background: var(--p-surface-900);
  border-color: var(--p-surface-700);
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.04) inset,
    0 8px 32px rgba(0, 0, 0, 0.5);
}

/* ---------- 列表主卡片内：面包屑 + 工具行与表格同一面板 ---------- */
.browse-main-panel {
  padding: 0;
  overflow: hidden;
}

.browse-panel-toolbar {
  padding: 1rem 1.25rem 0.875rem;
  border-bottom: 1px solid var(--p-surface-border);
}

.browse-panel-table {
  min-height: 10rem;
}

.browse-panel-toolbar .toolbar-row {
  width: 100%;
  min-width: 0;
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

/* 顶栏已收纳文件名搜索后，扩展名输入在工具条内可适当放宽 */
.ext-input--wide {
  max-width: 420px;
  flex: 1 1 280px;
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
  text-decoration: none;
}

/* 首页图标：与文字链一致无下划线 */
:deep(.breadcrumb-root .p-breadcrumb-home-item a),
:deep(.breadcrumb-root .p-breadcrumb-home-item .p-breadcrumb-item-icon) {
  text-decoration: none;
}

:deep(.breadcrumb-root .p-breadcrumb-separator),
:deep(.breadcrumb-root .p-breadcrumb-separator-icon) {
  color: var(--p-text-muted-color);
}

/* 折叠后的省略段：非链接、弱化，提示不可点 */
.share-breadcrumb-ellipsis {
  color: var(--p-text-muted-color);
  font-weight: 600;
  letter-spacing: 0.02em;
  user-select: none;
  cursor: default;
  padding: 0 0.1rem;
}

/* ---------- /share 枢纽：单根即将 replace 时的占位 ---------- */
.share-hub-loading {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1rem;
  min-height: 14rem;
  padding: 2rem 1.5rem;
}

.share-hub-loading-text {
  margin: 0;
  font-size: 0.95rem;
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

/* PrimeVue Card：外框层次与旧版 .root-card 一致 */
.root-option-card-root {
  min-width: 140px;
  background: var(--p-surface-50);
  border: 1px solid var(--p-surface-200);
  border-radius: 12px;
  box-shadow: none;
  transition:
    border-color 0.2s ease,
    box-shadow 0.2s ease,
    transform 0.2s ease;
}

.root-option-card-root:hover {
  border-color: var(--p-primary-color);
  transform: translateY(-2px);
  box-shadow: 0 6px 20px rgba(15, 23, 42, 0.1);
}

.root-option-card-body {
  padding: 0.35rem;
}

/* 内层 Button：铺满卡片内容区，纵向排图标与标题 */
.root-card-action {
  display: flex;
  width: 100%;
  min-width: 8rem;
  flex-direction: column;
  align-items: center;
  gap: 0.75rem;
  padding: 1.25rem 1.5rem;
}

@media (prefers-color-scheme: dark) {
  .root-option-card-root {
    background: var(--p-surface-800);
    border-color: var(--p-surface-600);
  }

  .root-option-card-root:hover {
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.45);
  }
}

:global(html.share-dark) .root-option-card-root {
  background: var(--p-surface-800);
  border-color: var(--p-surface-600);
}

:global(html.share-dark) .root-option-card-root:hover {
  box-shadow: 0 6px 24px rgba(0, 0, 0, 0.45);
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

/* 预览/下载：锚点按钮上的图标不应出现链接下划线 */
.file-item-actions :deep(a.p-button) {
  text-decoration: none;
}

.file-item-actions :deep(a.p-button .p-button-icon) {
  text-decoration: none;
}

.loading {
  padding: 2.5rem;
  display: flex;
  justify-content: center;
  align-items: center;
}

/* 错误/空状态：外层留白，内层交给 PrimeVue Message */
.share-state-padding {
  margin: 1rem 1.25rem 1.25rem;
}

.share-inline-message {
  width: 100%;
}

.share-empty-wrap {
  display: flex;
  justify-content: center;
  padding: 2rem 1.25rem 2.5rem;
}

.share-empty-message {
  max-width: 28rem;
  width: 100%;
}

/* DataTable：嵌入内容卡片内，去掉表格外框与斑马纹冲突 */
.share-file-table {
  padding: 0;
}

:deep(.share-file-table.p-datatable) {
  border: none;
}

:deep(.share-file-table .p-datatable-thead > tr > th) {
  background: transparent;
  color: var(--p-text-muted-color);
  font-weight: 600;
  font-size: 0.8rem;
  border-color: var(--p-surface-border);
}

:deep(.share-file-table .p-datatable-tbody > tr > td) {
  border-color: var(--p-surface-border);
  color: var(--p-text-color);
}

/* 行悬停：Prime row-hover 已加高亮类，此处补过渡使反馈更顺滑 */
:deep(.share-file-table .p-datatable-tbody > tr) {
  transition:
    background-color 0.15s ease,
    box-shadow 0.15s ease;
}

:deep(.share-file-table .p-datatable-tbody > tr.share-row-dir) {
  cursor: pointer;
  background: color-mix(in srgb, var(--p-primary-color) 6%, transparent);
  font-weight: 600;
}

/* 受保护目录且本地尚未保存所需访问码：淡黄底，与已解锁行区分 */
:deep(.share-file-table .p-datatable-tbody > tr.share-row-dir-protected-locked) {
  background: color-mix(in srgb, #f5d76e 32%, var(--p-surface-0));
}

:global(html.share-dark)
  :deep(.share-file-table .p-datatable-tbody > tr.share-row-dir-protected-locked) {
  background: color-mix(in srgb, #b8860b 22%, var(--p-surface-900));
}

:deep(.share-row-dir .file-cell-main > .pi-lock) {
  color: var(--p-orange-500);
}

:deep(.share-row-dir .file-cell-main > .pi-lock-open) {
  color: var(--p-primary-color);
}

:deep(.share-file-table .p-datatable-tbody > tr.share-row-file) {
  cursor: default;
  background: transparent;
}

:deep(.share-file-table .p-datatable-tbody > tr.share-row-file:nth-child(even)) {
  background: color-mix(in srgb, var(--p-surface-500) 4%, transparent);
}

.file-cell-main {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-width: 0;
  /* 名称列：禁止拖选文字，避免双击/滑动时误选整段文件名 */
  user-select: none;
  -webkit-user-select: none;
}

.file-cell-main > i {
  flex-shrink: 0;
  font-size: 1.15rem;
}

:deep(.share-row-dir .file-cell-main > .pi-folder) {
  color: var(--p-primary-color);
}

:deep(.share-row-file .file-cell-main > .pi-file) {
  color: var(--p-text-muted-color);
}

.file-cell-main .name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

:deep(.share-row-dir .file-cell-main .name) {
  color: var(--p-text-color);
}

:deep(.share-row-file .file-cell-main .name) {
  color: var(--p-text-muted-color);
  font-weight: 500;
}

.share-col-size .meta {
  color: var(--p-text-muted-color);
  font-size: 0.85rem;
}

.share-empty-in-table {
  padding: 2rem 1rem 2.25rem;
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

/* 多级访问码：每行一个挂载路径 + 密码框 */
.access-code-field {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
  margin-top: 0.85rem;
}

.access-code-field:first-of-type {
  margin-top: 0.5rem;
}

.access-code-label {
  font-size: 0.8rem;
  font-weight: 600;
  color: var(--p-text-muted-color);
  word-break: break-all;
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
  .browse-panel-toolbar {
    padding: 0.875rem 1rem 0.75rem;
  }

  .nav-search-field {
    width: 100%;
    max-width: none;
    flex: 1 1 100%;
  }

  .ext-input,
  .ext-input--wide {
    max-width: none;
    flex-basis: 100%;
  }

  .toolbar-actions {
    width: 100%;
    justify-content: flex-start;
  }
}
</style>
