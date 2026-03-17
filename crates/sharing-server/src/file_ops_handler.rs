//! 文件操作 API：删除、重命名、移动与预览
//!
//! 需校验对应权限（delete、rename、move、preview）及 preview_extensions 白名单。

use axum::{
    body::Body,
    extract::{Json, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sharing_core::path::path_utils;
use std::path::Path;

use crate::handlers::{check_access_code, get_root_permissions, resolve_root_base, ServerState};

/// 删除请求体
#[derive(Debug, Deserialize)]
pub struct DeleteBody {
    pub root: String,
    pub path: String,
    #[serde(default)]
    pub code: Option<String>,
}

/// 重命名请求体
#[derive(Debug, Deserialize)]
pub struct RenameBody {
    pub root: String,
    pub path: String,
    pub new_name: String,
    #[serde(default)]
    pub code: Option<String>,
}

/// 移动请求体
#[derive(Debug, Deserialize)]
pub struct MoveBody {
    pub root: String,
    pub path: String,
    pub target: String,
    #[serde(default)]
    pub code: Option<String>,
}

/// 预览查询参数（与文件下载类似）
#[derive(Debug, Deserialize)]
pub struct PreviewQuery {
    pub root: String,
    pub path: String,
    #[serde(default)]
    pub code: Option<String>,
}

/// 检查扩展名是否在预览白名单内
fn check_preview_ext(perms: &sharing_core::DirPermissions, filename: &str) -> bool {
    let ext = filename
        .rsplit('.')
        .next()
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let Some(ref allowed) = perms.preview_extensions else {
        return false;
    };
    if allowed.is_empty() {
        return false;
    }
    allowed.iter().any(|e| e.to_lowercase() == ext)
}

fn json_ok() -> Response {
    (
        StatusCode::OK,
        axum::Json(serde_json::json!({"ok": true})),
    )
        .into_response()
}

fn json_err(status: StatusCode, msg: &str) -> Response {
    (
        status,
        axum::Json(serde_json::json!({"error": msg})),
    )
        .into_response()
}

/// 删除 API：POST /api/delete
pub async fn delete_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(body): Json<DeleteBody>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &body.root, &headers, body.code.as_ref()) {
        return resp;
    }
    let (base_path, _) = match resolve_root_base(&state, &body.root) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "共享目录或虚拟挂载不存在"),
    };
    if let Some(perms) = get_root_permissions(&state, &body.root) {
        if !perms.delete {
            return json_err(StatusCode::FORBIDDEN, "无删除权限");
        }
    } else {
        return json_err(StatusCode::FORBIDDEN, "无删除权限");
    }

    let full_path = match path_utils::resolve_within_root(&base_path, &body.path) {
        Ok(p) => p,
        Err(_) => return json_err(StatusCode::FORBIDDEN, "路径无效"),
    };
    if !full_path.exists() {
        return json_err(StatusCode::NOT_FOUND, "路径不存在");
    }

    let result = if full_path.is_dir() {
        std::fs::remove_dir_all(&full_path)
    } else {
        std::fs::remove_file(&full_path)
    };

    match result {
        Ok(_) => json_ok(),
        Err(e) => json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("删除失败: {}", e),
        ),
    }
}

/// 重命名 API：POST /api/rename
pub async fn rename_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(body): Json<RenameBody>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &body.root, &headers, body.code.as_ref()) {
        return resp;
    }
    let (base_path, _) = match resolve_root_base(&state, &body.root) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "共享目录或虚拟挂载不存在"),
    };
    if let Some(perms) = get_root_permissions(&state, &body.root) {
        if !perms.rename {
            return json_err(StatusCode::FORBIDDEN, "无重命名权限");
        }
    } else {
        return json_err(StatusCode::FORBIDDEN, "无重命名权限");
    }

    let full_path = match path_utils::resolve_within_root(&base_path, &body.path) {
        Ok(p) => p,
        Err(_) => return json_err(StatusCode::FORBIDDEN, "路径无效"),
    };
    if !full_path.exists() {
        return json_err(StatusCode::NOT_FOUND, "路径不存在");
    }

    let safe_new = Path::new(&body.new_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    if safe_new.is_empty() || safe_new.contains("..") || safe_new.contains('/') || safe_new.contains('\\') {
        return json_err(StatusCode::BAD_REQUEST, "新名称无效");
    }

    let parent = full_path.parent().unwrap_or(&base_path);
    let dest = parent.join(&safe_new);

    if dest.exists() {
        return json_err(StatusCode::CONFLICT, "目标名称已存在");
    }

    match std::fs::rename(&full_path, &dest) {
        Ok(_) => json_ok(),
        Err(e) => json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("重命名失败: {}", e),
        ),
    }
}

