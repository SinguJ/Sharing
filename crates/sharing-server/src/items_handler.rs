//! RESTful items API：/api/roots/{root}/items
//!
//! GET（列表/元数据）、HEAD（仅元数据）、POST（上传/ZIP解压/copy/mkdir/touch）、PATCH（重命名/移动）、DELETE。
//! POST 支持 application/json（copy/mkdir/touch）或 multipart/form-data（file + extract?）。

use axum::{
    body::{self, Body},
    extract::{FromRequest, Json, Multipart, Path, Query, Request, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::path::Path as StdPath;
use std::time::{Duration, Instant};
use tokio_util::io::ReaderStream;

use crate::handlers::{check_access_code, resolve_root_path, ContentDownloadGrant, ServerState};
use crate::vfs::{
    collect_access_gate_paths, is_virtual_dir, list_dir as vfs_list_dir, resolve_path,
};
use crate::zip_handler;

/// 响应头：标明预览响应是直通原文件还是经服务端适配（转码/解码等）
pub const X_PREVIEW_STRATEGY: &str = "X-Preview-Strategy";

/// Items 查询参数
#[derive(Debug, Deserialize)]
pub struct ItemsQuery {
    pub path: Option<String>,
    /// 一次性下载凭证（与 `POST .../content-grant` 配套，用于原生超链流式下载）
    pub grant: Option<String>,
}

/// POST `content-grant` 请求体：要下载的虚拟路径（目录则打包 ZIP）
#[derive(Debug, Deserialize)]
pub struct ContentGrantBody {
    pub path: String,
}

/// 下载凭证有效期（与 `get_items_content` 校验一致）
const CONTENT_GRANT_TTL: Duration = Duration::from_secs(120);

/// GET `/items/preview` 专用查询：`path` 与可选 `mode`（默认直通字节流）
#[derive(Debug, Deserialize)]
pub struct PreviewQuery {
    pub path: Option<String>,
    /// `passthrough`（默认）：原样传输；`adapt`：预留服务端转码/解码，未实现时返回 501
    #[serde(default)]
    pub mode: PreviewMode,
}

/// 预览模式：与查询参数 `mode` 小写字符串对应
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewMode {
    /// 在线预览的数据传输：inline + 原始字节（或流式等价）
    #[default]
    Passthrough,
    /// 服务端将前端不友好的格式转为可展示流（当前未实现）
    Adapt,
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
        format!(
            "/{}",
            s.split('/')
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("/")
        )
    }
}

fn json_err(status: StatusCode, msg: &str) -> Response {
    (status, axum::Json(serde_json::json!({"error": msg}))).into_response()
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
        return *resp;
    }

    if let Some(entries) = vfs_list_dir(&state.config, &root, &path) {
        let dir_entries: Vec<serde_json::Value> = entries
            .into_iter()
            .map(|e| {
                // 目录：标注访问码链，供前端显示锁/解锁与淡黄底
                let (access_code_required, protected_mount_paths) = if e.is_dir {
                    let pnorm = normalize_path(&e.path);
                    // 与 X-Access-Code 门链一致：含 VFS 根门 "/" 及路径上各挂载门
                    match collect_access_gate_paths(&state.config, &root, &pnorm) {
                        Some(pm) if !pm.is_empty() => (true, pm),
                        _ => (false, Vec::<String>::new()),
                    }
                } else {
                    (false, Vec::new())
                };
                serde_json::json!({
                    "type": if e.is_dir { "directory" } else { "file" },
                    "name": e.name,
                    "path": e.path,
                    "size": e.size,
                    "modified": e.modified,
                    "access_code_required": access_code_required,
                    "protected_mount_paths": protected_mount_paths,
                })
            })
            .collect();
        // 目录 name：取 path 最后一段，根目录为 "/" 时 name 为空字符串（方案约定）
        let dir_name = path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string();
        return (
            StatusCode::OK,
            axum::Json(serde_json::json!({
                "type": "directory",
                "name": dir_name,
                "path": path,
                "children": dir_entries,
            })),
        )
            .into_response();
    }

    if let Some(r) = resolve_path(&state.config, &root, &path) {
        if !r.is_dir {
            let name = r
                .real_path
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
        return *resp;
    }

    if let Some(r) = resolve_path(&state.config, &root, &path) {
        let mut res = Response::new(Body::empty());
        res.headers_mut().insert(
            "X-Item-Type",
            if r.is_dir { "directory" } else { "file" }.parse().unwrap(),
        );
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

/// 检查上传扩展名是否允许
fn check_upload_ext(
    allowed: Option<&Vec<String>>,
    denied: Option<&Vec<String>>,
    filename: &str,
) -> bool {
    let ext = filename
        .rsplit('.')
        .next()
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if let Some(allowed) = allowed {
        if !allowed.is_empty() && !allowed.iter().any(|e| e.to_lowercase() == ext) {
            return false;
        }
    }
    if let Some(denied) = denied {
        if denied.iter().any(|e| e.to_lowercase() == ext) {
            return false;
        }
    }
    true
}

async fn extract_multipart_string(mp: &mut Multipart, name: &str) -> Option<String> {
    while let Ok(Some(field)) = mp.next_field().await {
        if field.name() == Some(name) {
            if let Ok(t) = field.text().await {
                return Some(t);
            }
        }
    }
    None
}

/// 检查扩展名是否允许预览：与 `upload_allowed_ext` 一致，`None` 或空列表表示**不限制**。
fn check_preview_ext(perms: &sharing_core::DirPermissions, filename: &str) -> bool {
    let ext = filename
        .rsplit('.')
        .next()
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let Some(ref allowed) = perms.preview_extensions else {
        return true;
    };
    if allowed.is_empty() {
        return true;
    }
    !ext.is_empty() && allowed.iter().any(|e| e.to_lowercase() == ext)
}

async fn extract_multipart_file(
    mp: &mut Multipart,
    name: &str,
) -> (Option<Vec<u8>>, Option<String>) {
    while let Ok(Some(field)) = mp.next_field().await {
        if field.name() == Some(name) {
            let filename = field.file_name().map(String::from);
            if let Ok(data) = field.bytes().await {
                return (Some(data.to_vec()), filename);
            }
        }
    }
    (None, None)
}

/// POST /api/roots/{root}/items - 根据 Content-Type 分发：JSON（copy/mkdir/touch）或 Multipart（上传/ZIP解压）
pub async fn post_items(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<std::collections::HashMap<String, String>>,
    request: Request,
) -> Response {
    let path = normalize_path(query.get("path").map(|s| s.as_str()).unwrap_or(""));
    let content_type = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();

    if content_type.contains("application/json") {
        let overwrite = query
            .get("overwrite")
            .map(|s| s == "true" || s == "1")
            .unwrap_or(false);
        let (_, req_body) = request.into_parts();
        const MAX_JSON: usize = 1024 * 1024; // 1MB
        let bytes = match body::to_bytes(req_body, MAX_JSON).await {
            Ok(b) => b,
            Err(_) => return json_err(StatusCode::BAD_REQUEST, "请求体读取失败"),
        };
        let body: PostJsonBody = match serde_json::from_slice(&bytes) {
            Ok(b) => b,
            Err(_) => return json_err(StatusCode::BAD_REQUEST, "无效的 JSON"),
        };
        return post_items_json_impl(state, root, headers, path, body, overwrite).await;
    }

    if content_type.contains("multipart/form-data") {
        let (parts, req_body) = request.into_parts();
        let req = Request::from_parts(parts, req_body);
        let multipart = match Multipart::from_request(req, &state).await {
            Ok(m) => m,
            Err(_) => return json_err(StatusCode::BAD_REQUEST, "无效的 multipart"),
        };
        return post_items_multipart_impl(State(state), root, headers, path, query, multipart)
            .await;
    }

    json_err(
        StatusCode::BAD_REQUEST,
        "需要 application/json 或 multipart/form-data",
    )
}

async fn post_items_multipart_impl(
    State(state): State<ServerState>,
    root: String,
    headers: HeaderMap,
    path: String,
    query: std::collections::HashMap<String, String>,
    mut multipart: Multipart,
) -> Response {
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return *resp;
    }

    let overwrite = query
        .get("overwrite")
        .map(|s| s == "true" || s == "1")
        .unwrap_or(false);

    let (file_data, filename) = extract_multipart_file(&mut multipart, "file").await;
    let extract = extract_multipart_string(&mut multipart, "extract")
        .await
        .map(|s| s == "true" || s == "1")
        .unwrap_or(false);

    let (target_dir, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => {
            if is_virtual_dir(&state.config, &root, &path) {
                return json_err(StatusCode::FORBIDDEN, "虚拟目录不可作为上传或操作目标");
            }
            return json_err(StatusCode::NOT_FOUND, "目标路径不存在");
        }
    };

    if !target_dir.is_dir() || !target_dir.exists() {
        return json_err(StatusCode::NOT_FOUND, "目标目录不存在");
    }

    let (file_data, filename) = match (file_data, filename) {
        (Some(d), f) if !d.is_empty() => (d, f.unwrap_or_else(|| "upload".to_string())),
        _ => return json_err(StatusCode::BAD_REQUEST, "缺少 file 字段"),
    };

    if extract {
        // ZIP 解压（目录上传）
        if !perms.dir_upload {
            return json_err(StatusCode::FORBIDDEN, "无目录上传权限");
        }
        let max_mb = perms.upload_max_file_mb.unwrap_or(0);
        if max_mb > 0 && file_data.len() as u64 > max_mb * 1024 * 1024 {
            return json_err(
                StatusCode::PAYLOAD_TOO_LARGE,
                &format!("ZIP 超过限制（最大 {} MB）", max_mb),
            );
        }
        let mut archive = match zip::ZipArchive::new(std::io::Cursor::new(file_data)) {
            Ok(a) => a,
            Err(e) => return json_err(StatusCode::BAD_REQUEST, &format!("无效的 ZIP: {}", e)),
        };
        for i in 0..archive.len() {
            let mut file = match archive.by_index(i) {
                Ok(f) => f,
                Err(e) => {
                    return json_err(StatusCode::BAD_REQUEST, &format!("ZIP 读取失败: {}", e))
                }
            };
            let name = match file.enclosed_name() {
                Some(n) => n.to_path_buf(),
                None => return json_err(StatusCode::BAD_REQUEST, "ZIP 包含非法路径"),
            };
            let out_path = target_dir.join(&name);
            if file.is_dir() {
                if let Err(e) = std::fs::create_dir_all(&out_path) {
                    return json_err(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &format!("创建目录失败: {}", e),
                    );
                }
            } else {
                if let Some(parent) = out_path.parent() {
                    if let Err(e) = std::fs::create_dir_all(parent) {
                        return json_err(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            &format!("创建父目录失败: {}", e),
                        );
                    }
                }
                let mut out = match std::fs::File::create(&out_path) {
                    Ok(f) => f,
                    Err(e) => {
                        return json_err(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            &format!("创建文件失败: {}", e),
                        );
                    }
                };
                if let Err(e) = std::io::copy(&mut file, &mut out) {
                    return json_err(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &format!("写入失败: {}", e),
                    );
                }
            }
        }
    } else {
        // 单文件上传
        if !perms.upload {
            return json_err(StatusCode::FORBIDDEN, "无文件上传权限");
        }
        if !check_upload_ext(
            perms.upload_allowed_ext.as_ref(),
            perms.upload_denied_ext.as_ref(),
            &filename,
        ) {
            return json_err(StatusCode::FORBIDDEN, "该文件类型不允许上传");
        }
        let max_mb = perms.upload_max_file_mb.unwrap_or(0);
        if max_mb > 0 && file_data.len() as u64 > max_mb * 1024 * 1024 {
            return json_err(
                StatusCode::PAYLOAD_TOO_LARGE,
                &format!("文件超过限制（最大 {} MB）", max_mb),
            );
        }
        let safe_name = StdPath::new(&filename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("upload")
            .to_string();
        let target_path = target_dir.join(&safe_name);
        if target_path.exists() && !overwrite {
            return json_err(
                StatusCode::CONFLICT,
                "目标文件已存在，请传 overwrite=true 覆盖",
            );
        }
        if let Err(e) = std::fs::write(&target_path, &file_data) {
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("写入失败: {}", e),
            );
        }
    }

    (StatusCode::OK, axum::Json(serde_json::json!({"ok": true}))).into_response()
}

async fn post_items_json_impl(
    state: ServerState,
    root: String,
    headers: HeaderMap,
    path: String,
    body: PostJsonBody,
    overwrite: bool,
) -> Response {
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return *resp;
    }

    let (target_dir, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => {
            if is_virtual_dir(&state.config, &root, &path) {
                return json_err(StatusCode::FORBIDDEN, "虚拟目录不可作为上传或操作目标");
            }
            return json_err(StatusCode::NOT_FOUND, "目标路径不存在");
        }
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
                None => {
                    if is_virtual_dir(&state.config, &root, &src_norm) {
                        return json_err(StatusCode::FORBIDDEN, "虚拟目录不可修改");
                    }
                    return json_err(StatusCode::NOT_FOUND, "源路径不存在");
                }
            };
            if !src_real.exists() {
                return json_err(StatusCode::NOT_FOUND, "源路径不存在");
            }
            let name = src_real
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("copy");
            let dest = target_dir.join(name);
            if dest.exists() && !overwrite {
                return json_err(
                    StatusCode::CONFLICT,
                    "目标已存在，请使用 overwrite=true 覆盖",
                );
            }
            if dest.exists() {
                let _ = if dest.is_dir() {
                    std::fs::remove_dir_all(&dest)
                } else {
                    std::fs::remove_file(&dest)
                };
            }
            if src_real.is_dir() {
                if let Err(e) = copy_dir_recursive(&src_real, &dest) {
                    return json_err(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &format!("复制失败: {}", e),
                    );
                }
            } else if let Err(e) = std::fs::copy(&src_real, &dest) {
                return json_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &format!("复制失败: {}", e),
                );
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
                return json_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &format!("创建失败: {}", e),
                );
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
                return json_err(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &format!("创建失败: {}", e),
                );
            }
        }
    }

    (StatusCode::OK, axum::Json(serde_json::json!({"ok": true}))).into_response()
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
            std::fs::copy(e.path(), &dst)?;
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
        if let Err(resp) =
            crate::access::verify_access_patch(&state.config, &root, &from_norm, &to_norm, &headers)
        {
            return *resp;
        }
    } else if let Err(resp) = check_access_code(&state, &root, &from_norm, &headers, None) {
        return *resp;
    }

    let (full_path, perms) = match resolve_root_path(&state, &root, &from_norm) {
        Some(p) => p,
        None => {
            if is_virtual_dir(&state.config, &root, &from_norm) {
                return json_err(StatusCode::FORBIDDEN, "虚拟目录不可修改");
            }
            return json_err(StatusCode::NOT_FOUND, "源路径不存在");
        }
    };
    if !perms.rename && !perms.r#move {
        return json_err(StatusCode::FORBIDDEN, "无重命名或移动权限");
    }

    let (target_path, _) = match resolve_root_path(&state, &root, &to_norm) {
        Some(p) => p,
        None => {
            if is_virtual_dir(&state.config, &root, &to_norm) {
                return json_err(StatusCode::FORBIDDEN, "虚拟目录不可作为操作目标");
            }
            return json_err(StatusCode::FORBIDDEN, "目标路径无效");
        }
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
            return json_err(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("创建目标目录失败: {}", e),
            );
        }
    }

    if target_path.exists() {
        let _ =
            std::fs::remove_dir_all(&target_path).or_else(|_| std::fs::remove_file(&target_path));
    }

    if let Err(e) = std::fs::rename(&full_path, &target_path) {
        return json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("操作失败: {}", e),
        );
    }

    (StatusCode::OK, axum::Json(serde_json::json!({"ok": true}))).into_response()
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
        return *resp;
    }

    let (full_path, perms) = match resolve_root_path(&state, &root, &path) {
        Some(p) => p,
        None => {
            if is_virtual_dir(&state.config, &root, &path) {
                return json_err(StatusCode::FORBIDDEN, "虚拟目录不可修改");
            }
            return json_err(StatusCode::NOT_FOUND, "路径不存在");
        }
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
        Ok(_) => (StatusCode::OK, axum::Json(serde_json::json!({"ok": true}))).into_response(),
        Err(e) => json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("删除失败: {}", e),
        ),
    }
}

