/**
 * 与 sharing-core 中 Config 序列化 JSON 对齐的前端类型（用于 invoke get_config / save_config）
 */

/** 挂载权限与限制 */
export interface DirPermissions {
  download: boolean
  dir_download: boolean
  preview: boolean
  upload: boolean
  dir_upload: boolean
  delete: boolean
  rename: boolean
  move: boolean
  upload_max_file_mb: number | null
  upload_allowed_ext: string[] | null
  upload_denied_ext: string[] | null
  download_allowed_ext: string[] | null
  download_denied_ext: string[] | null
  dir_download_max_files: number | null
  dir_download_max_size_mb: number | null
  /** 在线预览扩展名白名单；null 或空数组表示不限制（仍受 preview 开关约束） */
  preview_extensions: string[] | null
}

/** 挂载节点 */
export interface Mount {
  virtual_path: string
  real_path: string
  real_is_file: boolean
  name: string | null
  enabled: boolean
  access_code: string | null
  expires_at: string | null
  permissions: DirPermissions
}

/** 纯虚拟目录 */
export interface VirtualDir {
  path: string
  id: string
  name: string
  access_code: string | null
}

/** 虚拟文件系统 */
export interface VirtualFileSystem {
  id: string
  name: string
  access_code: string | null
  virtual_dirs: VirtualDir[]
  mounts: Mount[]
}

export interface ServerConfig {
  host: string
  port: number
  max_upload_size_mb: number
}

export interface AccessConfig {
  require_password: boolean
  password_hash: string | null
}

export interface AppConfig {
  virtual_file_systems: VirtualFileSystem[]
  server: ServerConfig
  access: AccessConfig
}

/** 文件树节点（由 virtual_dirs + mounts 推导） */
export type TreeNodeType = 'root' | 'vdir' | 'dir' | 'file'

export interface TreeNode {
  type: TreeNodeType
  id: string
  name: string
  path: string
  children: TreeNode[]
  realPath?: string
  accessCode?: string | null
  expiresAt?: string | null
}
