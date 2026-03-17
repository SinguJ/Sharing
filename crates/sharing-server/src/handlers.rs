//! 请求处理器

use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sharing_core::{
    path::path_utils,
    Config, SharedDir,
};

/// 服务状态
#[derive(Clone)]
pub struct ServerState {
    pub config: Config,
}

/// 目录列表 API 查询参数
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    /// 共享目录索引或别名
    pub root: String,
    /// 相对路径
    pub path: Option<String>,
}

/// 文件下载 API 查询参数
#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub root: String,
    pub path: String,
}

/// 共享根目录信息
#[derive(serde::Serialize)]
pub struct RootInfo {
    pub index: usize,
    pub alias: Option<String>,
}

/// 目录条目（返回给前端）
#[derive(serde::Serialize)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub modified: Option<String>,
}

/// 目录列表响应
#[derive(serde::Serialize)]
pub struct ListResponse {
    pub path: String,
    pub entries: Vec<DirEntry>,
}

/// 获取可用共享根目录列表
pub async fn list_roots(State(state): State<ServerState>) -> impl IntoResponse {
    let roots: Vec<RootInfo> = state
        .config
        .shared_dirs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.enabled)
        .map(|(i, d)| RootInfo {
            index: i,
            alias: d.alias.clone(),
        })
        .collect();
    axum::Json(roots)
}

/// 获取共享目录（通过索引或别名）
fn get_shared_dir<'a>(state: &'a ServerState, root: &str) -> Option<&'a SharedDir> {
    let dirs = &state.config.shared_dirs;

    // 尝试按索引（相对于 shared_dirs 列表）
    if let Ok(idx) = root.parse::<usize>() {
        if let Some(d) = dirs.get(idx) {
            if d.enabled {
                return Some(d);
            }
        }
        return None;
    }

    // 尝试按别名
    dirs.iter().find(|d| d.enabled && d.alias.as_deref() == Some(root))
}

/// 目录列表 API
pub async fn list_dir(
    State(state): State<ServerState>,
    Query(query): Query<ListQuery>,
) -> impl IntoResponse {
    let shared = match get_shared_dir(&state, &query.root) {
        Some(s) => s,
        None => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "共享目录不存在"})),
            )
        }
    };

    let base_path = shared.path.clone();
    let sub_path = query.path.unwrap_or_default();
    let sub_path = sub_path.trim_start_matches('/');

    let full_path = if sub_path.is_empty() {
        base_path.clone()
    } else {
        base_path.join(sub_path)
    };

    if !full_path.exists() {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "路径不存在"})),
            );
    }

    if !full_path.is_dir() {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({"error": "不是目录"})),
            );
    }

    let allow_hidden = state.config.server.allow_hidden;

    let mut entries = Vec::new();
    match std::fs::read_dir(&full_path) {
        Ok(rd) => {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !allow_hidden && name.starts_with('.') {
                    continue;
                }
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                let size = meta.as_ref().and_then(|m| if m.is_file() { Some(m.len()) } else { None });
                let modified = meta.and_then(|m| m.modified().ok()).map(|t| {
                    chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339()
                });

                let rel_path = if sub_path.is_empty() {
                    name.clone()
                } else {
                    format!("{}/{}", sub_path, name)
                };

                entries.push(DirEntry {
                    name,
                    path: rel_path,
                    is_dir,
                    size,
                    modified: modified.map(|s| s.to_string()),
                });
            }
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({"error": "无法读取目录"})),
            )
        }
    }

    // 排序：目录在前，按名称
    entries.sort_by(|a, b| {
        match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });

    let path_display = if sub_path.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", sub_path)
    };

    (
        StatusCode::OK,
        axum::Json(serde_json::to_value(ListResponse {
            path: path_display,
            entries,
        }).unwrap()),
    )
}

/// 文件下载 API
pub async fn serve_file(
    State(state): State<ServerState>,
    Query(query): Query<FileQuery>,
) -> Response {
    let shared = match get_shared_dir(&state, &query.root) {
        Some(s) => s,
        None => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "共享目录不存在"})),
            )
                .into_response()
        }
    };

    let full_path = match path_utils::resolve_within_root(&shared.path, &query.path) {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({"error": "路径无效"})),
            )
                .into_response()
        }
    };

    if !full_path.exists() || full_path.is_dir() {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "文件不存在"})),
            )
                .into_response();
    }

    let filename = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");

    let mime = mime_guess::from_path(&full_path)
        .first_raw()
        .unwrap_or("application/octet-stream");

    match tokio::fs::read(&full_path).await {
        Ok(data) => {
            let mut res = Response::new(Body::from(data));
            res.headers_mut().insert(
                header::CONTENT_TYPE,
                mime.parse().unwrap_or_else(|_| "application/octet-stream".parse().unwrap()),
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
            axum::Json(serde_json::json!({"error": "无法读取文件"})),
        )
            .into_response(),
    }
}
