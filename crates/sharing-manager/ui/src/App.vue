<script setup lang="ts">
/**
 * Sharing 管理端根组件：主界面、设置、VFS 详情与各类弹窗（行为对齐原 ui-old）
 */
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-shell'
import Button from 'primevue/button'
import Card from 'primevue/card'
import Panel from 'primevue/panel'
import ToggleButton from 'primevue/togglebutton'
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
import Fieldset from 'primevue/fieldset'
import Toast from 'primevue/toast'
import DatePicker from 'primevue/datepicker'
import ConfirmDialog from 'primevue/confirmdialog'
import { useToast } from 'primevue/usetoast'
import { useConfirm } from 'primevue/useconfirm'

import { useManagerStore, defaultPerms } from '@/composables/useManagerStore'
import {
  buildMainVfsTreeTableRoots,
  expandedKeysForMainVfsTable,
} from '@/lib/mainVfsTreeTable'
import {
  buildPathToMountIndex,
  checkMountOverlap,
  mountsToTree,
  normalizePath,
  sortTreeChildren,
} from '@/lib/vfsTree'
import type { DirPermissions, TreeNode, VirtualFileSystem } from '@/types/config'
import TreeTableRow from '@/components/TreeTableRow.vue'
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
const localIp = ref('-')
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

/** 节点配置弹窗 */
const nodeConfigVisible = ref(false)
const nodeConfigMode = ref<'mount' | 'vdir'>('mount')
const nodeConfigVfsIndex = ref(-1)
const nodeConfigMountIndex = ref(-1)
const vdirConfigPath = ref('')
const ncId = ref('')
const ncName = ref('')
const ncAccess = ref('')
/** 挂载节点有效期，DatePicker 使用 Date，vdir 无此字段故为 null */
const ncExpires = ref<Date | null>(null)
const ncRealPathDisplay = ref('')

/** 权限弹窗 */
const permsVisible = ref(false)
const permsEditVfsIndex = ref(-1)
const permsEditMountIndex = ref(-1)
const permsForm = ref<DirPermissions>(defaultPerms())

/** 新建虚拟目录 */
const vdirModalVisible = ref(false)
const vdirPendingVfs = ref(-1)
const vdirPendingParent = ref('/')
const vdirNewId = ref('')

const treeForDetail = computed<TreeNode | null>(() => {
  if (currentEditingVfsIndex.value < 0) return null
  const vfs = virtualFileSystems.value[currentEditingVfsIndex.value]
  if (!vfs) return null
  const tree = mountsToTree(vfs.mounts || [], vfs.virtual_dirs || [])
  sortTreeChildren(tree)
  return tree
})

const pathToMountDetail = computed(() => {
  if (currentEditingVfsIndex.value < 0) return new Map<string, number>()
  const vfs = virtualFileSystems.value[currentEditingVfsIndex.value]
  return buildPathToMountIndex(vfs?.mounts || [])
})

const vfsDetailTitle = computed(() => {
  if (currentEditingVfsIndex.value < 0) return ''
  const vfs = virtualFileSystems.value[currentEditingVfsIndex.value]
  return vfs?.id || `v:${currentEditingVfsIndex.value}`
})

const vfsDetailNameModel = ref('')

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
      invoke<{ running: boolean; address: string }>('get_server_status'),
      invoke<string>('get_local_ip').catch(() => null),
    ])
    statusRunning.value = status.running
    statusText.value = status.running ? '运行中' : '已停止'
    localIp.value = ip || '-'
    serverAddr.value = status.running ? status.address : '-'
    if (status.running && ip) {
      const addr = status.address || ''
      shareUrl.value = addr.replace(/^http:\/\/[^:]+/, `http://${ip}`) + '/share'
    } else {
      shareUrl.value = ''
    }
  } catch (e) {
    statusText.value = '错误: ' + String(e)
    localIp.value = '-'
    serverAddr.value = '-'
    shareUrl.value = ''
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
  vdirModalVisible.value = true
}

function addVirtualDirWithId(): void {
  const rawName = vdirNewId.value.trim()
  if (!rawName) {
    toast.add({ severity: 'warn', summary: '提示', detail: '请输入目录 ID' })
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
    toast.add({ severity: 'warn', summary: '提示', detail: '同级已存在相同 ID' })
    return
  }
  vfs.virtual_dirs.push({ path, id, name: id, access_code: null })
  vdirModalVisible.value = false
  void saveConfigSilent()
}

