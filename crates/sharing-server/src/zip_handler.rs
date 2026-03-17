//! 目录打包下载：将目录压缩为 ZIP 并传输
//!
//! 支持实时压缩传输；总大小 < 1GB 时本地缓存，关机或手动清理时删除。

use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::io::Write;
use std::path::Path;
use walkdir::WalkDir;
use zip::write::FileOptions;
use zip::ZipWriter;

use crate::handlers::{check_access_code, get_root_permissions, resolve_root_base, ServerState};
use sharing_core::path::path_utils;

/// 目录 ZIP 下载查询参数
#[derive(Debug, Deserialize)]
pub struct ZipQuery {
    pub root: String,
    pub path: String,
    /// 访问码（可选，也可通过 Cookie 传递）
    pub code: Option<String>,
}

/// 获取 ZIP 缓存目录
fn zip_cache_dir() -> std::path::PathBuf {
    dirs::cache_dir()
        .or_else(|| Some(std::env::temp_dir()))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("Sharing")
        .join("zip")
}

/// 生成缓存文件名（root+path 的简单哈希）
fn cache_key(root: &str, path: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    root.hash(&mut hasher);
    path.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

/// 递归将目录写入 ZipWriter
fn add_dir_to_zip<W: Write + std::io::Seek>(
    zw: &mut ZipWriter<W>,
    dir_path: &Path,
    prefix: &str,
    allow_hidden: bool,
) -> std::io::Result<u64> {
    let mut total_size: u64 = 0;
    let options = FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);

    for entry in WalkDir::new(dir_path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        let name = path.strip_prefix(dir_path).unwrap_or(path);
        let name_str = name.to_string_lossy().replace('\\', "/");
        if name_str.is_empty() {
            continue;
        }
        let full_name = if prefix.is_empty() {
            name_str.clone()
        } else {
            format!("{}/{}", prefix, name_str)
        };

        if path.is_dir() {
            let dir_name = if full_name.ends_with('/') {
                full_name
            } else {
                full_name + "/"
            };
            zw.add_directory(dir_name, options)?;
        } else {
            if !allow_hidden {
                let parts: Vec<_> = name_str.split('/').collect();
                if parts.iter().any(|p| p.starts_with('.')) {
                    continue;
                }
            }
            zw.start_file(full_name, options)?;
            let mut f = std::fs::File::open(path)?;
            let written = std::io::copy(&mut f, zw)?;
            total_size += written;
        }
    }
    Ok(total_size)
}

/// 构建目录 ZIP 到指定路径，返回生成的 zip 文件大小
fn build_zip(
    dir_path: &Path,
    out_path: &Path,
    archive_name: &str,
    allow_hidden: bool,
) -> std::io::Result<u64> {
    let file = std::fs::File::create(out_path)?;
    let mut zw = ZipWriter::new(file);
    add_dir_to_zip(&mut zw, dir_path, archive_name, allow_hidden)?;
    zw.finish()?;
    Ok(std::fs::metadata(out_path)?.len())
}

/// 目录 ZIP 下载 API
pub async fn serve_zip(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<ZipQuery>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &query.root, &headers, query.code.as_ref()) {
        return resp;
    }
    let (base_path, _base_is_dir) = match resolve_root_base(&state, &query.root) {
        Some(p) => p,
        None => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "共享目录或虚拟挂载不存在"})),
            )
                .into_response()
        }
    };

    let full_path = match path_utils::resolve_within_root(&base_path, &query.path) {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({"error": "路径无效"})),
            )
                .into_response()
        }
    };

    if !full_path.exists() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"error": "路径不存在"})),
        )
            .into_response();
    }

    if !full_path.is_dir() {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({"error": "只能打包目录"})),
        )
            .into_response();
    }

    // 权限校验：目录打包下载权限
    if let Some(perms) = get_root_permissions(&state, &query.root) {
        if !perms.dir_download {
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({"error": "无目录打包下载权限"})),
            )
                .into_response();
        }
    }

    let archive_name: String = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let cache_dir = zip_cache_dir();
    let key = cache_key(&query.root, &query.path);
    let cache_path = cache_dir.join(format!("{}.zip", key));
    const CACHE_THRESHOLD: u64 = 1024 * 1024 * 1024; // 1GB

    let zip_path = tokio::task::spawn_blocking({
        let full_path = full_path.clone();
        let cache_path = cache_path.clone();
        let cache_dir = cache_dir.clone();
        let archive_name = archive_name.clone();
        let key = key.clone();
        let allow_hidden = state.config.server.allow_hidden;
        move || {
            std::fs::create_dir_all(&cache_dir).ok();
            let use_cache = cache_path.exists();
            let path_to_serve = if use_cache {
                cache_path.clone()
            } else {
                let temp_path = cache_dir.join(format!("{}.tmp", key));
                match build_zip(
                    &full_path,
                    &temp_path,
                    &archive_name,
                    allow_hidden,
                ) {
                    Ok(size) => {
                        if size < CACHE_THRESHOLD {
                            let _ = std::fs::rename(&temp_path, &cache_path);
                            cache_path
                        } else {
                            temp_path
                        }
                    }
                    Err(e) => return Err(e.to_string()),
                }
            };
            Ok(path_to_serve)
        }
    })
    .await
    .map_err(|e| e.to_string());

    let zip_path = match zip_path {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({"error": format!("打包失败: {}", e)})),
            )
                .into_response()
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };

    let filename = format!("{}.zip", archive_name);
    match tokio::fs::read(&zip_path).await {
        Ok(data) => {
            let mut res = Response::new(Body::from(data));
            res.headers_mut().insert(
                header::CONTENT_TYPE,
                "application/zip".parse().unwrap(),
            );
            res.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", filename)
                    .parse()
                    .unwrap(),
            );
            res
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({"error": "无法读取打包文件"})),
        )
            .into_response(),
    }
}

/// 清除 ZIP 缓存（供管理端调用）
pub fn clear_zip_cache() -> std::io::Result<()> {
    let cache_dir = zip_cache_dir();
    if cache_dir.exists() {
        std::fs::remove_dir_all(&cache_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
    }
    Ok(())
}
