//! 虚拟文件系统路径解析
//!
//! 实现 list_dir、resolve_path、collect_protected_mounts 等核心逻辑，
//! 支持多挂载合并、最长前缀匹配、访问码校验链。

use std::path::PathBuf;

use sharing_core::{Config, DirPermissions, Mount, VirtualFileSystem};

/// 目录列表条目
#[derive(Debug, Clone)]
pub struct ListEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub modified: Option<String>,
}

/// 规范化虚拟路径：确保以 / 开头，移除多余斜杠
fn normalize_virtual_path(path: &str) -> String {
    let s = path.trim().trim_start_matches('/');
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

/// 检查挂载是否已过期（expires_at 为 ISO 8601 字符串）
pub fn mount_expired(expires_at: Option<&String>) -> bool {
    let Some(s) = expires_at else {
        return false;
    };
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&chrono::Utc) < chrono::Utc::now())
        .unwrap_or(false)
}

/// 获取启用的挂载（过滤已过期、未启用的）
fn active_mounts(vfs: &VirtualFileSystem) -> Vec<&Mount> {
    vfs.mounts
        .iter()
        .filter(|m| m.enabled && !mount_expired(m.expires_at.as_ref()))
        .collect()
}

/// 按虚拟路径排序的启用的挂载（用于最长前缀匹配）
fn active_mounts_sorted(vfs: &VirtualFileSystem) -> Vec<&Mount> {
    let mut m: Vec<_> = active_mounts(vfs);
    m.sort_by(|a, b| b.virtual_path.len().cmp(&a.virtual_path.len()));
    m
}

/// 根据 root 获取 VFS
pub fn get_vfs<'a>(config: &'a Config, root: &str) -> Option<&'a VirtualFileSystem> {
    config.virtual_file_systems.iter().find(|v| v.id == root)
}

