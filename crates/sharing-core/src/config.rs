//! 配置管理模块
//!
//! 定义配置结构体，提供配置文件的读取与保存。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::error::{Error, Result};

/// PathBuf 的 serde 序列化辅助（跨平台路径字符串）
mod path_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::path::PathBuf;
    pub fn serialize<S>(path: &PathBuf, s: S) -> Result<S::Ok, S::Error>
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

/// 共享目录配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedDir {
    /// 共享目录的绝对路径
    #[serde(with = "path_serde")]
    pub path: PathBuf,
    /// 显示别名（可选）
    pub alias: Option<String>,
    /// 是否启用
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 访问码（可选），设置后需输入正确访问码才能访问该目录
    #[serde(default)]
    pub access_code: Option<String>,
}

fn default_true() -> bool {
    true
}

/// 虚拟文件系统挂载：将本地文件/目录映射到虚拟路径
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualMount {
    /// 虚拟路径（如 "/docs"），在共享根下显示的名称取自最后一段
    pub virtual_path: String,
    /// 本地真实路径（文件或目录）
    #[serde(with = "path_serde")]
    pub real_path: PathBuf,
    /// 显示别名（可选），不填则用 virtual_path 最后一段
    pub alias: Option<String>,
    /// 是否启用
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 访问码（可选），设置后需输入正确访问码才能访问该挂载
    #[serde(default)]
    pub access_code: Option<String>,
    /// 过期时间（可选），ISO 8601 格式如 "2025-03-25T12:00:00Z"，超时后自动下线
    #[serde(default)]
    pub expires_at: Option<String>,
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessConfig {
    /// 是否需要密码
    #[serde(default)]
    pub require_password: bool,
    /// 密码哈希（预留）
    #[serde(default)]
    pub password_hash: Option<String>,
}

/// 完整配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// 共享目录列表
    #[serde(default)]
    pub shared_dirs: Vec<SharedDir>,
    /// 虚拟文件系统挂载列表
    #[serde(default)]
    pub virtual_mounts: Vec<VirtualMount>,
    /// 服务配置
    #[serde(default)]
    pub server: ServerConfig,
    /// 访问控制配置
    #[serde(default)]
    pub access: AccessConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            shared_dirs: Vec::new(),
            virtual_mounts: Vec::new(),
            server: ServerConfig::default(),
            access: AccessConfig::default(),
        }
    }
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

impl Default for AccessConfig {
    fn default() -> Self {
        Self {
            require_password: false,
            password_hash: None,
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
        std::fs::create_dir_all(&sharing_dir).map_err(|e| {
            Error::Config(format!("创建配置目录失败: {}", e))
        })?;
        Ok(sharing_dir.join("config.json"))
    }

    /// 从文件加载配置
    pub fn load() -> Result<Self> {
        let path = Self::config_path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path)?;
        serde_json::from_str(&content).map_err(|e| {
            Error::Config(format!("解析配置文件失败: {}", e))
        })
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
