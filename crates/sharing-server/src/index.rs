//! 共享目录索引
//!
//! 对共享目录建立索引，支持按文件名、扩展名检索。索引文件存于缓存目录，
//! 由管理端在界面后台/最小化/托盘时触发构建（带防抖）。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use walkdir::WalkDir;

use sharing_core::Config;

/// 检查虚拟挂载是否已过期（与 handlers 逻辑一致）
fn virtual_mount_expired(expires_at: Option<&String>) -> bool {
    let Some(s) = expires_at else { return false };
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&chrono::Utc) < chrono::Utc::now())
        .unwrap_or(false)
}

/// 索引条目：路径、名称、是否目录、扩展名
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
}

/// 按 root 分组的索引：root_id -> entries
pub type DirIndex = HashMap<String, Vec<IndexEntry>>;

/// 索引文件路径（缓存目录/Sharing/index.json）
fn index_path() -> std::path::PathBuf {
    dirs::cache_dir()
        .or_else(|| Some(std::env::temp_dir()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("Sharing")
        .join("index.json")
}

/// 根据当前配置构建索引并写入文件
/// 遍历所有启用的共享目录及目录型虚拟挂载
pub fn build_index(config: &Config) -> Result<(), String> {
    let mut index = DirIndex::new();
    let allow_hidden = config.server.allow_hidden;

    for (i, d) in config.shared_dirs.iter().enumerate().filter(|(_, d)| d.enabled) {
        let root_id = i.to_string();
        let entries = walk_dir_to_entries(&d.path, allow_hidden);
        index.insert(root_id, entries);
    }

    for (i, v) in config.virtual_mounts.iter().enumerate()
        .filter(|(_, v)| v.enabled && !virtual_mount_expired(v.expires_at.as_ref()))
    {
        if v.real_path.is_dir() {
            let root_id = format!("v:{}", i);
            let entries = walk_dir_to_entries(&v.real_path, allow_hidden);
            index.insert(root_id, entries);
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

fn walk_dir_to_entries(root: &std::path::Path, allow_hidden: bool) -> Vec<IndexEntry> {
    let mut entries = Vec::new();
    for e in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| allow_hidden || !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(Result::ok)
    {
        let full = e.path();
        let rel = match full.strip_prefix(root) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let path_str = rel.to_string_lossy().replace('\\', "/");
        if path_str.is_empty() {
            continue;
        }
        let name = rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let is_dir = full.is_dir();
        let ext = rel.extension().map(|e| e.to_string_lossy().to_lowercase().to_string());
        entries.push(IndexEntry {
            path: path_str,
            name,
            is_dir,
            ext,
        });
    }
    entries
}

/// 从文件加载索引，不存在则返回 None
pub fn load_index() -> Option<DirIndex> {
    let path = index_path();
    let content = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&content).ok()
}

/// 在索引中按 root 检索：文件名子串匹配、扩展名过滤
/// q: 文件名关键字；ext: 扩展名，逗号分隔如 "jpg,png"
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
