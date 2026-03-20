<script setup lang="ts">
/**
 * Sharing 管理端根组件：主界面、设置、VFS 详情与各类弹窗（行为对齐原 ui-old）
 */
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-shell'
import Button from 'primevue/button'
import Card from 'primevue/card'
import DataTable from 'primevue/datatable'
import Column from 'primevue/column'
import Dialog from 'primevue/dialog'
import InputText from 'primevue/inputtext'
import InputNumber from 'primevue/inputnumber'
import Checkbox from 'primevue/checkbox'
import Tabs from 'primevue/tabs'
import TabList from 'primevue/tablist'
import Tab from 'primevue/tab'
import TabPanels from 'primevue/tabpanels'
import TabPanel from 'primevue/tabpanel'
import TreeTable from 'primevue/treetable'
import Tag from 'primevue/tag'
import Toolbar from 'primevue/toolbar'
import Listbox from 'primevue/listbox'
import Select from 'primevue/select'
import Toast from 'primevue/toast'
import DatePicker from 'primevue/datepicker'
import ConfirmDialog from 'primevue/confirmdialog'
import FloatLabel from 'primevue/floatlabel'
import InputGroup from 'primevue/inputgroup'
import InputGroupAddon from 'primevue/inputgroupaddon'
import TreeSelect from 'primevue/treeselect'
import { useToast } from 'primevue/usetoast'
import { useConfirm } from 'primevue/useconfirm'

import { useManagerStore, defaultPerms } from '@/composables/useManagerStore'
import {
  buildMainVfsTreeTableRoots,
  expandedKeysForMainVfsTable,
} from '@/lib/mainVfsTreeTable'
import { buildVfsDetailTreeTableRoots, type VfsDetailTreeRowData } from '@/lib/detailVfsTreeTable'
import {
  EXTENSION_CATEGORY_TREE,
  extListToTreeKeys,
  partitionExtsForTree,
  treeKeysToExtList,
  type ExtTreeSelectionKeys,
} from '@/lib/extPermissionTree'
import { checkMountOverlap, mountsToTree, normalizePath, sortTreeChildren } from '@/lib/vfsTree'
import type { DirPermissions, TreeNode, VirtualFileSystem } from '@/types/config'
import type { TreeNode as PrimeTreeNode } from 'primevue/treenode'
import MainVfsPermissionIcons from '@/components/MainVfsPermissionIcons.vue'

const toast = useToast()
const confirm = useConfirm()

const {
  virtualFileSystems,
  serverHost,
  serverPort,
  loadConfig,
  saveConfigSilent,
} = useManagerStore()

type ViewId = 'main' | 'settings' | 'vfsDetail'
type SettingsPanelId = 'service' | 'vfs' | 'cache'

/** 设置页左侧导航项：Listbox 使用 label/value，icon 用于选项模板 */
const settingsNavOptions: { label: string; value: SettingsPanelId; icon: string }[] = [
  { label: '服务', value: 'service', icon: 'pi pi-server' },
  { label: '虚拟文件系统', value: 'vfs', icon: 'pi pi-database' },
  { label: '缓存', value: 'cache', icon: 'pi pi-save' },
]

const currentView = ref<ViewId>('main')
const settingsPanel = ref<SettingsPanelId>('service')
/**
 * 打开设置页时由 get_local_ip 填充，用于「局域网」选项的展示值及 host 白名单校验。
 * 探测失败时为 null，此时「局域网」项置灰且不可用。
 */
const settingsProbeLanIp = ref<string | null>(null)
const statusText = ref('检测中...')
const statusRunning = ref(false)
/** 配置中的监听 host:port，与运行状态无关，供主界面「监听地址」展示 */
const listenAddress = ref('-')
const serverAddr = ref('-')
const shareUrl = ref('')
/** 启停切换进行中，防止连点与 Toggle 与后端状态短暂不一致 */
const serviceActionBusy = ref(false)
/** 主界面 VFS Tabs 的受控值（与 PrimeVue Tab/TabPanel 的 value 一致，使用字符串） */
const mainVfsTabStr = ref('0')
/** 主界面只读 TreeTable 展开键（切换标签时按策略重置） */
const mainVfsExpandedKeys = ref<Record<string, boolean>>({})
const currentEditingVfsIndex = ref(-1)
const selectedTreePath = ref('/')

/** 节点配置弹窗：`new-mount` 表示刚选完真实路径、尚未写入配置的挂载 */
const nodeConfigVisible = ref(false)
const nodeConfigMode = ref<'mount' | 'vdir' | 'new-mount'>('mount')
const nodeConfigVfsIndex = ref(-1)
const nodeConfigMountIndex = ref(-1)
const vdirConfigPath = ref('')
const ncId = ref('')
const ncName = ref('')
const ncAccess = ref('')
/** 挂载节点有效期，DatePicker 使用 Date，vdir 无此字段故为 null */
const ncExpires = ref<Date | null>(null)
const ncRealPathDisplay = ref('')
/**
 * 新建挂载：在系统选择器返回后暂存父路径与真实路径；
 * 用户点保存时才 push 到 `mounts`。
 */
const pendingNewMount = ref<{
  parentPath: string
  pick: { path: string; is_file: boolean }
} | null>(null)

/** 详情页 TreeTable 展开状态 */
const detailVfsExpandedKeys = ref<Record<string, boolean>>({})

/** 权限弹窗 */
const permsVisible = ref(false)
const permsEditVfsIndex = ref(-1)
const permsEditMountIndex = ref(-1)
/** 当前编辑的挂载是否为文件映射（用于隐藏目录专属权限块） */
const permsEditIsFile = ref(false)
const permsForm = ref<DirPermissions>(defaultPerms())

/** 扩展名白名单 / 预览：TreeSelect 勾选键与自定义逗号串（仅白名单，无黑名单） */
const uploadWhitelistTreeKeys = ref<ExtTreeSelectionKeys>({})
const downloadWhitelistTreeKeys = ref<ExtTreeSelectionKeys>({})
const previewExtTreeKeys = ref<ExtTreeSelectionKeys>({})

/** 新建虚拟目录 */
const vdirModalVisible = ref(false)
const vdirPendingVfs = ref(-1)
const vdirPendingParent = ref('/')
const vdirNewId = ref('')
const vdirNewName = ref('')
const vdirNewAccess = ref('')

const treeForDetail = computed<TreeNode | null>(() => {
  if (currentEditingVfsIndex.value < 0) return null
  const vfs = virtualFileSystems.value[currentEditingVfsIndex.value]
  if (!vfs) return null
  const tree = mountsToTree(vfs.mounts || [], vfs.virtual_dirs || [])
  sortTreeChildren(tree)
  return tree
})

const vfsDetailNameModel = ref('')
const vfsDetailNameEditing = ref(false)

const nodeConfigHeaderText = computed(() => {
  if (nodeConfigMode.value === 'new-mount') return '新增映射配置'
  if (nodeConfigMode.value === 'mount') return '映射配置'
  return '虚拟目录配置'
})

watch(currentEditingVfsIndex, (i) => {
  if (i >= 0) {
    const vfs = virtualFileSystems.value[i]
    vfsDetailNameModel.value = vfs?.name || ''
  }
})

function showView(v: ViewId): void {
  currentView.value = v
}

async function refreshStatus(): Promise<void> {
  try {
    const [status, ip] = await Promise.all([
      invoke<{ running: boolean; address: string; host: string; port: number }>(
        'get_server_status',
      ),
      invoke<string>('get_local_ip').catch(() => null),
    ])
    statusRunning.value = status.running
    statusText.value = status.running ? '运行中' : '已停止'
    listenAddress.value = `${status.host}:${status.port}`
    serverAddr.value = status.running ? status.address : '-'
    if (status.running && ip) {
      const addr = status.address || ''
      shareUrl.value = addr.replace(/^http:\/\/[^:]+/, `http://${ip}`) + '/share'
    } else {
      shareUrl.value = ''
    }
  } catch (e) {
    statusText.value = '错误: ' + String(e)
    listenAddress.value = '-'
    serverAddr.value = '-'
    shareUrl.value = ''
  }
}

/**
 * 停止服务后优雅关闭异步完成，`SERVER_RUNNING` 可能短暂仍为 true，轮询刷新避免按钮状态错位。
 */
async function pollUntilServerStopped(maxWaitMs = 8000): Promise<void> {
  const step = 80
  const deadline = Date.now() + maxWaitMs
  while (Date.now() < deadline) {
    await refreshStatus()
    if (!statusRunning.value) return
    await new Promise((r) => setTimeout(r, step))
  }
}