/// 目录列表：合并精确挂载的实体内容与子挂载的虚拟子目录
/// 隐藏文件（以 . 开头）不展示
pub fn list_dir(config: &Config, root: &str, path: &str) -> Option<Vec<ListEntry>> {
    let vfs = get_vfs(config, root)?;
    let path_norm = normalize_virtual_path(path);
    let path_prefix = if path_norm == "/" {
        "/".to_string()
    } else {
        format!("{}/", path_norm.trim_end_matches('/'))
    };

    let mut names = std::collections::HashSet::new();
    let mut entries = Vec::new();

    // 1. 精确挂载：virtual_path == path，读取 real_path 下的内容
    for mount in active_mounts(vfs) {
        let mp = normalize_virtual_path(&mount.virtual_path);
        if mp != path_norm {
            continue;
        }
        if !mount.real_path.is_dir() {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(&mount.real_path) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if names.contains(&name) {
                    continue;
                }
                names.insert(name.clone());
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let size = meta
                    .as_ref()
                    .and_then(|m| if m.is_file() { Some(m.len()) } else { None });
                let modified = meta
                    .and_then(|m| m.modified().ok())
                    .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
                let entry_path = if path_norm == "/" {
                    format!("/{}", name)
                } else {
                    format!("{}/{}", path_norm, name)
                };
                entries.push(ListEntry {
                    name,
                    path: entry_path,
                    is_dir,
                    size,
                    modified,
                });
            }
        }
    }

    // 2. 子挂载：virtual_path 以 path/ 开头，取下一段作为虚拟子项名
    //    若该挂载点恰好落在「直接子路径」且 real_path 为文件，则列为文件而非目录
    let path_norm_trim = path_norm.trim_end_matches('/');
    for mount in active_mounts(vfs) {
        let mp = normalize_virtual_path(&mount.virtual_path);
        let mp_trim = mp.trim_end_matches('/');
        if mp_trim == "/" || mp_trim == path_norm_trim {
            continue;
        }
        // 注意：此处禁止对 strip_prefix 使用 `?`。不匹配当前 path_prefix 的挂载应跳过；
        // 若用 `?`，遇到第一个不匹配的挂载就会让整个 list_dir 返回 None，导致非根路径列目录 404。
        let Some(rest) = mp_trim.strip_prefix(&path_prefix) else {
            continue;
        };
        let next_seg = match rest.split('/').next() {
            Some(s) if !s.is_empty() => s,
            _ => continue,
        };
        if names.contains(next_seg) {
            continue;
        }
        let vp_child = if path_norm_trim == "/" || path_norm_trim.is_empty() {
            format!("/{}", next_seg)
        } else {
            format!("{}/{}", path_norm_trim, next_seg)
        };
        let mount_is_leaf_at_child = mp_trim == vp_child;
        let treat_as_file =
            mount_is_leaf_at_child && (mount.real_is_file || mount.real_path.is_file());

        names.insert(next_seg.to_string());
        let entry_path = if path_norm == "/" {
            format!("/{}", next_seg)
        } else {
            format!("{}/{}", path_norm, next_seg)
        };

        let (is_dir, size, modified) = if treat_as_file {
            let meta = mount.real_path.metadata().ok();
            let len = meta.as_ref().filter(|m| m.is_file()).map(|m| m.len());
            let modi = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
            (false, len, modi)
        } else {
            (true, None, None)
        };

        entries.push(ListEntry {
            name: next_seg.to_string(),
            path: entry_path,
            is_dir,
            size,
            modified,
        });
    }

    // 3. 挂载目录内部的子路径：例如挂载在 /Widget/Plugin，列 /Widget/Plugin/extra 时
    //    段 1 只处理「虚拟路径 == 挂载点」的精确相等，段 2 只追加「更深一层挂载」的虚拟名；
    //    对 extra 这类仅存在于磁盘上的子目录，必须在 resolve 得到的 real_path 上 read_dir，否则会误报空目录。
    if entries.is_empty() {
        match resolve_path(config, root, path) {
            Some(r) if r.is_dir => {
                let mount_vp = normalize_virtual_path(&r.mount_virtual_path);
                if path_norm != mount_vp {
                    if let Ok(rd) = std::fs::read_dir(&r.real_path) {
                        for e in rd.flatten() {
                            let name = e.file_name().to_string_lossy().to_string();
                            if name.starts_with('.') {
                                continue;
                            }
                            if names.contains(&name) {
                                continue;
                            }
                            names.insert(name.clone());
                            let meta = e.metadata().ok();
                            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                            let size = meta.as_ref().and_then(|m| {
                                if m.is_file() {
                                    Some(m.len())
                                } else {
                                    None
                                }
                            });
                            let modified = meta
                                .and_then(|m| m.modified().ok())
                                .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
                            let entry_path = if path_norm == "/" {
                                format!("/{}", name)
                            } else {
                                format!("{}/{}", path_norm, name)
                            };
                            entries.push(ListEntry {
                                name,
                                path: entry_path,
                                is_dir,
                                size,
                                modified,
                            });
                        }
                    }
                }
            }
            _ => return None,
        }
    }

    // 仍无子项：仅当路径解析为真实目录时才允许空列表（挂载点根且磁盘空）；
    // 解析为文件交给上层走文件元数据；无法解析则 404。
    if entries.is_empty() {
        match resolve_path(config, root, path) {
            Some(r) if r.is_dir => {}
            _ => return None,
        }
    }

    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Some(entries)
}

/// 路径解析结果
#[derive(Debug)]
pub struct ResolveResult {
    /// 真实文件系统路径
    pub real_path: PathBuf,
    /// 是否为目录
    pub is_dir: bool,
    /// 该路径对应的权限配置（来自匹配的挂载）
    pub permissions: DirPermissions,
    /// 匹配到的挂载的虚拟路径（用于 access_code 校验，预留）
    #[allow(dead_code)]
    pub mount_virtual_path: String,
}

/// 解析虚拟路径到真实路径
/// 采用最长前缀匹配：在 VFS 的挂载中找 virtual_path 为该路径前缀的最长挂载
pub fn resolve_path(config: &Config, root: &str, path: &str) -> Option<ResolveResult> {
    let vfs = get_vfs(config, root)?;
    let path_norm = normalize_virtual_path(path);

    for mount in active_mounts_sorted(vfs) {
        let mp = normalize_virtual_path(&mount.virtual_path);
        // 根挂载 "/" 匹配任意路径
        let prefix_match = mp == "/"
            || path_norm == mp
            || path_norm.starts_with(&format!("{}/", mp.trim_end_matches('/')));

        if prefix_match {
            let remainder = if mp == "/" {
                path_norm.trim_start_matches('/').to_string()
            } else {
                path_norm
                    .strip_prefix(mp.trim_end_matches('/'))
                    .map(|s| s.trim_start_matches('/').to_string())
                    .unwrap_or_default()
            };

            let real_path = if remainder.is_empty() {
                mount.real_path.clone()
            } else {
                let rel = remainder.replace('/', std::path::MAIN_SEPARATOR_STR);
                mount.real_path.join(rel)
            };

            let is_dir = real_path.is_dir();
            return Some(ResolveResult {
                real_path,
                is_dir,
                permissions: mount.permissions.clone(),
                mount_virtual_path: mp,
            });
        }
    }
    None
}