/// POST /api/roots/{root}/items/content-grant — 换取短时 `grant`（经鉴权头校验后写入内存，单次消费）
pub async fn post_content_grant(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ContentGrantBody>,
) -> Response {
    let path = normalize_path(&body.path);
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return *resp;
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
    } else if !perms.download {
        return json_err(StatusCode::FORBIDDEN, "无下载权限");
    }

    let token = uuid::Uuid::new_v4().to_string();
    let grant = ContentDownloadGrant {
        normalized_vpath: path.clone(),
        created_at: Instant::now(),
    };
    state
        .content_download_grants
        .lock()
        .await
        .insert(token.clone(), grant);
    (
        StatusCode::OK,
        axum::Json(serde_json::json!({ "grant": token })),
    )
        .into_response()
}

/// GET /api/roots/{root}/items/content - 下载（文件流式或目录 ZIP）
pub async fn get_items_content(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<ItemsQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());

    let grant_ok = if let Some(raw) = query.grant.as_ref() {
        let g = raw.trim();
        if g.is_empty() {
            false
        } else {
            let mut map = state.content_download_grants.lock().await;
            match map.get(g) {
                Some(entry)
                    if entry.created_at.elapsed() <= CONTENT_GRANT_TTL
                        && entry.normalized_vpath == path =>
                {
                    map.remove(g);
                    true
                }
                _ => false,
            }
        }
    } else {
        false
    };

    if !grant_ok {
        if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
            return *resp;
        }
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
        return if grant_ok {
            zip_handler::serve_zip_trusted(State(state), headers, Query(zip_query)).await
        } else {
            zip_handler::serve_zip(State(state), headers, Query(zip_query)).await
        };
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
                mime.parse()
                    .unwrap_or_else(|_| "application/octet-stream".parse().unwrap()),
            );
            res.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", filename)
                    .parse()
                    .unwrap(),
            );
            res
        }
        Err(_) => json_err(StatusCode::INTERNAL_SERVER_ERROR, "无法读取文件"),
    }
}