/** 监听地址下拉选项：固定顺序为 本地 → 局域网 → 任意 */
const listenHostOptions = computed(() => {
  const ip = settingsProbeLanIp.value
  const list: { label: string; value: string; disabled?: boolean }[] = [
    { label: '本地 127.0.0.1', value: '127.0.0.1' },
  ]
  if (ip) {
    list.push({ label: `局域网 ${ip}`, value: ip })
  } else {
    list.push({ label: '局域网（不可用）', value: '__lan_unreachable__', disabled: true })
  }
  list.push({ label: '任意 0.0.0.0', value: '0.0.0.0' })
  return list
})

/**
 * 监听地址仅允许三选一（或探测到的局域网 IP）；配置文件中的其它值统一回落到 0.0.0.0 并写回。
 */
async function normalizeListenHostAfterProbe(lanIp: string | null): Promise<void> {
  const h = serverHost.value.trim()
  const lanOk = lanIp !== null && lanIp.length > 0 && h === lanIp
  const allowed = h === '127.0.0.1' || h === '0.0.0.0' || lanOk
  if (!allowed) {
    serverHost.value = '0.0.0.0'
    await saveConfigSilent()
  }
}

function switchSettingsPanel(panel: SettingsPanelId): void {
  const prev = settingsPanel.value
  if (prev === 'service' && panel !== 'service') {
    void saveConfigSilent()
  }
  settingsPanel.value = panel
}

async function goSettings(): Promise<void> {
  await loadConfig()
  let lan: string | null = null
  try {
    const ip = await invoke<string>('get_local_ip')
    if (ip && typeof ip === 'string' && ip.trim().length > 0) {
      lan = ip.trim()
    }
  } catch {
    lan = null
  }
  settingsProbeLanIp.value = lan
  await normalizeListenHostAfterProbe(lan)
  showView('settings')
  settingsPanel.value = 'service'
}

/** 用户在下拉中切换监听地址后立即持久化 */
async function onServerListenHostChange(): Promise<void> {
  await saveConfigSilent()
}

async function backFromSettings(): Promise<void> {
  if (settingsPanel.value === 'service') {
    await saveConfigSilent()
  }
  showView('main')
}

function openVfsDetail(vfsIndex: number): void {
  currentEditingVfsIndex.value = vfsIndex
  selectedTreePath.value = '/'
  const vfs = virtualFileSystems.value[vfsIndex]
  vfsDetailNameModel.value = vfs?.name || ''
  showView('vfsDetail')
}

async function closeVfsDetail(): Promise<void> {
  currentEditingVfsIndex.value = -1
  showView('settings')
  settingsPanel.value = 'vfs'
  await loadConfig()
}

async function onVfsDetailNameBlur(): Promise<void> {
  const i = currentEditingVfsIndex.value
  if (i < 0) return
  const v = virtualFileSystems.value[i]
  if (v) {
    v.name = vfsDetailNameModel.value.trim() || '未命名'
    await saveConfigSilent()
  }
}

function startEditVfsDetailName(): void {
  vfsDetailNameEditing.value = true
}

async function saveVfsDetailNameEdit(): Promise<void> {
  await onVfsDetailNameBlur()
  vfsDetailNameEditing.value = false
}

function addVfs(): void {
  const id = `v:${virtualFileSystems.value.length}`
  virtualFileSystems.value.push({
    id,
    name: '新文件系统',
    access_code: null,
    virtual_dirs: [{ path: '/', id: '', name: '/', access_code: null }],
    mounts: [],
  })
  void saveConfigSilent()
}

function removeVfs(vfsIndex: number): void {
  confirm.require({
    message: '确定要删除此虚拟文件系统吗？',
    header: '确认删除',
    accept: () => {
      virtualFileSystems.value.splice(vfsIndex, 1)
      virtualFileSystems.value.forEach((vfs, i) => {
        vfs.id = `v:${i}`
      })
      void saveConfigSilent()
    },
  })
}

function openVirtualDirModal(vfsIndex: number, parentPath: string): void {
  vdirPendingVfs.value = vfsIndex
  vdirPendingParent.value = parentPath || '/'
  vdirNewId.value = ''
  vdirNewName.value = ''
  vdirNewAccess.value = ''
  vdirModalVisible.value = true
}

async function onVdirDialogShow(): Promise<void> {
  await nextTick()
  ;(document.getElementById('vdir-new-path-name') as HTMLInputElement | null)?.focus()
}

function validatePathNameForInput(input: string): string | null {
  const t = input.trim()
  if (!t) return '路径名不能为空'
  if (/[\/\\]/.test(t)) return '路径名不能包含 / 或 \\'
  return null
}

function addVirtualDirWithId(): void {
  const rawName = vdirNewId.value.trim()
  const err = validatePathNameForInput(rawName)
  if (err) {
    toast.add({ severity: 'warn', summary: '校验失败', detail: err })
    return
  }
  const id = rawName.replace(/[/\\]/g, '_')
  const parent = vdirPendingParent.value === '/' ? '' : String(vdirPendingParent.value).replace(/\/$/, '')
  const path = parent ? parent + '/' + id : '/' + id
  const vfs = virtualFileSystems.value[vdirPendingVfs.value]
  if (!vfs.virtual_dirs) {
    vfs.virtual_dirs = [{ path: '/', id: '', name: '/', access_code: null }]
  }
  const siblings = vfs.virtual_dirs.filter((vd) => {
    const p = normalizePath(vd.path)
    const pp = p === '/' ? '' : p.replace(/\/$/, '').replace(/\/[^/]+$/, '')
    return (parent || '') === pp
  })
  if (siblings.some((vd) => (vd.id || vd.path.split('/').pop()) === id)) {
    toast.add({ severity: 'warn', summary: '提示', detail: '同级已存在相同路径名' })
    return
  }
  vfs.virtual_dirs.push({
    path,
    id,
    name: vdirNewName.value.trim() || id,
    access_code: vdirNewAccess.value.trim() || null,
  })
  vdirModalVisible.value = false
  void saveConfigSilent()
}

/**
 * 挂载目录：先弹出系统文件夹选择器，再打开配置窗，保存后写入配置。
 */
async function addMountDirectory(vfsIndex: number, parentPath: string): Promise<void> {
  selectedTreePath.value = parentPath || '/'
  try {
    const res = await invoke<{ path: string; is_file: boolean } | null>('open_mount_folder_dialog')
    if (!res?.path) return
    openNewMountConfig(vfsIndex, parentPath || '/', { path: res.path, is_file: false })
  } catch (e) {
    toast.add({ severity: 'error', summary: '选择失败', detail: String(e) })
  }
}

/**
 * 挂载文件：先弹出系统文件选择器，再打开配置窗，保存后写入配置。
 */
async function addMountFile(vfsIndex: number, parentPath: string): Promise<void> {
  selectedTreePath.value = parentPath || '/'
  try {
    const res = await invoke<{ path: string; is_file: boolean } | null>('open_mount_file_dialog')
    if (!res?.path) return
    openNewMountConfig(vfsIndex, parentPath || '/', { path: res.path, is_file: true })
  } catch (e) {
    toast.add({ severity: 'error', summary: '选择失败', detail: String(e) })
  }
}

/**
 * 新建挂载：选择器返回后打开配置弹窗（尚未写入 `mounts`）。
 */
function openNewMountConfig(
  vfsIndex: number,
  parentPath: string,
  pick: { path: string; is_file: boolean },
): void {
  const baseName = pick.path.replace(/^.*[/\\]/, '') || 'mount'
  nodeConfigMode.value = 'new-mount'
  nodeConfigVfsIndex.value = vfsIndex
  nodeConfigMountIndex.value = -1
  vdirConfigPath.value = ''
  pendingNewMount.value = { parentPath, pick: { path: pick.path, is_file: !!pick.is_file } }
  ncId.value = baseName.replace(/[/\\]/g, '_')
  ncName.value = ''
  ncAccess.value = ''
  ncExpires.value = null
  ncRealPathDisplay.value = pick.path
  nodeConfigVisible.value = true
}

/** 将新建挂载写入配置（含路径覆盖确认） */
async function saveNewMount(): Promise<void> {
  const vi = nodeConfigVfsIndex.value
  const pend = pendingNewMount.value
  if (vi < 0 || !pend) return
  const vfs = virtualFileSystems.value[vi]
  if (!vfs) return

  const idRaw = ncId.value.trim()
  const err = validatePathNameForInput(idRaw)
  if (err) {
    toast.add({ severity: 'warn', summary: '校验失败', detail: err })
    return
  }
  const id = idRaw.replace(/[/\\]/g, '_')
  const parentSeg = pend.parentPath === '/' ? '' : String(pend.parentPath).replace(/\/$/, '')
  const virtualPath = parentSeg ? `${parentSeg}/${id}` : `/${id}`

  const overlap = checkMountOverlap(virtualPath, vfs.mounts, -1)
  if (overlap) {
    confirm.require({
      message: `路径 "${virtualPath}" 与 "${overlap.virtual_path}" 存在覆盖，是否继续？`,
      header: '路径覆盖确认',
      accept: () => void commitNewMountRow(vi, virtualPath),
    })
    return
  }
  await commitNewMountRow(vi, virtualPath)
}

