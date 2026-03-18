//! RESTful items API：/api/roots/{root}/items
//!
//! 支持 GET（列表/元数据）、POST（上传/copy/mkdir/touch）、PATCH（重命名/移动）、DELETE。

use axum::{
    body::Body,
    extract::{Json, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use mime_guess;
use serde::Deserialize;

use crate::file_ops_handler::check_preview_ext;
use crate::handlers::{check_access_code, resolve_root_path, ServerState};
use crate::vfs::{list_dir as vfs_list_dir, resolve_path};
use crate::zip_handler;
use std::path::Path as StdPath;

/// Items 查询参数
#[derive(Debug, Deserialize)]
pub struct ItemsQuery {
    pub path: Option<String>,
}

/// PATCH 查询参数（from, to, overwrite?）
#[derive(Debug, Deserialize)]
pub struct PatchQuery {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub overwrite: bool,
}

/// POST JSON Body：copy / mkdir / touch
#[derive(Debug, Deserialize)]
#[serde(tag = "action")]
pub enum PostJsonBody {
    #[serde(rename = "copy")]
    Copy { source_path: String },
    #[serde(rename = "mkdir")]
    Mkdir { folder_name: String },
    #[serde(rename = "touch")]
    Touch { file_name: String },
}

fn normalize_path(path: &str) -> String {
    let s = path.trim().trim_start_matches('/');
    if s.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", s.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/"))
    }
}

fn json_err(status: StatusCode, msg: &str) -> Response {
    (
        status,
        axum::Json(serde_json::json!({"error": msg})),
    )
        .into_response()
}

/// GET /api/roots/{root}/items - 目录列表或文件元数据
pub async fn get_items(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return resp;
    }

    let allow_hidden = state.config.server.allow_hidden;

    if let Some(entries) = vfs_list_dir(&state.config, &root, &path, allow_hidden) {
        let dir_entries: Vec<serde_json::Value> = entries
            .into_iter()
            .map(|e| {
                serde_json::json!({
                    "type": if e.is_dir { "directory" } else { "file" },
                    "name": e.name,
                    "path": e.path,
                    "size": e.size,
                    "modified": e.modified,
                })
            })
            .collect();
        return (
            StatusCode::OK,
            axum::Json(serde_json::json!({
                "type": "directory",
                "path": path,
                "children": dir_entries,
            })),
        )
            .into_response();
    }

    if let Some(r) = resolve_path(&state.config, &root, &path) {
        if !r.is_dir {
            let name = r.real_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string();
            let size = std::fs::metadata(&r.real_path).ok().map(|m| m.len());
            let modified = std::fs::metadata(&r.real_path)
                .ok()
                .and_then(|m| m.modified().ok())
                .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
            return (
                StatusCode::OK,
                axum::Json(serde_json::json!({
                    "type": "file",
                    "name": name,
                    "path": path,
                    "size": size,
                    "modified": modified,
                })),
            )
                .into_response();
        }
    }

    json_err(StatusCode::NOT_FOUND, "路径不存在")
}

/// HEAD /api/roots/{root}/items - 仅元数据（Header）
pub async fn head_items(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return resp;
    }

    if let Some(r) = resolve_path(&state.config, &root, &path) {
        let mut res = Response::new(Body::empty());
        res.headers_mut()
            .insert("X-Item-Type", if r.is_dir { "directory" } else { "file" }.parse().unwrap());
        if !r.is_dir {
            if let Ok(m) = std::fs::metadata(&r.real_path) {
                res.headers_mut()
                    .insert("Content-Length", m.len().to_string().parse().unwrap());
            }
        }
        return (StatusCode::OK, res).into_response();
    }

    json_err(StatusCode::NOT_FOUND, "路径不存在")
}

/// POST /api/roots/{root}/items - JSON 操作 copy/mkdir/touch
pub async fn post_items_json(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<std::collections::HashMap<String, String>>,
    Json(body): Json<PostJsonBody>,
) -> Response {
    let path = normalize_path(&query.get("path").map(|s| s.as_str()).unwrap_or(""));

    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return resp;
    }

    let (target_dir, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "目标路径不存在"),
    };
    if !target_dir.is_dir() {
        return json_err(StatusCode::BAD_REQUEST, "目标不是目录");
    }

    match body {
        PostJsonBody::Copy { source_path } => {
            if !perms.upload {
                return json_err(StatusCode::FORBIDDEN, "无上传权限");
            }
            let src_norm = normalize_path(&source_path);
            let (src_real, _) = match resolve_root_path(&state, &root, &src_norm) {
                Some(p) => p,
                None => return json_err(StatusCode::NOT_FOUND, "源路径不存在"),
            };
            if !src_real.exists() {
                return json_err(StatusCode::NOT_FOUND, "源路径不存在");
            }
            let name = src_real.file_name().and_then(|n| n.to_str()).unwrap_or("copy");
            let dest = target_dir.join(name);
            if dest.exists() {
                return json_err(StatusCode::CONFLICT, "目标已存在，请使用 overwrite=true");
            }
            if src_real.is_dir() {
                if let Err(e) = copy_dir_recursive(&src_real, &dest) {
                    return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("复制失败: {}", e));
                }
            } else {
                if let Err(e) = std::fs::copy(&src_real, &dest) {
                    return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("复制失败: {}", e));
                }
            }
        }
        PostJsonBody::Mkdir { folder_name } => {
            if !perms.upload && !perms.dir_upload {
                return json_err(StatusCode::FORBIDDEN, "无创建目录权限");
            }
            let safe = StdPath::new(&folder_name)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if safe.is_empty() || safe.contains("..") || safe.contains('/') {
                return json_err(StatusCode::BAD_REQUEST, "目录名无效");
            }
            let dest = target_dir.join(&safe);
            if dest.exists() {
                return json_err(StatusCode::CONFLICT, "目录已存在");
            }
            if let Err(e) = std::fs::create_dir(&dest) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("创建失败: {}", e));
            }
        }
        PostJsonBody::Touch { file_name } => {
            if !perms.upload {
                return json_err(StatusCode::FORBIDDEN, "无创建文件权限");
            }
            let safe = StdPath::new(&file_name)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if safe.is_empty() || safe.contains("..") || safe.contains('/') {
                return json_err(StatusCode::BAD_REQUEST, "文件名无效");
            }
            let dest = target_dir.join(&safe);
            if dest.exists() {
                return json_err(StatusCode::CONFLICT, "文件已存在");
            }
            if let Err(e) = std::fs::File::create(&dest) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("创建失败: {}", e));
            }
        }
    }

    (
        StatusCode::OK,
        axum::Json(serde_json::json!({"ok": true})),
    )
        .into_response()
}

