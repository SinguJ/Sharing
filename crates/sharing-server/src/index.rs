//! 共享目录索引
//!
//! 对虚拟文件系统建立索引，支持按文件名、扩展名检索。
//! 索引按 VFS + 虚拟路径构建，存于缓存目录。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use walkdir::WalkDir;

use crate::vfs;
use sharing_core::Config;

/// 索引条目：虚拟路径、名称、是否目录、扩展名
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
}

/// 按 root_id 分组的索引：root_id -> entries（虚拟路径）
pub type DirIndex = HashMap<String, Vec<IndexEntry>>;

/// 索引文件路径
///
/// 当环境变量 `SHARING_SERVER_INDEX_PATH` 存在时，优先使用该路径（供集成测试写入隔离的索引文件，避免污染用户缓存目录）。
fn index_path() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("SHARING_SERVER_INDEX_PATH") {
        return std::path::PathBuf::from(p);
    }
    dirs::cache_dir()
        .or_else(|| Some(std::env::temp_dir()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("Sharing")
        .join("index.json")
}

/// 根据当前配置构建索引
/// 遍历所有 VFS 的启用的挂载，将虚拟路径下的文件加入索引
/// 隐藏文件（以 . 开头）不纳入索引
pub fn build_index(config: &Config) -> Result<(), String> {
    let mut index = DirIndex::new();

    for vfs in &config.virtual_file_systems {
        for mount in vfs.mounts.iter().filter(|m| {
            m.enabled && !vfs::mount_expired(m.expires_at.as_ref()) && m.real_path.is_dir()
        }) {
            let virtual_prefix = normalize_virtual_path(&mount.virtual_path);
            let entries = walk_dir_to_entries(&mount.real_path, &virtual_prefix);
            let list = index.entry(vfs.id.clone()).or_default();
            list.extend(entries);
        }
    }

    let path = index_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {}", e))?;
    }
    let content = serde_json::to_string_pretty(&index).map_err(|e| format!("序列化失败: {}", e))?;
    std::fs::write(&path, content).map_err(|e| format!("写入索引失败: {}", e))?;
    Ok(())
}

fn normalize_virtual_path(v: &str) -> String {
    let s = v.trim().trim_start_matches('/');
    if s.is_empty() {
        "/".to_string()
    } else {
        format!(
            "/{}",
            s.split('/')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("/")
        )
    }
}

/// 遍历目录生成索引条目，隐藏文件（以 . 开头）不纳入
fn walk_dir_to_entries(root: &std::path::Path, virtual_prefix: &str) -> Vec<IndexEntry> {
    let mut entries = Vec::new();
    for e in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(Result::ok)
    {
        let full = e.path();
        let rel = match full.strip_prefix(root) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str.is_empty() {
            continue;
        }
        let virtual_path = if virtual_prefix == "/" {
            format!("/{}", rel_str)
        } else {
            format!("{}/{}", virtual_prefix.trim_end_matches('/'), rel_str)
        };
        let name = rel
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let is_dir = full.is_dir();
        let ext = rel
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase().to_string());
        entries.push(IndexEntry {
            path: virtual_path,
            name,
            is_dir,
            ext,
        });
    }
    entries
}

/// 从文件加载索引
pub fn load_index() -> Option<DirIndex> {
    let path = index_path();
    let content = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&content).ok()
}

/// 在索引中按 root 检索：文件名子串匹配、扩展名过滤
pub fn search_index<'a>(
    index: &'a DirIndex,
    root: &str,
    q: Option<&str>,
    ext: Option<&str>,
) -> Vec<&'a IndexEntry> {
    let entries = match index.get(root) {
        Some(e) => e,
        None => return Vec::new(),
    };
    let q_lower = q.map(|s| s.to_lowercase());
    let ext_set: Option<std::collections::HashSet<String>> = ext.map(|s| {
        s.split(',')
            .map(|x| x.trim().to_lowercase())
            .filter(|x| !x.is_empty())
            .collect()
    });
    let mut out: Vec<&IndexEntry> = entries
        .iter()
        .filter(|e| {
            if let Some(ref ql) = q_lower {
                if !e.name.to_lowercase().contains(ql) {
                    return false;
                }
            }
            if let Some(ref es) = ext_set {
                match &e.ext {
                    Some(ee) if es.contains(ee) => {}
                    None if es.contains("") => {}
                    _ => return false,
                }
            }
            true
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}
