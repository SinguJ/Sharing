//! 路径校验与规范化
//!
//! 防止路径遍历攻击，确保访问路径在共享目录内。

use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

/// 路径工具函数
pub mod path_utils {
    use super::*;

    /// 校验请求路径是否在根目录内，防止路径遍历
    /// 返回规范化后的绝对路径
    pub fn resolve_within_root(root: &Path, request_path: &str) -> Result<PathBuf> {
        // 规范化请求路径，移除多余斜杠和 .
        let path = Path::new(request_path)
            .components()
            .filter(|c| matches!(c, Component::Normal(_)))
            .collect::<PathBuf>();

        let full_path = root
            .join(&path)
            .canonicalize()
            .map_err(|_| Error::Path(format!("路径不存在或无法访问: {}", path.display())))?;

        let root_canon = root
            .canonicalize()
            .map_err(|_| Error::Path(format!("根目录无法解析: {}", root.display())))?;

        if !full_path.starts_with(&root_canon) {
            return Err(Error::Path("路径越界".to_string()));
        }

        Ok(full_path)
    }

    /// 将绝对路径转换为相对于根目录的路径字符串
    pub fn to_relative_path(root: &Path, absolute: &Path) -> Option<String> {
        absolute
            .strip_prefix(root)
            .ok()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
    }
}