async function addMount(vfsIndex: number, parentPath: string): Promise<void> {
  selectedTreePath.value = parentPath || '/'
  try {
    const res = await invoke<{ path: string; is_file: boolean } | null>('open_mount_target_dialog')
    if (!res?.path) return
    const name = res.path.replace(/^.*[/\\]/, '') || 'mount'
    const parent = parentPath === '/' ? '' : String(parentPath).replace(/\/$/, '')
    const virtualPath = parent ? parent + '/' + name : '/' + name
    const vfs = virtualFileSystems.value[vfsIndex]
    const overlap = checkMountOverlap(virtualPath, vfs.mounts, -1)
    if (overlap) {
      confirm.require({
        message: `路径 "${virtualPath}" 与 "${overlap.virtual_path}" 存在覆盖，是否继续？`,
        header: '路径覆盖确认',
        accept: () => doAddMount(vfsIndex, res, parent, name, virtualPath, vfs),
      })
      return
    }
    await doAddMount(vfsIndex, res, parent, name, virtualPath, vfs)
  } catch (e) {
    toast.add({ severity: 'error', summary: '选择失败', detail: String(e) })
  }
}

/** 挂载目标选择后实际执行添加（供 addMount 直接调用或 confirm 后调用） */
async function doAddMount(
  _vfsIndex: number,
  res: { path: string; is_file: boolean },
  _parent: string,
  _name: string,
  virtualPath: string,
  vfs: (typeof virtualFileSystems.value)[0]
): Promise<void> {
  vfs.mounts.push({
    virtual_path: virtualPath,
    real_path: res.path,
    real_is_file: !!res.is_file,
    name: null,
    enabled: true,
    access_code: null,
    expires_at: null,
    permissions: defaultPerms(),
  })
  await saveConfigSilent()
}