/// 路径上需要校验访问码的挂载信息（按从根到叶的顺序）
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ProtectedMount {
    /// 挂载的虚拟路径
    pub virtual_path: String,
    /// 是否需要访问码（即该挂载配置了 access_code）
    pub needs_code: bool,
}

/// 收集路径祖先链上需校验的挂载（按路径上挂载出现顺序，从根到叶）
/// 返回需要 access_code 的挂载的 virtual_path 列表，顺序与路径一致
#[allow(dead_code)]
pub fn collect_protected_mounts(
    config: &Config,
    root: &str,
    path: &str,
) -> Option<Vec<ProtectedMount>> {
    collect_protected_mount_paths(config, root, path).map(|paths| {
        paths
            .into_iter()
            .map(|p| ProtectedMount {
                virtual_path: p,
                needs_code: true,
            })
            .collect()
    })
}

/// 判断路径是否为虚拟目录（可列出子项但无真实挂载，禁止写入操作）
pub fn is_virtual_dir(config: &Config, root: &str, path: &str) -> bool {
    if resolve_path(config, root, path).is_some() {
        return false;
    }
    list_dir(config, root, path)
        .map(|e| !e.is_empty())
        .unwrap_or(false)
}

/// 收集路径上所有带 access_code 的挂载的 virtual_path，按从根到叶顺序
///
/// 匹配规则（与「多级门」一致）：
/// - 仅当**请求路径位于该挂载点或其子树内**时才需要该校验（请求为挂载点本身，或 `path` 以 `挂载点/` 为前缀）；
/// - 根挂载 `"/"` 视为整棵虚拟树的外层门。
/// - **不包含**「请求路径是某更深挂载的祖先」的情形：浏览 `/segment-a` 不应要求先输入仅作用于
///   `/segment-a/segment-b` 的访问码；只有进入该更深挂载（或其子路径）时才校验该挂载。
pub fn collect_protected_mount_paths(
    config: &Config,
    root: &str,
    path: &str,
) -> Option<Vec<String>> {
    let vfs = get_vfs(config, root)?;
    let path_norm = normalize_virtual_path(path);

    let mut relevant: Vec<(usize, String)> = active_mounts(vfs)
        .into_iter()
        .filter(|m| m.access_code.is_some())
        .filter_map(|m| {
            let mp = normalize_virtual_path(&m.virtual_path);
            let mp_base = mp.trim_end_matches('/');
            let path_under_mount = mp == "/"
                || path_norm == mp
                || path_norm.starts_with(&format!("{}/", mp_base));
            path_under_mount.then_some((mp.len(), mp))
        })
        .collect();

    relevant.sort_by_key(|(len, _)| *len);
    let result: Vec<String> = relevant.into_iter().map(|(_, p)| p).collect();
    Some(result)
}

/// 与加密校验 `get_required_codes` 使用的**挂载虚拟路径序列**一致（含 VFS 级访问码对应的 `"/"` 门）
///
/// 顺序：若有 VFS 级访问码且列表中尚无 `"/"`，则 `"/"` 插在最前；其余为 `collect_protected_mount_paths` 的浅→深顺序。
pub fn collect_access_gate_paths(
    config: &Config,
    root: &str,
    path: &str,
) -> Option<Vec<String>> {
    let vfs = get_vfs(config, root)?;
    let mut gates = collect_protected_mount_paths(config, root, path)?;
    if vfs.access_code.is_some() && !gates.iter().any(|p| p == "/") {
        gates.insert(0, "/".to_string());
    }
    Some(gates)
}
