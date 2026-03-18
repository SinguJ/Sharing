//! 配置管理模块
//!
//! 定义配置结构体，提供配置文件的读取与保存。
//! 采用 virtual_file_systems 统一模型，已废弃 shared_dirs 与 virtual_mounts。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::error::{Error, Result};

/// PathBuf 的 serde 序列化辅助（跨平台路径字符串）
mod path_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::path::{Path, PathBuf};
    pub fn serialize<S>(path: &Path, s: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        path.to_string_lossy().serialize(s)
    }
    pub fn deserialize<'de, D>(d: D) -> Result<PathBuf, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(d)?;
        Ok(PathBuf::from(s))
    }
}

fn default_true() -> bool {
    true
}

/// 挂载权限与限制
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirPermissions {
    /// 文件下载，默认 true
    #[serde(default = "default_true")]
    pub download: bool,
    /// 目录打包下载，默认 true
    #[serde(default = "default_true")]
    pub dir_download: bool,
    /// 预览，默认 true
    #[serde(default = "default_true")]
    pub preview: bool,
    /// 文件上传，默认 false
    #[serde(default)]
    pub upload: bool,
    /// 目录上传，默认 false
    #[serde(default)]
    pub dir_upload: bool,
    /// 删除，默认 false
    #[serde(default)]
    pub delete: bool,
    /// 重命名，默认 false
    #[serde(default)]
    pub rename: bool,
    /// 移动，默认 false
    #[serde(default)]
    pub r#move: bool,
    /// 上传单文件最大 MB，0 或不设表示不限制
    #[serde(default)]
    pub upload_max_file_mb: Option<u64>,
    /// 上传扩展名白名单，空=不限制
    #[serde(default)]
    pub upload_allowed_ext: Option<Vec<String>>,
    /// 上传扩展名黑名单
    #[serde(default)]
    pub upload_denied_ext: Option<Vec<String>>,
    /// 下载扩展名白名单，空=不限制
    #[serde(default)]
    pub download_allowed_ext: Option<Vec<String>>,
    /// 下载扩展名黑名单
    #[serde(default)]
    pub download_denied_ext: Option<Vec<String>>,
    /// 目录下载单次最大文件数
    #[serde(default)]
    pub dir_download_max_files: Option<u32>,
    /// 目录下载单次最大总大小 MB
    #[serde(default)]
    pub dir_download_max_size_mb: Option<u64>,
    /// 允许预览的扩展名，如 ["txt","md","js","png","jpg"]
    #[serde(default)]
    pub preview_extensions: Option<Vec<String>>,
}

impl Default for DirPermissions {
    fn default() -> Self {
        Self {
            download: true,
            dir_download: true,
            preview: true,
            upload: false,
            dir_upload: false,
            delete: false,
            rename: false,
            r#move: false,
            upload_max_file_mb: None,
            upload_allowed_ext: None,
            upload_denied_ext: None,
            download_allowed_ext: None,
            download_denied_ext: None,
            dir_download_max_files: None,
            dir_download_max_size_mb: None,
            preview_extensions: None,
        }
    }
}

/// 挂载：将本地路径映射到虚拟路径
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mount {
    /// 虚拟路径（如 "/", "/abc", "/abc/efg/test"），以 / 开头，目录以 / 结尾
    pub virtual_path: String,
    /// 本地真实路径
    #[serde(with = "path_serde")]
    pub real_path: PathBuf,
    /// 是否为单文件挂载：用户通过文件选择器选中的为 true，选目录为 false。
    /// 与 `real_path` 在磁盘上的类型应对应；加载配置时会按实际路径自动校正。
    #[serde(default)]
    pub real_is_file: bool,
    /// 显示名称（可选），不填则用 virtual_path 最后一段
    #[serde(default)]
    pub name: Option<String>,
    /// 是否启用
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 访问码（可选），设置后需输入正确访问码才能访问该挂载
    #[serde(default)]
    pub access_code: Option<String>,
    /// 过期时间（可选），ISO 8601 格式如 "2025-03-25T12:00:00Z"
    #[serde(default)]
    pub expires_at: Option<String>,
    /// 权限与限制
    #[serde(default)]
    pub permissions: DirPermissions,
}

/// 虚拟目录（纯容器，无真实路径映射）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualDir {
    /// 虚拟路径，如 "/" 或 "/foo/bar"
    pub path: String,
    /// 路径段 ID，同级唯一
    pub id: String,
    /// 显示名称
    pub name: String,
    /// 访问码（可选）
    #[serde(default)]
    pub access_code: Option<String>,
}

/// 虚拟文件系统：一组挂载的集合，对应一个根标识（如 v:0, v:1）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualFileSystem {
    /// VFS 标识，如 "v:0", "v:1"
    pub id: String,
    /// 显示名称，如 "工作区"
    pub name: String,
    /// VFS 级访问码（可选），优先级低于挂载级
    #[serde(default)]
    pub access_code: Option<String>,
    /// 虚拟目录列表（纯容器节点，默认含根 "/"）
    #[serde(default)]
    pub virtual_dirs: Vec<VirtualDir>,
    /// 挂载列表
    #[serde(default)]
    pub mounts: Vec<Mount>,
}

/// 服务配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// 监听地址
    #[serde(default = "default_host")]
    pub host: String,
    /// 监听端口
    #[serde(default = "default_port")]
    pub port: u16,
    /// 是否显示隐藏文件
    #[serde(default)]
    pub allow_hidden: bool,
    /// 最大上传大小（MB），0 表示无限制
    #[serde(default)]
    pub max_upload_size_mb: u64,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    8080
}

/// 访问控制配置（预留）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccessConfig {
    /// 是否需要密码
    #[serde(default)]
    pub require_password: bool,
    /// 密码哈希（预留）
    #[serde(default)]
    pub password_hash: Option<String>,
}

/// 完整配置
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    /// 虚拟文件系统列表（唯一数据源，替代原 shared_dirs 与 virtual_mounts）
    #[serde(default)]
    pub virtual_file_systems: Vec<VirtualFileSystem>,
    /// 服务配置
    #[serde(default)]
    pub server: ServerConfig,
    /// 访问控制配置
    #[serde(default)]
    pub access: AccessConfig,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_host(),
            port: default_port(),
            allow_hidden: false,
            max_upload_size_mb: 0,
        }
    }
}

impl Config {
    /// 获取配置文件路径
    pub fn config_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .or_else(dirs::data_local_dir)
            .ok_or_else(|| Error::Config("无法确定配置目录".to_string()))?;
        let sharing_dir = config_dir.join("Sharing");
        std::fs::create_dir_all(&sharing_dir)
            .map_err(|e| Error::Config(format!("创建配置目录失败: {}", e)))?;
        Ok(sharing_dir.join("config.json"))
    }

    /// 从文件加载配置
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)?;
        serde_json::from_str(&content)
            .map_err(|e| Error::Config(format!("解析配置文件失败: {}", e)))
    }

    /// 保存配置到文件
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, content)?;
        Ok(())
    }
}