function openNodeConfigModal(vfsIndex: number, mountIndex: number): void {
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

async function browseMountRealPath(): Promise<void> {
  const vi = nodeConfigVfsIndex.value
  const mi = nodeConfigMountIndex.value
  if (vi < 0 || mi < 0) return
  try {
    const res = await invoke<{ path: string; is_file: boolean } | null>('open_mount_target_dialog')
    if (!res?.path) return
    const m = virtualFileSystems.value[vi].mounts[mi]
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
      toast.add({ severity: 'warn', summary: '验证失败', detail: '同级已存在相同 ID' })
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
}

function confirmNodeConfig(): void {
  if (nodeConfigMode.value === 'vdir') void saveVirtualDirConfig()
  else void saveNodeConfig()
}

function openPermsModal(vfsIndex: number, mountIndex: number): void {
  permsEditVfsIndex.value = vfsIndex
  permsEditMountIndex.value = mountIndex
  const mount = virtualFileSystems.value[vfsIndex]?.mounts?.[mountIndex]
  const p = mount?.permissions || defaultPerms()
  permsForm.value = { ...defaultPerms(), ...p }
  permsVisible.value = true
}

function parseExtList(s: string): string[] | null {
  const arr = s
    .split(',')
    .map((x) => x.trim().toLowerCase())
    .filter(Boolean)
  return arr.length ? arr : null
}

async function savePermsFromModal(): Promise<void> {
  const vi = permsEditVfsIndex.value
  const mi = permsEditMountIndex.value
  if (vi < 0 || mi < 0) return
  const mount = virtualFileSystems.value[vi]?.mounts?.[mi]
  if (!mount) return
  const f = permsForm.value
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
    upload_allowed_ext: f.upload_allowed_ext,
    upload_denied_ext: f.upload_denied_ext,
    download_allowed_ext: f.download_allowed_ext,
    download_denied_ext: f.download_denied_ext,
    dir_download_max_files: f.dir_download_max_files,
    dir_download_max_size_mb: f.dir_download_max_size_mb,
    preview_extensions: f.preview_extensions,
  }
  permsVisible.value = false
  await saveConfigSilent()
}

/** 权限表单里逗号分隔扩展名编辑用字符串 */
const permUploadAllowedStr = ref('')
const permUploadDeniedStr = ref('')
const permDownloadAllowedStr = ref('')
const permDownloadDeniedStr = ref('')
const permPreviewExtStr = ref('')

watch(permsVisible, (v) => {
  if (v) {
    const p = permsForm.value
    permUploadAllowedStr.value = (p.upload_allowed_ext || []).join(', ')
    permUploadDeniedStr.value = (p.upload_denied_ext || []).join(', ')
    permDownloadAllowedStr.value = (p.download_allowed_ext || []).join(', ')
    permDownloadDeniedStr.value = (p.download_denied_ext || []).join(', ')
    permPreviewExtStr.value = (p.preview_extensions || []).join(', ')
  }
})

async function applyPermsStringsAndSave(): Promise<void> {
  permsForm.value.upload_allowed_ext = parseExtList(permUploadAllowedStr.value)
  permsForm.value.upload_denied_ext = parseExtList(permUploadDeniedStr.value)
  permsForm.value.download_allowed_ext = parseExtList(permDownloadAllowedStr.value)
  permsForm.value.download_denied_ext = parseExtList(permDownloadDeniedStr.value)
  permsForm.value.preview_extensions = parseExtList(permPreviewExtStr.value)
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

/**
 * 服务开关：由 ToggleButton 触发，完成后 refreshStatus 与 statusRunning 对齐。
 * 运行中（true）表示用户希望保持运行；切换为 false 时停止服务。
 */
async function onServiceToggle(next: boolean): Promise<void> {
  if (serviceActionBusy.value) return
  if (next === statusRunning.value) return
  serviceActionBusy.value = true
  try {
    if (next) {
      const addr = await invoke<string>('start_server')
      toast.add({ severity: 'success', summary: '服务已启动', detail: addr })
    } else {
      await invoke('stop_server')
      toast.add({ severity: 'info', summary: '已发送停止命令', detail: '' })
    }
    await refreshStatus()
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

function onPermsStub(): void {
  toast.add({ severity: 'info', summary: '该节点尚未挂载', detail: '无可配置文件系统权限' })
}
</script>

<template>
  <div class="manager-container">
    <Toast />
    <ConfirmDialog />
    <!-- 主界面 -->
    <div v-show="currentView === 'main'">
      <Toolbar class="manager-header">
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

      <Panel header="服务状态" class="mb-3 manager-panel service-status-panel">
        <div class="service-status-shell">
          <div class="service-status-top">
            <div class="service-status-top__intro">
              <Tag
                :severity="statusRunning ? 'success' : 'secondary'"
                :value="statusText"
              />
              <p class="service-status-top__hint">本机与局域网访问信息</p>
            </div>
            <div class="service-status-toolbar">
              <ToggleButton
                :model-value="statusRunning"
                class="manager-service-toggle"
                :disabled="serviceActionBusy"
                on-label="运行中"
                off-label="已停止"
                on-icon="pi pi-check"
                off-icon="pi pi-power-off"
                :aria-label="statusRunning ? '点击停止服务' : '点击启动服务'"
                @update:model-value="onServiceToggle"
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
              <span class="service-status-metric__label">本机 IP</span>
              <span class="service-status-metric__value font-mono">{{ localIp }}</span>
            </div>
            <div class="service-status-metric service-status-metric--grow">
              <span class="service-status-metric__label">访问地址</span>
              <div class="service-status-metric__row">
                <span class="service-status-metric__value font-mono service-status-metric__addr">{{
                  serverAddr
                }}</span>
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
      </Panel>

      <Panel header="虚拟文件系统" class="manager-panel">
        <p v-if="virtualFileSystems.length === 0" class="text-surface-500">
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
                <span>{{ v.name || v.id }}</span>
              </span>
            </Tab>
          </TabList>
          <TabPanels class="main-vfs-tabpanels">
            <TabPanel v-for="(v, i) in virtualFileSystems" :key="'panel-' + v.id" :value="String(i)">
              <template v-if="mainVfsTabStr === String(i)">
                <TreeTable
                  v-if="mainVfsTableNodes.length"
                  :value="mainVfsTableNodes"
                  v-model:expanded-keys="mainVfsExpandedKeys"
                  class="main-vfs-treetable w-full"
                >
                  <Column header="名称" expander>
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
                        <span class="main-vfs-name-cell__text">{{ node.label }}</span>
                        <i
                          v-if="node.data?.accessCode"
                          class="pi pi-lock main-vfs-lock"
                          title="需要访问码"
                        />
                      </span>
                    </template>
                  </Column>
                  <Column header="映射">
                    <template #body="{ node }">
                      <span
                        v-if="node.data?.domainType === 'dir' || node.data?.domainType === 'file'"
                        class="main-vfs-map-cell font-mono text-sm"
                        >{{ node.data.realPath || '—' }}</span
                      >
                    </template>
                  </Column>
                  <Column header="权限" header-style="width: 11rem" body-style="width: 11rem">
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
      </Panel>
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
              <!-- 监听与端口同一行；窄屏时由 flex-wrap 自动换行 -->
              <div class="service-config-row flex flex-wrap align-items-end gap-3">
                <div class="flex-1" style="min-width: 14rem">
                  <label for="settings-listen-host" class="block mb-1">监听地址</label>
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
                </div>
                <div class="service-config-port" style="min-width: 9rem">
                  <label for="settings-server-port" class="block mb-1">端口</label>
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
                </div>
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
                <Column field="id" header="ID" />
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

    <!-- VFS 详情 -->
    <div v-show="currentView === 'vfsDetail'">
      <template v-if="treeForDetail">
      <header class="manager-page-header" aria-label="虚拟文件系统详情顶栏">
        <Button
          icon="pi pi-arrow-left"
          rounded
          outlined
          severity="secondary"
          class="manager-page-header__back"
          aria-label="返回"
          @click="closeVfsDetail"
        />
        <div class="manager-page-header__text manager-page-header__text--grow">
          <div class="flex align-items-center gap-2 flex-wrap w-full">
            <span class="font-mono text-sm">{{ vfsDetailTitle }}</span>
            <InputText
              v-model="vfsDetailNameModel"
              class="flex-1"
              style="min-width: 12rem"
              @blur="onVfsDetailNameBlur"
            />
            <Button
              icon="pi pi-trash"
              text
              rounded
              severity="secondary"
              title="移除已过期挂载"
              @click="clearExpiredMounts"
            />
          </div>
        </div>
      </header>

      <Card>
        <template #title>文件树</template>
        <template #content>
          <p class="text-sm text-surface-600 mb-2">
            在对应行点击「子目录」「挂载」；挂载时先选文件夹，若需挂载文件请先取消再选文件。
          </p>
          <div class="border-round border-1 border-surface-200 p-2">
            <div
              class="tree-table-row tree-table-row--root"
              :class="{ selected: selectedTreePath === '/' }"
              @click.self="selectedTreePath = '/'"
            >
              <span class="tree-table-label">📂 / （根）</span>
              <span class="tree-table-actions" @click.stop>
                <Button
                  icon="pi pi-folder-plus"
                  text
                  rounded
                  title="子目录"
                  @click="openVirtualDirModal(currentEditingVfsIndex, '/')"
                />
                <Button
                  icon="pi pi-link"
                  text
                  rounded
                  title="挂载"
                  @click="addMount(currentEditingVfsIndex, '/')"
                />
              </span>
            </div>
            <TreeTableRow
              v-for="c in [...(treeForDetail.children || [])].sort((a, b) => (a.id || '').localeCompare(b.id || ''))"
              :key="c.path"
              :node="c"
              :depth="0"
              :vfs-index="currentEditingVfsIndex"
              :path-to-mount="pathToMountDetail"
              :selected-path="selectedTreePath"
              @select-path="(p) => (selectedTreePath = p)"
              @add-vdir="openVirtualDirModal"
              @add-mount="addMount"
              @open-perms="openPermsModal"
              @open-node-config="openNodeConfigModal"
              @open-vdir-config="openVirtualDirConfigModal"
              @perms-stub="onPermsStub"
              @remove-node="removeTreeNode"
            />
          </div>
        </template>
      </Card>
      </template>
    </div>

    <!-- 创建虚拟目录 -->
    <Dialog v-model:visible="vdirModalVisible" header="创建虚拟目录" modal style="width: 22rem">
      <p class="text-sm text-surface-600 mb-2">路径段 ID，同级唯一（不可用 / 与 \\）。</p>
      <label class="block mb-1">目录 ID</label>
      <InputText v-model="vdirNewId" class="w-full" placeholder="例如 docs、media" @keydown.enter="addVirtualDirWithId" />
      <template #footer>
        <Button label="取消" text @click="vdirModalVisible = false" />
        <Button label="创建" @click="addVirtualDirWithId" />
      </template>
    </Dialog>

    <!-- 节点 / 虚拟目录 配置 -->
    <Dialog
      v-model:visible="nodeConfigVisible"
      header="配置"
      modal
      style="width: min(32rem, 95vw)"
      @hide="closeNodeConfig"
    >
      <div class="flex flex-column gap-3">
        <div>
          <label class="block mb-1">目录 ID</label>
          <InputText v-model="ncId" class="w-full" />
        </div>
        <div>
          <label class="block mb-1">名称</label>
          <InputText v-model="ncName" class="w-full" />
        </div>
        <div>
          <label class="block mb-1">访问码</label>
          <InputText v-model="ncAccess" class="w-full" placeholder="可选" />
        </div>
        <div v-if="nodeConfigMode === 'mount'">
          <label class="block mb-1">有效时间</label>
          <DatePicker v-model="ncExpires" show-time hour-format="24" class="w-full" />
        </div>
        <div v-if="nodeConfigMode === 'mount'" class="flex align-items-center gap-2">
          <span class="text-sm">真实路径: {{ ncRealPathDisplay }}</span>
          <Button icon="pi pi-folder-open" text rounded title="重新选择" @click="browseMountRealPath" />
        </div>
      </div>
      <template #footer>
        <Button label="取消" text @click="closeNodeConfig" />
        <Button label="确定" @click="confirmNodeConfig" />
      </template>
    </Dialog>

    <!-- 权限 -->
    <Dialog v-model:visible="permsVisible" header="权限配置" modal style="width: min(36rem, 96vw)">
      <div class="flex flex-column gap-3 text-sm">
        <Fieldset legend="基本权限" class="mb-0">
          <div class="flex flex-column gap-2">
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.download" binary /> 文件下载
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.dir_download" binary /> 目录下载
            </label>
            <label class="flex align-items-center gap-2">
              <Checkbox v-model="permsForm.preview" binary /> 预览
            </label>
          </div>
        </Fieldset>
        <Fieldset legend="写入权限" class="mb-0">
          <div class="flex flex-column gap-2">
            <label class="flex align-items-center gap-2"><Checkbox v-model="permsForm.upload" binary /> 文件上传</label>
            <label class="flex align-items-center gap-2"><Checkbox v-model="permsForm.dir_upload" binary /> 目录上传</label>
            <label class="flex align-items-center gap-2"><Checkbox v-model="permsForm.delete" binary /> 删除</label>
            <label class="flex align-items-center gap-2"><Checkbox v-model="permsForm.rename" binary /> 重命名</label>
            <label class="flex align-items-center gap-2"><Checkbox v-model="permsForm.move" binary /> 移动</label>
          </div>
        </Fieldset>
        <Fieldset legend="上传限制" class="mb-0">
          <InputNumber v-model="permsForm.upload_max_file_mb" class="w-full mb-2" placeholder="单文件最大 MB" :min="0" />
          <InputText v-model="permUploadAllowedStr" class="w-full mb-2" placeholder="上传白名单，逗号分隔" />
          <InputText v-model="permUploadDeniedStr" class="w-full" placeholder="上传黑名单" />
        </Fieldset>
        <Fieldset legend="下载限制" class="mb-0">
          <InputText v-model="permDownloadAllowedStr" class="w-full mb-2" placeholder="下载白名单" />
          <InputText v-model="permDownloadDeniedStr" class="w-full" placeholder="下载黑名单" />
        </Fieldset>
        <Fieldset legend="目录下载限制" class="mb-0">
          <InputNumber v-model="permsForm.dir_download_max_files" class="w-full mb-2" :min="0" placeholder="最大文件数" />
          <InputNumber v-model="permsForm.dir_download_max_size_mb" class="w-full" :min="0" placeholder="最大总大小 MB" />
        </Fieldset>
        <Fieldset legend="预览扩展名" class="mb-0">
          <InputText v-model="permPreviewExtStr" class="w-full" placeholder="逗号分隔" />
        </Fieldset>
      </div>
      <template #footer>
        <Button label="取消" text @click="permsVisible = false" />
        <Button label="确定" @click="applyPermsStringsAndSave" />
      </template>
    </Dialog>
  </div>
</template>