fn copy_dir_recursive(src: &StdPath, dest: &StdPath) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let ty = e.file_type()?;
        let dst = dest.join(e.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&e.path(), &dst)?;
        } else {
            std::fs::copy(&e.path(), &dst)?;
        }
    }
    Ok(())
}

/// PATCH /api/roots/{root}/items - 重命名或移动
pub async fn patch_items(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<PatchQuery>,
) -> Response {
    let from_norm = normalize_path(&query.from);
    let to_norm = normalize_path(&query.to);
    if from_norm == to_norm {
        return json_err(StatusCode::BAD_REQUEST, "源与目标相同");
    }

    if headers.get("X-Access-Code").is_some() || headers.get("X-Access-Code-Target").is_some() {
        if let Err(resp) = crate::access::verify_access_patch(
            &state.config,
            &root,
            &from_norm,
            &to_norm,
            &headers,
        ) {
            return resp;
        }
    } else {
        if let Err(resp) = check_access_code(&state, &root, &from_norm, &headers, None) {
            return resp;
        }
    }

    let (full_path, perms) = match resolve_root_path(&state, &root, &from_norm) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "源路径不存在"),
    };
    if !perms.rename && !perms.r#move {
        return json_err(StatusCode::FORBIDDEN, "无重命名或移动权限");
    }

    let (target_path, _) = match resolve_root_path(&state, &root, &to_norm) {
        Some(p) => p,
        None => return json_err(StatusCode::FORBIDDEN, "目标路径无效"),
    };

    if !full_path.exists() {
        return json_err(StatusCode::NOT_FOUND, "源路径不存在");
    }
    if full_path.is_dir() && target_path.starts_with(&full_path) {
        return json_err(StatusCode::BAD_REQUEST, "不能移动到自身子目录");
    }
    if target_path.exists() && !query.overwrite {
        return json_err(StatusCode::CONFLICT, "目标已存在，请使用 overwrite=true");
    }

    let target_parent = target_path.parent().unwrap_or(&full_path);
    if !target_parent.exists() {
        if let Err(e) = std::fs::create_dir_all(target_parent) {
            return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("创建目标目录失败: {}", e));
        }
    }

    if target_path.exists() {
        let _ = std::fs::remove_dir_all(&target_path).or_else(|_| std::fs::remove_file(&target_path));
    }

    if let Err(e) = std::fs::rename(&full_path, &target_path) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("操作失败: {}", e));
    }

    (
        StatusCode::OK,
        axum::Json(serde_json::json!({"ok": true})),
    )
        .into_response()
}

/// DELETE /api/roots/{root}/items
pub async fn delete_items(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return resp;
    }

    let (full_path, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "路径不存在"),
    };
    if !perms.delete {
        return json_err(StatusCode::FORBIDDEN, "无删除权限");
    }
    if !full_path.exists() {
        return json_err(StatusCode::NOT_FOUND, "路径不存在");
    }

    let result = if full_path.is_dir() {
        std::fs::remove_dir_all(&full_path)
    } else {
        std::fs::remove_file(&full_path)
    };

    match result {
        Ok(_) => (
            StatusCode::OK,
            axum::Json(serde_json::json!({"ok": true})),
        )
            .into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("删除失败: {}", e)),
    }
}

/// GET /api/roots/{root}/items/content - 下载（文件流式或目录 ZIP）
pub async fn get_items_content(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return resp;
    }

    let (full_path, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "路径不存在"),
    };

    if !full_path.exists() {
        return json_err(StatusCode::NOT_FOUND, "路径不存在");
    }

    if full_path.is_dir() {
        if !perms.dir_download {
            return json_err(StatusCode::FORBIDDEN, "无目录打包下载权限");
        }
        let zip_query = zip_handler::ZipQuery {
            root: root.clone(),
            path: path.clone(),
            code: None,
        };
        return zip_handler::serve_zip(State(state), headers, Query(zip_query)).await;
    }

    if !perms.download {
        return json_err(StatusCode::FORBIDDEN, "无下载权限");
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
                format!("attachment; filename=\"{}\"", filename).parse().unwrap(),
            );
            res
        }
        Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, "无法读取文件"),
    }
}

/// GET /api/roots/{root}/items/preview - 预览（inline）
pub async fn get_items_preview(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return resp;
    }

    let (full_path, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "路径不存在"),
    };

    if !full_path.exists() || full_path.is_dir() {
        return json_err(StatusCode::NOT_FOUND, "文件不存在");
    }
    if !perms.preview {
        return json_err(StatusCode::FORBIDDEN, "无预览权限");
    }
    let filename = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if !check_preview_ext(&perms, filename) {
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