/** 真正 push 挂载行并持久化 */
async function commitNewMountRow(vi: number, virtualPath: string): Promise<void> {
  const vfs = virtualFileSystems.value[vi]
  const pend = pendingNewMount.value
  if (!vfs || !pend) return
  vfs.mounts.push({
    virtual_path: virtualPath,
    real_path: pend.pick.path,
    real_is_file: !!pend.pick.is_file,
    name: ncName.value.trim() || null,
    enabled: true,
    access_code: ncAccess.value.trim() || null,
    expires_at: ncExpires.value ? ncExpires.value.toISOString().slice(0, 19) + 'Z' : null,
    permissions: defaultPerms(),
  })
  nodeConfigVisible.value = false
  pendingNewMount.value = null
  nodeConfigVfsIndex.value = -1
  nodeConfigMountIndex.value = -1
  nodeConfigMode.value = 'mount'
  await saveConfigSilent()
}

function openNodeConfigModal(vfsIndex: number, mountIndex: number): void {
  pendingNewMount.value = null
  nodeConfigMode.value = 'mount'
  nodeConfigVfsIndex.value = vfsIndex
  nodeConfigMountIndex.value = mountIndex
  vdirConfigPath.value = ''
  const vfs = virtualFileSystems.value[vfsIndex]
  const mount = vfs?.mounts?.[mountIndex]
  if (!mount) return
  const pathNorm = normalizePath(mount.virtual_path).replace(/\/$/, '') || '/'
  const segments = pathNorm === '/' ? [] : pathNorm.slice(1).split('/')
  const idSeg = segments.pop() || ''
  ncId.value = idSeg
  ncName.value = mount.name || ''
  ncAccess.value = mount.access_code || ''
  ncExpires.value = mount.expires_at ? new Date(mount.expires_at) : null
  ncRealPathDisplay.value = mount.real_path || ''
  nodeConfigVisible.value = true
}

function openVirtualDirConfigModal(vfsIndex: number, path: string): void {
  pendingNewMount.value = null
  nodeConfigMode.value = 'vdir'
  nodeConfigVfsIndex.value = vfsIndex
  nodeConfigMountIndex.value = -1
  vdirConfigPath.value = normalizePath(path).replace(/\/$/, '') || '/'
  const vfs = virtualFileSystems.value[vfsIndex]
  const vdir = (vfs.virtual_dirs || []).find((vd) => {
    const p = normalizePath(vd.path).replace(/\/$/, '') || '/'
    return p === vdirConfigPath.value
  })
  if (!vdir) return
  const segs = vdirConfigPath.value === '/' ? [] : vdirConfigPath.value.slice(1).split('/')
  const id = segs.pop() || ''
  ncId.value = vdir.id || id
  ncName.value = vdir.name || id
  ncAccess.value = vdir.access_code || ''
  ncExpires.value = null
  ncRealPathDisplay.value = ''
  nodeConfigVisible.value = true
}

async function onNodeConfigDialogShow(): Promise<void> {
  await nextTick()
  ;(document.getElementById('nc-path-name') as HTMLInputElement | null)?.focus()
}

async function browseMountRealPath(): Promise<void> {
  const vi = nodeConfigVfsIndex.value
  if (vi < 0) return

  if (nodeConfigMode.value === 'new-mount') {
    const pend = pendingNewMount.value
    if (!pend) return
    const cmd = pend.pick.is_file ? 'open_mount_file_dialog' : 'open_mount_folder_dialog'
    try {
      const res = await invoke<{ path: string; is_file: boolean } | null>(cmd)
      if (!res?.path) return
      pendingNewMount.value = {
        parentPath: pend.parentPath,
        pick: { path: res.path, is_file: !!res.is_file },
      }
      ncRealPathDisplay.value = res.path
      const base = res.path.replace(/^.*[/\\]/, '') || 'mount'
      if (!ncId.value.trim()) ncId.value = base.replace(/[/\\]/g, '_')
    } catch (e) {
      toast.add({ severity: 'error', summary: '选择失败', detail: String(e) })
    }
    return
  }

  const mi = nodeConfigMountIndex.value
  if (mi < 0) return
  try {
    const m = virtualFileSystems.value[vi].mounts[mi]
    const cmd = m.real_is_file ? 'open_mount_file_dialog' : 'open_mount_folder_dialog'
    const res = await invoke<{ path: string; is_file: boolean } | null>(cmd)
    if (!res?.path) return
    m.real_path = res.path
    m.real_is_file = !!res.is_file
    ncRealPathDisplay.value = res.path
    await saveConfigSilent()
  } catch (e) {
    toast.add({ severity: 'error', summary: '选择失败', detail: String(e) })
  }
}

async function saveNodeConfig(): Promise<void> {
  const vi = nodeConfigVfsIndex.value
  const mi = nodeConfigMountIndex.value
  if (vi < 0 || mi < 0) return
  const vfs = virtualFileSystems.value[vi]
  const mount = vfs?.mounts?.[mi]
  if (!mount) return

  const idVal = ncId.value.trim()
  const nameVal = ncName.value.trim()
  const err = validatePathNameForInput(idVal)
  if (err) {
    toast.add({ severity: 'warn', summary: '校验失败', detail: err })
    return
  }
  const currentLast =
    normalizePath(mount.virtual_path)
      .split('/')
      .filter(Boolean)
      .pop() || 'm'
  const id = idVal || nameVal || currentLast

  const segments = normalizePath(mount.virtual_path).split('/').filter(Boolean)
  segments.pop()
  const parentPath = segments.length ? '/' + segments.join('/') : '/'
  const newPath = parentPath === '/' ? '/' + id : parentPath + '/' + id

  mount.virtual_path = newPath
  mount.name = nameVal || null
  mount.access_code = ncAccess.value.trim() || null
  mount.expires_at = ncExpires.value ? ncExpires.value.toISOString().slice(0, 19) + 'Z' : null

  nodeConfigVisible.value = false
  await saveConfigSilent()
}

async function saveVirtualDirConfig(): Promise<void> {
  const vi = nodeConfigVfsIndex.value
  const pathKey = vdirConfigPath.value
  if (vi < 0 || !pathKey) return
  const vfs = virtualFileSystems.value[vi]
  const vdirIndex = (vfs.virtual_dirs || []).findIndex((vd) => {
    const p = normalizePath(vd.path).replace(/\/$/, '') || '/'
    return p === pathKey
  })
  if (vdirIndex < 0) return

  const idVal = ncId.value.trim()
  const nameVal = ncName.value.trim()
  const err = validatePathNameForInput(idVal)
  if (err) {
    toast.add({ severity: 'warn', summary: '校验失败', detail: err })
    return
  }
  const segs = pathKey === '/' ? [] : pathKey.slice(1).split('/')
  const oldId = segs.pop() || ''
  const id = (idVal || nameVal || oldId).replace(/[/\\]/g, '_')
  const parentPath = segs.length ? '/' + segs.join('/') : '/'
  const newPath = parentPath === '/' ? '/' + id : parentPath + '/' + id

  if (newPath !== pathKey) {
    const siblings = (vfs.virtual_dirs || []).filter((vd) => {
      const p = normalizePath(vd.path)
      const pp = p === '/' ? '' : p.replace(/\/$/, '').replace(/\/[^/]+$/, '')
      return (parentPath === '/' ? '' : parentPath.replace(/\/$/, '')) === pp
    })
    if (siblings.some((vd) => (vd.id || vd.path.split('/').pop()) === id)) {
      toast.add({ severity: 'warn', summary: '验证失败', detail: '同级已存在相同路径名' })
      return
    }
    const oldPrefix = pathKey === '/' ? '/' : pathKey + '/'
    vfs.virtual_dirs = (vfs.virtual_dirs || []).map((vd) => {
      const p = normalizePath(vd.path).replace(/\/$/, '') || '/'
      if (p === pathKey) {
        return {
          ...vd,
          path: newPath,
          id,
          name: nameVal || id,
          access_code: ncAccess.value.trim() || null,
        }
      }
      if (p.startsWith(oldPrefix)) {
        const rest = p.slice(oldPrefix.length)
        return { ...vd, path: (newPath === '/' ? '' : newPath) + '/' + rest }
      }
      return vd
    })
    vdirConfigPath.value = newPath
  } else {
    const cur = vfs.virtual_dirs[vdirIndex]
    vfs.virtual_dirs[vdirIndex] = {
      ...cur,
      name: nameVal || id,
      access_code: ncAccess.value.trim() || null,
    }
  }

  nodeConfigVisible.value = false
  await saveConfigSilent()
}