/// GET /api/roots/{root}/items/preview — 在线预览数据接口
///
/// - 与 [`get_items_content`] 区分：本接口为 **inline** 呈现，校验 `preview` + `preview_extensions`；
///   content 为 **attachment** 下载，校验 `download`。
/// - 默认 **`mode=passthrough`**：不做内容变换，以流式 Body 传输原始文件字节（降低大文件内存占用）。
/// - **`mode=adapt`**：预留服务端解码/转码；当前未实现时返回 **501**。
pub async fn get_items_preview(
    State(state): State<ServerState>,
    Path(root): Path<String>,
    headers: HeaderMap,
    Query(query): Query<PreviewQuery>,
) -> Response {
    let path = normalize_path(&query.path.unwrap_or_default());
    if let Err(resp) = check_access_code(&state, &root, &path, &headers, None) {
        return *resp;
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
    let filename = full_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if !check_preview_ext(&perms, filename) {
        return json_err(StatusCode::FORBIDDEN, "该文件类型不允许预览");
    }

    if query.mode == PreviewMode::Adapt {
        return json_err(
            StatusCode::NOT_IMPLEMENTED,
            "服务端预览适配（转码/解码）尚未实现，请省略 mode 或使用 mode=passthrough",
        );
    }

    let mime = mime_guess::from_path(&full_path)
        .first_raw()
        .unwrap_or("text/plain");

    let meta = match tokio::fs::metadata(&full_path).await {
        Ok(m) => m,
        Err(_) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, "无法读取文件"),
    };
    let file = match tokio::fs::File::open(&full_path).await {
        Ok(f) => f,
        Err(_) => return json_err(StatusCode::INTERNAL_SERVER_ERROR, "无法读取文件"),
    };
    let stream = ReaderStream::new(file);
    let mut res = Response::new(Body::from_stream(stream));
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        mime.parse()
            .unwrap_or_else(|_| "text/plain".parse().unwrap()),
    );
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("inline; filename=\"{}\"", filename)
            .parse()
            .unwrap(),
    );
    res.headers_mut()
        .insert(X_PREVIEW_STRATEGY, "passthrough".parse().unwrap());
    if let Ok(v) = meta.len().to_string().parse() {
        res.headers_mut().insert(header::CONTENT_LENGTH, v);
    }
    res
}
