/**
 * 管理端全局状态与配置读写：对应 Tauri commands get_config / save_config
 */
import { invoke } from '@tauri-apps/api/core'
import { ref, type Ref } from 'vue'
import type { AppConfig, DirPermissions, Mount, VirtualDir, VirtualFileSystem } from '@/types/config'

/** 与后端 default 一致的权限对象 */
export function defaultPerms(): DirPermissions {
  return {
    download: true,
    dir_download: true,
    preview: true,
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
}

/** 规范化从 Rust 读入的 VFS 列表（保证根虚拟目录存在） */
function normalizeVfsList(raw: unknown[]): VirtualFileSystem[] {
  return raw.map((vfs: unknown, i: number) => {
    const v = vfs as Record<string, unknown>
    let vdirs = ((v.virtual_dirs as VirtualDir[]) || []).map((vd) => ({
      path: vd.path || '/',
      id: vd.id || '',
      name: vd.name || '',
      access_code: vd.access_code ?? null,
    }))
    if (vdirs.length === 0 || !vdirs.some((vd) => vd.path === '/')) {
      vdirs = [{ path: '/', id: '', name: '/', access_code: null }, ...vdirs]
    }
    return {
      id: (v.id as string) || `v:${i}`,
      name: (v.name as string) || '未命名',
      access_code: (v.access_code as string | null) ?? null,
      virtual_dirs: vdirs,
      mounts: ((v.mounts as Mount[]) || []).map((m) => ({
        virtual_path: m.virtual_path || '/',
        real_path: typeof m.real_path === 'string' ? m.real_path : String(m.real_path || ''),
        real_is_file: !!m.real_is_file,
        name: m.name ?? null,
        enabled: m.enabled !== false,
        access_code: m.access_code ?? null,
        expires_at: m.expires_at ?? null,
        permissions: m.permissions ? { ...defaultPerms(), ...m.permissions } : defaultPerms(),
      })),
    }
  })
}

/** 模块级单例，避免多处调用 useManagerStore 时状态分裂 */
const virtualFileSystems: Ref<VirtualFileSystem[]> = ref([])
const serverHost = ref('0.0.0.0')
const serverPort = ref(8080)

export function useManagerStore() {
  async function loadConfig(): Promise<void> {
    const config = await invoke<AppConfig>('get_config')
    serverHost.value = config.server?.host ?? '0.0.0.0'
    serverPort.value = config.server?.port ?? 8080
    virtualFileSystems.value = normalizeVfsList((config.virtual_file_systems ?? []) as unknown[])
  }

  /** 静默保存完整配置（与旧版 saveConfigSilent 一致） */
  async function saveConfigSilent(): Promise<void> {
    const host = serverHost.value.trim() || '0.0.0.0'
    const port = Number(serverPort.value) || 8080
    const config: AppConfig = {
      virtual_file_systems: virtualFileSystems.value.map((vfs, i) => ({
        id: vfs.id || `v:${i}`,
        name: vfs.name || '未命名',
        access_code: vfs.access_code ?? null,
        virtual_dirs:
          vfs.virtual_dirs?.length > 0
            ? vfs.virtual_dirs
            : [{ path: '/', id: '', name: '/', access_code: null }],
        mounts: vfs.mounts.map((m) => ({
          virtual_path: m.virtual_path || '/',
          real_path: m.real_path,
          real_is_file: !!m.real_is_file,
          name: m.name ?? null,
          enabled: m.enabled !== false,
          access_code: m.access_code ?? null,
          expires_at: m.expires_at ?? null,
          permissions: m.permissions ? { ...defaultPerms(), ...m.permissions } : defaultPerms(),
        })),
      })),
      server: { host, port, max_upload_size_mb: 0 },
      access: { require_password: false, password_hash: null },
    }
    await invoke('save_config', { config })
  }

  return {
    virtualFileSystems,
    serverHost,
    serverPort,
    loadConfig,
    saveConfigSilent,
  }
}