function closeNodeConfig(): void {
  nodeConfigVisible.value = false
  nodeConfigVfsIndex.value = -1
  nodeConfigMountIndex.value = -1
  nodeConfigMode.value = 'mount'
  vdirConfigPath.value = ''
  pendingNewMount.value = null
}

function confirmNodeConfig(): void {
  if (nodeConfigMode.value === 'new-mount') void saveNewMount()
  else if (nodeConfigMode.value === 'vdir') void saveVirtualDirConfig()
  else void saveNodeConfig()
}

function openPermsModal(vfsIndex: number, mountIndex: number): void {
  permsEditVfsIndex.value = vfsIndex
  permsEditMountIndex.value = mountIndex
  const mount = virtualFileSystems.value[vfsIndex]?.mounts?.[mountIndex]
  permsEditIsFile.value = !!mount?.real_is_file
  const p = mount?.permissions || defaultPerms()
  permsForm.value = { ...defaultPerms(), ...p }

  const up = partitionExtsForTree(p.upload_allowed_ext)
  uploadWhitelistTreeKeys.value = extListToTreeKeys(up.presetInTree)

  const down = partitionExtsForTree(p.download_allowed_ext)
  downloadWhitelistTreeKeys.value = extListToTreeKeys(down.presetInTree)

  const prev = partitionExtsForTree(p.preview_extensions)
  previewExtTreeKeys.value = extListToTreeKeys(prev.presetInTree)

  permsVisible.value = true
}

async function onPermsDialogShow(): Promise<void> {
  await nextTick()
  const first = document.querySelector(
    '.manager-dialog .p-dialog-content input[type="checkbox"]',
  ) as HTMLInputElement | null
  first?.focus()
}

async function savePermsFromModal(): Promise<void> {
  const vi = permsEditVfsIndex.value
  const mi = permsEditMountIndex.value
  if (vi < 0 || mi < 0) return
  const mount = virtualFileSystems.value[vi]?.mounts?.[mi]
  if (!mount) return
  const f = permsForm.value
  const isFile = !!mount.real_is_file

  const uploadMerged = treeKeysToExtList(uploadWhitelistTreeKeys.value)
  const downloadMerged = treeKeysToExtList(downloadWhitelistTreeKeys.value)
  const previewMerged = treeKeysToExtList(previewExtTreeKeys.value)

  if (isFile) {
    mount.permissions = {
      download: f.download,
      dir_download: false,
      preview: f.preview,
      upload: false,
      dir_upload: false,
      delete: false,
      rename: false,
      move: false,
      upload_max_file_mb: null,
      upload_allowed_ext: null,
      upload_denied_ext: null,
      download_allowed_ext: null,
      download_denied_ext: null,
      dir_download_max_files: null,
      dir_download_max_size_mb: null,
      preview_extensions: null,
    }
  } else {
    mount.permissions = {
      download: f.download,
      dir_download: f.dir_download,
      preview: f.preview,
      upload: f.upload,
      dir_upload: f.dir_upload,
      delete: f.delete,
      rename: f.rename,
      move: f.move,
      upload_max_file_mb: f.upload_max_file_mb,
      upload_allowed_ext: uploadMerged.length ? uploadMerged : null,
      upload_denied_ext: null,
      download_allowed_ext: downloadMerged.length ? downloadMerged : null,
      download_denied_ext: null,
      dir_download_max_files: f.dir_download_max_files,
      dir_download_max_size_mb: f.dir_download_max_size_mb,
      preview_extensions: previewMerged.length ? previewMerged : null,
    }
  }
  permsVisible.value = false
  await saveConfigSilent()
}

/** 从 TreeSelect 与自定义框汇总后保存权限 */
async function applyPermsFromWidgetsAndSave(): Promise<void> {
  await savePermsFromModal()
}

function clearExpiredMounts(): void {
  const vi = currentEditingVfsIndex.value
  if (vi < 0) return
  const vfs = virtualFileSystems.value[vi]
  if (!vfs?.mounts) return
  const now = new Date()
  const before = vfs.mounts.length
  vfs.mounts = vfs.mounts.filter((m) => {
    if (!m.expires_at) return true
    return new Date(m.expires_at) >= now
  })
  const removed = before - vfs.mounts.length
  if (removed > 0) {
    void saveConfigSilent()
    toast.add({ severity: 'success', summary: '已移除', detail: `已移除 ${removed} 个到期挂载点` })
  } else {
    toast.add({ severity: 'info', summary: '无到期挂载点', detail: '' })
  }
}

async function removeTreeNode(path: string): Promise<void> {
  const vi = currentEditingVfsIndex.value
  if (vi < 0 || path === '/') return
  const vfs = virtualFileSystems.value[vi]
  const mounts = vfs.mounts || []
  const pathPrefix = path === '/' ? '/' : path + '/'
  const toRemoveMounts = mounts
    .map((m, i) => {
      const p = normalizePath(m.virtual_path).replace(/\/$/, '') || '/'
      return { i, p, match: p === path || p.startsWith(pathPrefix) }
    })
    .filter((x) => x.match)
    .sort((a, b) => b.i - a.i)
  const toRemoveVdirs = (vfs.virtual_dirs || [])
    .filter((vd) => normalizePath(vd.path) !== '/')
    .map((vd) => {
      const p = normalizePath(vd.path).replace(/\/$/, '') || '/'
      return { vd, match: p === path || p.startsWith(pathPrefix) }
    })
    .filter((x) => x.match)
  const total = toRemoveMounts.length + toRemoveVdirs.length
  if (total === 0) return
  const msg = total === 1 ? '确定删除此项？' : `确定删除此节点及其下 ${total} 项？`
  confirm.require({
    header: '确认删除',
    message: msg,
    icon: 'pi pi-exclamation-triangle',
    acceptLabel: '删除',
    rejectLabel: '取消',
    acceptClass: 'p-button-danger',
    accept: async () => {
      toRemoveMounts.forEach(({ i }) => vfs.mounts.splice(i, 1))
      vfs.virtual_dirs = (vfs.virtual_dirs || []).filter((vd) => {
        const p = normalizePath(vd.path).replace(/\/$/, '') || '/'
        return p !== path && !p.startsWith(pathPrefix)
      })
      if (!vfs.virtual_dirs.some((vd) => vd.path === '/')) {
        vfs.virtual_dirs.unshift({ path: '/', id: '', name: '/', access_code: null })
      }
      await saveConfigSilent()
    },
  })
}

/** 启动 HTTP 服务（运行中则直接忽略，避免重复请求） */
async function startService(): Promise<void> {
  if (serviceActionBusy.value || statusRunning.value) return
  serviceActionBusy.value = true
  try {
    const addr = await invoke<string>('start_server')
    toast.add({ severity: 'success', summary: '服务已启动', detail: addr })
    await refreshStatus()
  } catch (e) {
    toast.add({ severity: 'error', summary: '操作失败', detail: String(e) })
  } finally {
    serviceActionBusy.value = false
  }
}

/** 触发优雅关闭并轮询直到状态回落，保证端口释放后可再次启动 */
async function stopService(): Promise<void> {
  if (serviceActionBusy.value || !statusRunning.value) return
  serviceActionBusy.value = true
  try {
    await invoke('stop_server')
    toast.add({ severity: 'info', summary: '正在停止服务', detail: '' })
    await pollUntilServerStopped()
  } catch (e) {
    toast.add({ severity: 'error', summary: '操作失败', detail: String(e) })
  } finally {
    serviceActionBusy.value = false
  }
}

async function copyShareUrl(): Promise<void> {
  if (!shareUrl.value) {
    toast.add({ severity: 'warn', summary: '暂无分享链接', detail: '' })
    return
  }
  try {
    await navigator.clipboard.writeText(shareUrl.value)
    toast.add({ severity: 'success', summary: '已复制到剪贴板', detail: '' })
  } catch (e) {
    toast.add({ severity: 'error', summary: '复制失败', detail: String(e) })
  }
}

async function openShareUrl(): Promise<void> {
  if (!shareUrl.value) {
    toast.add({ severity: 'warn', summary: '暂无分享链接', detail: '' })
    return
  }
  try {
    await open(shareUrl.value)
  } catch (e) {
    toast.add({ severity: 'error', summary: '打开失败', detail: String(e) })
  }
}

async function clearZipCache(): Promise<void> {
  try {
    await invoke('clear_zip_cache')
    toast.add({ severity: 'success', summary: '缓存已清除', detail: '' })
  } catch (e) {
    toast.add({ severity: 'error', summary: '清除失败', detail: String(e) })
  }
}

let indexBuildTimer: ReturnType<typeof setTimeout> | null = null