/// 移动 API：POST /api/move
pub async fn move_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Json(body): Json<MoveBody>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &body.root, &headers, body.code.as_ref()) {
        return resp;
    }
    let (base_path, _) = match resolve_root_base(&state, &body.root) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "共享目录或虚拟挂载不存在"),
    };
    if let Some(perms) = get_root_permissions(&state, &body.root) {
        if !perms.r#move {
            return json_err(StatusCode::FORBIDDEN, "无移动权限");
        }
    } else {
        return json_err(StatusCode::FORBIDDEN, "无移动权限");
    }

    let full_path = match path_utils::resolve_within_root(&base_path, &body.path) {
        Ok(p) => p,
        Err(_) => return json_err(StatusCode::FORBIDDEN, "路径无效"),
    };
    let target_path = match path_utils::resolve_within_root(&base_path, &body.target.trim_start_matches('/')) {
        Ok(p) => p,
        Err(_) => return json_err(StatusCode::FORBIDDEN, "目标路径无效"),
    };
    if !full_path.exists() {
        return json_err(StatusCode::NOT_FOUND, "路径不存在");
    }
    if full_path == target_path {
        return json_err(StatusCode::BAD_REQUEST, "源与目标相同");
    }

    if target_path.starts_with(&full_path) && full_path.is_dir() {
        return json_err(StatusCode::BAD_REQUEST, "不能移动到自身子目录");
    }

    let target_parent = target_path.parent().unwrap_or(&base_path);
    if !target_parent.exists() {
        if let Err(e) = std::fs::create_dir_all(target_parent) {
            return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("创建目标目录失败: {}", e));
        }
    }

    if target_path.exists() {
        return json_err(StatusCode::CONFLICT, "目标位置已存在同名项");
    }

    match std::fs::rename(&full_path, &target_path) {
        Ok(_) => json_ok(),
        Err(e) => json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("移动失败: {}", e),
        ),
    }
}

/// 预览 API：GET /api/preview（内联展示，支持代码与图片）
pub async fn serve_preview(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<PreviewQuery>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &query.root, &headers, query.code.as_ref()) {
        return resp;
    }
    let (base_path, _) = match resolve_root_base(&state, &query.root) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "共享目录或虚拟挂载不存在"),
    };

    let full_path = match path_utils::resolve_within_root(&base_path, &query.path) {
        Ok(p) => p,
        Err(_) => return json_err(StatusCode::FORBIDDEN, "路径无效"),
    };

    if !full_path.exists() || full_path.is_dir() {
        return json_err(StatusCode::NOT_FOUND, "文件不存在");
    }

    let perms = match get_root_permissions(&state, &query.root) {
        Some(p) => p,
        None => return json_err(StatusCode::FORBIDDEN, "无预览权限"),
    };
    if !perms.preview {
        return json_err(StatusCode::FORBIDDEN, "无预览权限");
    }
    let filename = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if !check_preview_ext(perms, filename) {
        return json_err(StatusCode::FORBIDDEN, "该文件类型不允许预览");
    }

    let mime = mime_guess::from_path(&full_path)
        .first_raw()
        .unwrap_or("text/plain");

    match tokio::fs::read(&full_path).await {
        Ok(data) => {
            let mut res = Response::new(Body::from(data));
            res.headers_mut().insert(
                header::CONTENT_TYPE,
                mime.parse().unwrap_or_else(|_| "text/plain".parse().unwrap()),
            );
            res.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{}\"", filename).parse().unwrap(),
            );
            res
        }
        Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, "无法读取文件"),
    }
}
