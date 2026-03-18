//! sharing-core - Sharing 核心逻辑库
//!
//! 提供配置管理、路径校验、文件扫描等核心功能。

pub mod config;
pub mod error;
pub mod path;

pub use config::{Config, DirPermissions, Mount, ServerConfig, VirtualFileSystem};
pub use error::{Error, Result};
pub use path::path_utils;