function scheduleIndexBuild(): void {
  if (indexBuildTimer) clearTimeout(indexBuildTimer)
  indexBuildTimer = setTimeout(() => {
    indexBuildTimer = null
    void invoke('build_index').catch((e) => console.warn('索引构建失败:', e))
  }, 2000)
}

function cancelIndexBuild(): void {
  if (indexBuildTimer) {
    clearTimeout(indexBuildTimer)
    indexBuildTimer = null
  }
}

function onVisibilityChange(): void {
  if (document.visibilityState === 'hidden') {
    scheduleIndexBuild()
  } else {
    cancelIndexBuild()
  }
}

onMounted(() => {
  void loadConfig()
  void refreshStatus()
  document.addEventListener('visibilitychange', onVisibilityChange)
})

onUnmounted(() => {
  document.removeEventListener('visibilitychange', onVisibilityChange)
  cancelIndexBuild()
})

/** 主界面当前选中 VFS 的 TreeTable 根列表（单根「/」） */
const mainVfsTableNodes = computed(() => {
  if (virtualFileSystems.value.length === 0) return []
  const raw = parseInt(mainVfsTabStr.value, 10)
  const i = Math.min(Math.max(0, Number.isNaN(raw) ? 0 : raw), virtualFileSystems.value.length - 1)
  const vfs = virtualFileSystems.value[i]
  return buildMainVfsTreeTableRoots(vfs)
})

/** VFS 列表增删后，避免当前选中标签下标越界 */
watch(
  () => virtualFileSystems.value.length,
  (len) => {
    if (len === 0) return
    const cur = parseInt(mainVfsTabStr.value, 10)
    const safe = Number.isNaN(cur) ? 0 : cur
    if (safe < 0 || safe >= len) {
      mainVfsTabStr.value = String(Math.min(Math.max(0, safe), len - 1))
    }
  },
)

/** 切换 VFS 标签：按当前树重置默认展开 */
watch(mainVfsTabStr, () => {
  mainVfsExpandedKeys.value = expandedKeysForMainVfsTable(mainVfsTableNodes.value)
})

/**
 * 配置加载或挂载变更后同步展开键（首屏 loadConfig 完成时也会触发）。
 */
watch(
  mainVfsTableNodes,
  (nodes) => {
    mainVfsExpandedKeys.value = expandedKeysForMainVfsTable(nodes)
  },
  { flush: 'post' },
)

/**
 * 设置页 VFS 表格双击进入详情：优先按 id 解析行下标，避免排序/索引与数据源不一致。
 */
function onVfsRowDblClick(e: { data: VirtualFileSystem; index: number }): void {
  const byId = virtualFileSystems.value.findIndex((v) => v.id === e.data.id)
  const i = byId >= 0 ? byId : e.index
  if (i >= 0 && i < virtualFileSystems.value.length) {
    openVfsDetail(i)
  }
}

/** 详情页 TreeTable 数据源（单根，与主界面结构一致并带 mount 下标） */
const detailVfsTableRoots = computed(() => {
  if (currentEditingVfsIndex.value < 0) return []
  const vfs = virtualFileSystems.value[currentEditingVfsIndex.value]
  if (!vfs) return []
  return buildVfsDetailTreeTableRoots(vfs)
})

watch(
  [detailVfsTableRoots, currentEditingVfsIndex],
  () => {
    detailVfsExpandedKeys.value = expandedKeysForMainVfsTable(detailVfsTableRoots.value)
  },
  { flush: 'post' },
)

/** 行样式：根行无框感、过期淡化、选中描边 */
function detailRowClass(node: PrimeTreeNode): Record<string, boolean> {
  const d = node.data as VfsDetailTreeRowData | undefined
  if (!d) return {}
  return {
    'vfs-detail-row--root': d.domainType === 'root',
    'vfs-detail-row--expired': d.expired,
    'vfs-detail-row--selected': !!d.path && selectedTreePath.value === d.path,
  }
}

/**
 * 按当前展开键深度优先列出「可见」行，与 TreeTable tbody 中 tr 顺序一致。
 * （PrimeVue TreeTable 不把 node-click 向外 emit，故用 DOM 行下标反查节点。）
 */
function flattenVisibleDetailRows(
  roots: PrimeTreeNode[],
  expandedKeys: Record<string, boolean>,
): PrimeTreeNode[] {
  const out: PrimeTreeNode[] = []
  function walk(n: PrimeTreeNode): void {
    out.push(n)
    const k = String(n.key ?? '')
    if (n.children?.length && expandedKeys[k]) {
      for (const c of n.children) walk(c)
    }
  }
  for (const r of roots) walk(r)
  return out
}

/** 从事件目标定位 tbody 行下标，解析为树节点 */
function detailRowNodeFromEventTarget(target: EventTarget | null): PrimeTreeNode | null {
  const el = target as HTMLElement | null
  if (!el) return null
  const tr = el.closest('tr')
  /** PrimeVue 4 tbody 带 data-pc-section，比 class 更稳定 */
  const tbody = tr?.closest('[data-pc-section="tbody"]')
  if (!tr || !tbody) return null
  const rows = [...tbody.querySelectorAll('tr')]
  const idx = rows.indexOf(tr as HTMLTableRowElement)
  if (idx < 0) return null
  const visible = flattenVisibleDetailRows(detailVfsTableRoots.value, detailVfsExpandedKeys.value)
  return visible[idx] ?? null
}

function onDetailTreeNativeClick(e: MouseEvent): void {
  const node = detailRowNodeFromEventTarget(e.target)
  const d = node?.data as VfsDetailTreeRowData | undefined
  if (d?.path) selectedTreePath.value = d.path
}

/** 非根节点双击等同于点击配置（齿轮） */
function onDetailTreeNativeDblClick(e: MouseEvent): void {
  /** 避免在操作按钮上双击误触打开配置 */
  if ((e.target as HTMLElement).closest('button, .p-button, .p-treetable-node-toggle-button')) return
  const node = detailRowNodeFromEventTarget(e.target)
  const d = node?.data as VfsDetailTreeRowData | undefined
  if (!d || d.domainType === 'root') return
  const vi = currentEditingVfsIndex.value
  if (vi < 0) return
  if (d.domainType === 'dir' || d.domainType === 'file') {
    const mi = d.mountIndex
    if (mi != null && mi >= 0) openNodeConfigModal(vi, mi)
  } else if (d.domainType === 'vdir') {
    openVirtualDirConfigModal(vi, d.path)
  }
}
</script>

<template>
  <div class="manager-container">
    <Toast />
    <ConfirmDialog class="vfs-confirm-dialog" />
    <!-- 主界面：顶栏 + 服务状态 + VFS 三块同一视觉容器，无中间大块留白 -->
    <div v-show="currentView === 'main'" class="manager-main-unified manager-panel">
      <Toolbar class="manager-header manager-main-unified__toolbar">
        <template #start>
          <div>
            <h1 style="margin: 0">Sharing 管理</h1>
            <p class="manager-subtitle">局域网文件共享</p>
          </div>
        </template>
        <template #end>
          <Button icon="pi pi-cog" text rounded aria-label="设置" @click="goSettings" />
        </template>
      </Toolbar>

      <div class="manager-main-unified__section service-status-panel">
        <h2 class="manager-main-unified__section-title">服务状态</h2>
        <div class="service-status-shell">
          <div class="service-status-top">
            <div class="service-status-top__intro">
              <Tag
                :severity="statusRunning ? 'success' : 'secondary'"
                :value="statusText"
              />
            </div>
            <div class="service-status-toolbar">
              <Button
                icon="pi pi-play"
                label="启动服务"
                outlined
                severity="secondary"
                class="manager-toolbar-secondary-btn"
                :disabled="serviceActionBusy || statusRunning"
                aria-label="启动服务"
                @click="startService"
              />
              <Button
                icon="pi pi-stop"
                label="关闭服务"
                outlined
                severity="secondary"
                class="manager-toolbar-secondary-btn"
                :disabled="serviceActionBusy || !statusRunning"
                aria-label="关闭服务"
                @click="stopService"
              />
              <Button
                icon="pi pi-refresh"
                label="刷新状态"
                outlined
                severity="secondary"
                class="manager-toolbar-secondary-btn"
                :disabled="serviceActionBusy"
                aria-label="刷新状态"
                @click="refreshStatus"
              />
              <Button
                icon="pi pi-trash"
                label="清除缓存"
                outlined
                severity="secondary"
                class="manager-toolbar-secondary-btn"
                :disabled="serviceActionBusy"
                aria-label="清除 ZIP 缓存"
                @click="clearZipCache"
              />
            </div>
          </div>

          <div class="service-status-metrics">
            <div class="service-status-metric">
              <span class="service-status-metric__label">监听地址</span>
              <span
                class="service-status-metric__value service-status-metric__value--mono"
                >{{ listenAddress }}</span
              >
            </div>
            <div class="service-status-metric service-status-metric--grow">
              <span class="service-status-metric__label">访问地址</span>
              <div class="service-status-metric__row">
                <span
                  class="service-status-metric__value service-status-metric__value--mono service-status-metric__addr"
                  >{{ serverAddr }}</span
                >
                <span class="service-status-metric__actions">
                  <Button
                    icon="pi pi-copy"
                    rounded
                    text
                    severity="secondary"
                    class="service-status-icon-btn"
                    :disabled="!shareUrl"
                    aria-label="复制分享链接"
                    title="复制分享链接"
                    @click="copyShareUrl"
                  />
                  <Button
                    icon="pi pi-external-link"
                    rounded
                    text
                    severity="secondary"
                    class="service-status-icon-btn"
                    :disabled="!shareUrl"
                    aria-label="在浏览器中打开分享页"
                    title="在浏览器中打开分享页"
                    @click="openShareUrl"
                  />
                </span>
              </div>
            </div>
          </div>

          <div v-if="shareUrl" class="service-status-share">
            <span class="service-status-share__label">分享链接</span>
            <code class="service-status-share__code">{{ shareUrl }}</code>
          </div>
        </div>
      </div>

      <div class="manager-main-unified__section manager-main-unified__section--vfs">
        <h2 class="manager-main-unified__section-title">虚拟文件系统</h2>
        <p v-if="virtualFileSystems.length === 0" class="text-surface-500 m-0">
          暂无虚拟文件系统，请前往设置中添加。
        </p>
        <Tabs v-else v-model:value="mainVfsTabStr" scrollable class="main-vfs-tabs w-full">
          <TabList>
            <Tab
              v-for="(v, i) in virtualFileSystems"
              :key="v.id"
              :value="String(i)"
              class="white-space-nowrap"
            >
              <span class="flex align-items-center gap-2">
                <!-- 标签头图标：表示独立共享根实例 -->
                <i class="pi pi-database" aria-hidden="true" />
                <span>{{ v.name || '未命名' }}</span>
              </span>
            </Tab>
          </TabList>
          <TabPanels class="main-vfs-tabpanels">
            <TabPanel v-for="(v, i) in virtualFileSystems" :key="'panel-' + v.id" :value="String(i)">
              <template v-if="mainVfsTabStr === String(i)">
                <!-- 列宽在 Column 上直接指定；table-layout:fixed 避免权限列被表格算法撑出大块留白 -->
                <TreeTable
                  v-if="mainVfsTableNodes.length"
                  :value="mainVfsTableNodes"
                  v-model:expanded-keys="mainVfsExpandedKeys"
                  class="main-vfs-treetable w-full"
                  table-style="width: 100%; table-layout: fixed"
                >
                  <Column header="名称" expander style="width: 35%">
                    <template #body="{ node }">
                      <span
                        class="main-vfs-name-cell"
                        :class="{ 'main-vfs-name-cell--expired': node.data?.expired }"
                      >
                        <Tag
                          v-if="node.data?.domainType === 'root'"
                          value="根"
                          severity="info"
                        />
                        <Tag
                          v-else-if="node.data?.domainType === 'vdir'"
                          value="虚拟"
                          severity="secondary"
                        />
                        <Tag
                          v-else-if="node.data?.domainType === 'dir'"
                          value="目录"
                          severity="success"
                        />
                        <Tag
                          v-else-if="node.data?.domainType === 'file'"
                          value="文件"
                          severity="warn"
                        />
                        <span class="main-vfs-name-cell__text" :title="String(node.label ?? '')">{{
                          node.label
                        }}</span>
                        <i
                          v-if="node.data?.accessCode"
                          class="pi pi-lock main-vfs-lock"
                          title="需要访问码"
                        />
                      </span>
                    </template>
                  </Column>
                  <Column header="映射" style="width: calc(65% - 9.5rem)">
                    <template #body="{ node }">
                      <span
                        v-if="node.data?.domainType === 'dir' || node.data?.domainType === 'file'"
                        class="main-vfs-map-cell"
                        :title="node.data?.realPath || ''"
                        >{{ node.data.realPath || '—' }}</span
                      >
                    </template>
                  </Column>
                  <Column
                    header="权限"
                    style="width: 9.5rem; min-width: 9.5rem; max-width: 9.5rem"
                  >
                    <template #body="{ node }">
                      <MainVfsPermissionIcons
                        v-if="node.data?.permissions"
                        :permissions="node.data.permissions"
                      />
                    </template>
                  </Column>
                </TreeTable>
                <p
                  v-if="mainVfsTableNodes[0] && !(mainVfsTableNodes[0].children?.length)"
                  class="text-surface-500 text-sm m-0 mt-2"
                >
                  该 VFS 暂无挂载，请前往设置中添加。
                </p>
              </template>
            </TabPanel>
          </TabPanels>
        </Tabs>
      </div>
    </div>

    <!-- 设置 -->
    <div v-show="currentView === 'settings'">
      <!-- 单行顶栏：圆形返回 + 标题，避免竖排挤压 -->
      <header class="manager-page-header" aria-label="设置页顶栏">
        <Button
          icon="pi pi-arrow-left"
          rounded
          outlined
          severity="secondary"
          class="manager-page-header__back"
          aria-label="返回"
          @click="backFromSettings"
        />
        <div class="manager-page-header__text">
          <h1 class="manager-page-header__title">设置</h1>
        </div>
      </header>

      <div class="settings-layout">
        <div class="settings-nav-wrap">
          <Listbox
            :model-value="settingsPanel"
            :options="settingsNavOptions"
            option-label="label"
            option-value="value"
            class="settings-nav-listbox w-full"
            list-style="max-height: none"
            :pt="{
              list: { class: 'settings-nav-listbox__list' },
            }"
            aria-label="设置分类"
            @update:model-value="(v) => switchSettingsPanel(v as SettingsPanelId)"
          >
            <template #option="{ option }">
              <span class="flex align-items-center gap-2">
                <i :class="option.icon" aria-hidden="true" />
                <span>{{ option.label }}</span>
              </span>
            </template>
          </Listbox>
        </div>

        <div>
          <Card v-show="settingsPanel === 'service'">
            <template #title>服务配置</template>
            <template #content>
              <!-- 监听与端口：InputGroup + FloatLabel（variant=on），窄屏自动换行 -->
              <div class="service-config-row flex flex-wrap align-items-end gap-3">
                <InputGroup class="flex-1" style="min-width: 14rem">
                  <InputGroupAddon><i class="pi pi-server" aria-hidden="true" /></InputGroupAddon>
                  <FloatLabel variant="on">
                    <Select
                      id="settings-listen-host"
                      v-model="serverHost"
                      :options="listenHostOptions"
                      option-label="label"
                      option-value="value"
                      option-disabled="disabled"
                      class="w-full"
                      @update:model-value="onServerListenHostChange"
                    />
                    <label for="settings-listen-host">监听地址</label>
                  </FloatLabel>
                </InputGroup>
                <InputGroup class="service-config-port" style="min-width: 10rem">
                  <InputGroupAddon><i class="pi pi-hashtag" aria-hidden="true" /></InputGroupAddon>
                  <FloatLabel variant="on">
                    <InputNumber
                      id="settings-server-port"
                      v-model="serverPort"
                      input-class="w-full"
                      class="w-full"
                      :min="1"
                      :max="65535"
                      :use-grouping="false"
                      @blur="saveConfigSilent"
                    />
                    <label for="settings-server-port">端口</label>
                  </FloatLabel>
                </InputGroup>
              </div>
            </template>
          </Card>

          <Card v-show="settingsPanel === 'vfs'">
            <template #title>
              <div class="flex align-items-center justify-content-between gap-2 flex-wrap">
                <span>虚拟文件系统</span>
                <Button label="创建" icon="pi pi-plus" size="small" @click="addVfs" />
              </div>
            </template>
            <template #content>
              <p class="text-surface-600 text-sm mb-3">
                双击列表项或点击齿轮进入管理，每个 VFS 对应一个共享根（如 v:0、v:1）
              </p>
              <DataTable
                :value="virtualFileSystems"
                data-key="id"
                class="settings-vfs-datatable w-full"
                striped-rows
                show-gridlines
                row-hover
                :row-class="() => 'settings-vfs-datatable__row'"
                @row-dblclick="onVfsRowDblClick"
              >
                <Column field="name" header="名称" />
                <Column header="映射数">
                  <template #body="{ data }">
                    {{ data.mounts?.length ?? 0 }}
                  </template>
                </Column>
                <Column style="width: 8rem">
                  <template #body="{ index }">
                    <Button
                      icon="pi pi-cog"
                      text
                      rounded
                      aria-label="管理"
                      @click="openVfsDetail(index)"
                    />
                    <Button
                      icon="pi pi-trash"
                      text
                      rounded
                      severity="danger"
                      aria-label="删除"
                      @click="removeVfs(index)"
                    />
                  </template>
                </Column>
              </DataTable>
            </template>
          </Card>

          <Card v-show="settingsPanel === 'cache'">
            <template #title>缓存</template>
            <template #content>
              <p class="text-sm text-surface-600">
                目录打包下载时，总大小 &lt; 1GB 的 ZIP 会暂存于本地缓存目录。清除后不影响已有文件。
              </p>
              <Button
                icon="pi pi-trash"
                label="清除缓存"
                outlined
                severity="secondary"
                class="mt-3 manager-toolbar-secondary-btn"
                aria-label="清除 ZIP 缓存"
                @click="clearZipCache"
              />
            </template>
          </Card>
        </div>
      </div>
    </div>

    <!-- VFS 详情：顶栏 + TreeTable（名称 / 映射 / 操作，无表头） -->
    <div v-show="currentView === 'vfsDetail'">
      <template v-if="treeForDetail">
        <div class="vfs-detail-layout">
          <header class="manager-page-header vfs-detail-page-header" aria-label="虚拟文件系统详情顶栏">
            <Button
              icon="pi pi-arrow-left"
              rounded
              outlined
              severity="secondary"
              class="manager-page-header__back"
              aria-label="返回"
              @click="closeVfsDetail"
            />
            <div class="vfs-detail-header-main">
              <div class="vfs-detail-name-inline">
                <span v-if="!vfsDetailNameEditing" class="vfs-detail-name-text">{{ vfsDetailNameModel || '未命名' }}</span>
                <InputText
                  v-else
                  id="vfs-detail-display-name"
                  v-model="vfsDetailNameModel"
                  class="vfs-detail-name-editor"
                  @keydown.enter="saveVfsDetailNameEdit"
                />
                <Button
                  v-if="!vfsDetailNameEditing"
                  icon="pi pi-pencil"
                  text
                  class="vfs-detail-compact-btn"
                  aria-label="修改名称"
                  title="修改名称"
                  @click="startEditVfsDetailName"
                />
                <Button
                  v-else
                  icon="pi pi-check"
                  text
                  class="vfs-detail-compact-btn"
                  aria-label="保存名称"
                  title="保存名称"
                  @click="saveVfsDetailNameEdit"
                />
              </div>
              <Button
                icon="pi pi-trash"
                label="清理无效挂载点"
                severity="danger"
                class="vfs-detail-compact-btn vfs-detail-wide-action-btn"
                @click="clearExpiredMounts"
              />
            </div>
          </header>

          <Card class="vfs-detail-tree-card vfs-detail-tree-main">
            <template #title>文件树</template>
            <template #content>
            <div class="vfs-detail-treetable-wrap" @click="onDetailTreeNativeClick" @dblclick="onDetailTreeNativeDblClick">
            <TreeTable
              :value="detailVfsTableRoots"
              v-model:expanded-keys="detailVfsExpandedKeys"
              :show-headers="false"
              :row-class="detailRowClass"
              class="vfs-detail-treetable w-full"
            >
              <Column class="vfs-detail-col-name" expander>
                <template #body="{ node }">
                  <span
                    class="vfs-detail-name-cell"
                    :class="{ 'vfs-detail-name-cell--expired': node.data?.expired }"
                  >
                    <Tag v-if="node.data?.domainType === 'root'" value="根目录" severity="info" />
                    <Tag
                      v-else-if="node.data?.domainType === 'vdir'"
                      value="虚拟目录"
                      severity="secondary"
                    />
                    <Tag
                      v-else-if="node.data?.domainType === 'dir'"
                      value="目录映射"
                      severity="success"
                    />
                    <Tag
                      v-else-if="node.data?.domainType === 'file'"
                      value="文件映射"
                      severity="warn"
                    />
                    <span class="vfs-detail-name-cell__text">{{
                      node.data?.domainType === 'root' ? '' : node.label
                    }}</span>
                    <i
                      v-if="node.data?.accessCode"
                      class="pi pi-lock vfs-detail-lock"
                      title="需要访问码"
                      aria-hidden="true"
                    />
                  </span>
                </template>
              </Column>
              <Column class="vfs-detail-col-map">
                <template #body="{ node }">
                  <span
                    v-if="node.data?.domainType === 'dir' || node.data?.domainType === 'file'"
                    v-tooltip.top="{
                      value: node.data?.realPath || '',
                      pt: { text: { class: 'vfs-map-tooltip-text' } },
                    }"
                    class="vfs-detail-map-path"
                  >
                    {{ node.data?.realPath || '—' }}
                  </span>
                </template>
              </Column>
              <Column class="vfs-detail-col-actions text-right">
                <template #body="{ node }">
                  <span class="vfs-detail-actions flex justify-content-end" @click.stop>
                    <template
                      v-if="
                        node.data?.domainType === 'root' ||
                        node.data?.domainType === 'vdir' ||
                        node.data?.domainType === 'dir'
                      "
                    >
                      <Button
                        icon="pi pi-folder-plus"
                        text
                        class="vfs-detail-compact-btn"
                        title="子目录"
                        aria-label="子目录"
                        @click="openVirtualDirModal(currentEditingVfsIndex, node.data.path)"
                      />
                      <Button
                        icon="pi pi-folder"
                        text
                        class="vfs-detail-compact-btn"
                        title="挂载目录"
                        aria-label="挂载目录"
                        @click="addMountDirectory(currentEditingVfsIndex, node.data.path)"
                      />
                      <Button
                        icon="pi pi-file"
                        text
                        class="vfs-detail-compact-btn"
                        title="挂载文件"
                        aria-label="挂载文件"
                        @click="addMountFile(currentEditingVfsIndex, node.data.path)"
                      />
                    </template>
                    <Button
                      v-if="node.data?.mountIndex != null && node.data.mountIndex >= 0"
                      text
                      class="vfs-detail-compact-btn"
                      title="权限"
                      aria-label="权限"
                      @click="openPermsModal(currentEditingVfsIndex, node.data.mountIndex)"
                    >
                      <template #icon>
                        <i class="pi pi-shield" aria-hidden="true" />
                      </template>
                    </Button>
                    <Button
                      v-if="node.data?.mountIndex != null && node.data.mountIndex >= 0"
                      icon="pi pi-cog"
                      text
                      class="vfs-detail-compact-btn"
                      title="配置"
                      aria-label="配置"
                      @click="openNodeConfigModal(currentEditingVfsIndex, node.data.mountIndex)"
                    />
                    <Button
                      v-else-if="node.data?.domainType === 'vdir'"
                      icon="pi pi-cog"
                      text
                      class="vfs-detail-compact-btn"
                      title="配置"
                      aria-label="配置"
                      @click="openVirtualDirConfigModal(currentEditingVfsIndex, node.data.path)"
                    />
                    <Button
                      v-if="node.data?.path && node.data.path !== '/'"
                      icon="pi pi-trash"
                      severity="danger"
                      text
                      class="vfs-detail-compact-btn"
                      title="删除"
                      aria-label="删除"
                      @click="removeTreeNode(node.data.path)"
                    />
                  </span>
                </template>
              </Column>
            </TreeTable>
            </div>
            </template>
          </Card>
        </div>
      </template>
    </div>

    <!-- 创建虚拟目录 -->
    <Dialog
      v-model:visible="vdirModalVisible"
      header="创建虚拟目录"
      modal
      class="manager-dialog"
      style="width: min(38rem, 96vw)"
      @show="onVdirDialogShow"
    >
      <div class="vfs-node-config-grid">
      <InputGroup class="w-full">
        <InputGroupAddon><i class="pi pi-folder" aria-hidden="true" /></InputGroupAddon>
        <FloatLabel variant="on">
          <InputText
            id="vdir-new-path-name"
            v-model="vdirNewId"
            class="w-full"
            @keydown.enter="addVirtualDirWithId"
          />
          <label for="vdir-new-path-name">路径名</label>
        </FloatLabel>
      </InputGroup>
      <InputGroup class="w-full">
        <InputGroupAddon><i class="pi pi-tag" aria-hidden="true" /></InputGroupAddon>
        <FloatLabel variant="on">
          <InputText id="vdir-new-name" v-model="vdirNewName" class="w-full" />
          <label for="vdir-new-name">名称</label>
        </FloatLabel>
      </InputGroup>
      <InputGroup class="w-full">
        <InputGroupAddon><i class="pi pi-lock" aria-hidden="true" /></InputGroupAddon>
        <FloatLabel variant="on">
          <InputText id="vdir-new-access" v-model="vdirNewAccess" class="w-full" />
          <label for="vdir-new-access">访问码</label>
        </FloatLabel>
      </InputGroup>
      </div>
      <template #footer>
        <Button label="取消" text @click="vdirModalVisible = false" />
        <Button label="创建" outlined @click="addVirtualDirWithId" />
      </template>
    </Dialog>

    <!-- 节点 / 虚拟目录 / 新建挂载 配置 -->
    <Dialog
      v-model:visible="nodeConfigVisible"
      :header="nodeConfigHeaderText"
      modal
      class="manager-dialog"
      style="width: min(50rem, 96vw)"
      @show="onNodeConfigDialogShow"
      @hide="closeNodeConfig"
    >
      <div class="vfs-node-config-grid">
        <InputGroup class="vfs-node-config-grid__cell">
          <InputGroupAddon><i class="pi pi-sitemap" aria-hidden="true" /></InputGroupAddon>
          <FloatLabel variant="on">
            <InputText
              id="nc-path-name"
              v-model="ncId"
              class="w-full"
            />
            <label for="nc-path-name">路径名</label>
          </FloatLabel>
        </InputGroup>
        <InputGroup class="vfs-node-config-grid__cell">
          <InputGroupAddon><i class="pi pi-tag" aria-hidden="true" /></InputGroupAddon>
          <FloatLabel variant="on">
            <InputText id="nc-display-name" v-model="ncName" class="w-full" />
            <label for="nc-display-name">名称</label>
          </FloatLabel>
        </InputGroup>
        <InputGroup class="vfs-node-config-grid__cell">
          <InputGroupAddon><i class="pi pi-lock" aria-hidden="true" /></InputGroupAddon>
          <FloatLabel variant="on">
            <InputText id="nc-access-code" v-model="ncAccess" class="w-full" />
            <label for="nc-access-code">访问码</label>
          </FloatLabel>
        </InputGroup>
        <InputGroup v-if="nodeConfigMode !== 'vdir'" class="vfs-node-config-grid__cell">
          <InputGroupAddon><i class="pi pi-calendar" aria-hidden="true" /></InputGroupAddon>
          <FloatLabel variant="on">
            <DatePicker
              input-id="nc-expires"
              v-model="ncExpires"
              show-time
              hour-format="24"
              class="w-full"
              input-class="w-full"
            />
            <label for="nc-expires">有效时间</label>
          </FloatLabel>
        </InputGroup>
        <InputGroup
          v-if="nodeConfigMode === 'mount' || nodeConfigMode === 'new-mount'"
          class="vfs-node-config-grid__cell vfs-node-config-grid__cell--full"
        >
          <InputGroupAddon><i class="pi pi-folder-open" aria-hidden="true" /></InputGroupAddon>
          <FloatLabel variant="on">
            <InputText id="nc-real-path" v-model="ncRealPathDisplay" class="w-full" disabled />
            <label for="nc-real-path">映射路径</label>
          </FloatLabel>
          <Button
            icon="pi pi-folder-open"
            v-tooltip.top="'重新选择磁盘路径'"
            class="vfs-detail-compact-btn vfs-detail-wide-action-btn vfs-inputgroup-action-btn"
            title="重新选择"
            aria-label="重新选择映射路径"
            @click="browseMountRealPath"
          />
        </InputGroup>
      </div>
      <template #footer>
        <Button label="取消" text @click="closeNodeConfig" />
        <Button label="保存" outlined @click="confirmNodeConfig" />
      </template>
    </Dialog>

    <!-- 权限：白名单 + TreeSelect；文件映射仅基本权限（无目录下载） -->
    <Dialog
      v-model:visible="permsVisible"
      header="权限配置"
      modal
      class="manager-dialog"
      style="width: min(50rem, 96vw)"
      @show="onPermsDialogShow"
    >
      <div class="vfs-perms-form text-sm">
        <div class="vfs-perms-section">
          <div class="vfs-perms-section-title">基本权限</div>
          <div class="flex flex-row flex-wrap gap-4">
            <label class="flex align-items-center gap-2">
              <Checkbox
                v-model="permsForm.download"
                binary
              />
              文件下载
            </label>
            <label v-if="!permsEditIsFile" class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.dir_download" binary /> 目录下载
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.preview" binary /> 预览
            </label>
          </div>
        </div>

        <div v-if="!permsEditIsFile" class="vfs-perms-section">
          <div class="vfs-perms-section-title">写入权限</div>
          <div class="flex flex-row flex-wrap gap-4">
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.upload" binary /> 文件上传
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.dir_upload" binary /> 目录上传
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.delete" binary /> 删除
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.rename" binary /> 重命名
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.move" binary /> 移动
            </label>
          </div>
        </div>

        <div v-if="!permsEditIsFile" class="vfs-perms-grid">
          <div class="vfs-perms-section">
            <div class="vfs-perms-section-title">上传白名单</div>
            <InputGroup class="w-full mb-2">
              <InputGroupAddon><i class="pi pi-upload" aria-hidden="true" /></InputGroupAddon>
              <FloatLabel variant="on">
                <InputNumber
                  id="perm-upload-max-mb"
                  v-model="permsForm.upload_max_file_mb"
                  class="w-full"
                  input-class="w-full"
                  :min="0"
                  :use-grouping="false"
                />
                <label for="perm-upload-max-mb">单文件最大</label>
              </FloatLabel>
              <InputGroupAddon>MB</InputGroupAddon>
            </InputGroup>
            <FloatLabel variant="on" class="w-full block mb-2">
              <TreeSelect
                input-id="perm-upload-ext-tree"
                v-model="uploadWhitelistTreeKeys"
                :options="EXTENSION_CATEGORY_TREE"
                selection-mode="checkbox"
                filter
                filter-mode="lenient"
                display="chip"
                class="w-full"
                :pt="{ root: { class: 'w-full' } }"
              />
              <label for="perm-upload-ext-tree">预置扩展名</label>
            </FloatLabel>
          </div>

          <div class="vfs-perms-section">
            <div class="vfs-perms-section-title">下载白名单</div>
            <FloatLabel variant="on" class="w-full block mb-2">
              <TreeSelect
                input-id="perm-download-ext-tree"
                v-model="downloadWhitelistTreeKeys"
                :options="EXTENSION_CATEGORY_TREE"
                selection-mode="checkbox"
                filter
                filter-mode="lenient"
                display="chip"
                class="w-full"
                :pt="{ root: { class: 'w-full' } }"
              />
              <label for="perm-download-ext-tree">预置扩展名</label>
            </FloatLabel>
          </div>

          <div class="vfs-perms-section">
            <div class="vfs-perms-section-title">目录下载限制</div>
            <div class="vfs-perms-inline-v">
              <InputGroup class="w-full">
                <InputGroupAddon><i class="pi pi-file" aria-hidden="true" /></InputGroupAddon>
                <FloatLabel variant="on">
                  <InputNumber
                    id="perm-dir-dl-max-files"
                    v-model="permsForm.dir_download_max_files"
                    class="w-full"
                    input-class="w-full"
                    :min="0"
                    :use-grouping="false"
                  />
                  <label for="perm-dir-dl-max-files">最大文件数</label>
                </FloatLabel>
                <InputGroupAddon>个</InputGroupAddon>
              </InputGroup>
              <InputGroup class="w-full">
                <InputGroupAddon><i class="pi pi-database" aria-hidden="true" /></InputGroupAddon>
                <FloatLabel variant="on">
                  <InputNumber
                    id="perm-dir-dl-max-mb"
                    v-model="permsForm.dir_download_max_size_mb"
                    class="w-full"
                    input-class="w-full"
                    :min="0"
                    :use-grouping="false"
                  />
                  <label for="perm-dir-dl-max-mb">最大总大小</label>
                </FloatLabel>
                <InputGroupAddon>MB</InputGroupAddon>
              </InputGroup>
            </div>
          </div>
          <div class="vfs-perms-section">
            <div class="vfs-perms-section-title">预览扩展名</div>
            <FloatLabel variant="on" class="w-full block mb-2">
              <TreeSelect
                input-id="perm-preview-ext-tree"
                v-model="previewExtTreeKeys"
                :options="EXTENSION_CATEGORY_TREE"
                selection-mode="checkbox"
                filter
                filter-mode="lenient"
                display="chip"
                class="w-full"
                :pt="{ root: { class: 'w-full' } }"
              />
              <label for="perm-preview-ext-tree">预置扩展名</label>
            </FloatLabel>
          </div>
        </div>
      </div>
      <template #footer>
        <Button label="取消" text @click="permsVisible = false" />
        <Button label="保存" outlined @click="applyPermsFromWidgetsAndSave" />
      </template>
    </Dialog>
  </div>
</template>
