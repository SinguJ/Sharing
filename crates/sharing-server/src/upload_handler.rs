//! 文件与目录上传
//!
//! 支持单文件上传与目录上传（ZIP 解压），校验上传权限及限制。

use axum::{
    extract::{Multipart, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use std::path::Path;

use crate::handlers::{check_access_code, resolve_root_path, ServerState};

/// 检查上传扩展名是否允许（白名单/黑名单，逻辑与下载类似）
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

/// 单文件上传 API：POST /api/file
/// multipart 字段：root, path（目标目录），file（文件），overwrite?（可选，为 true 时覆盖已存在文件）
pub async fn upload_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Response {
    let code = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .find(|p| p.trim().starts_with("sharing_code_"))
                .and_then(|p| p.split('=').nth(1))
                .map(|v| v.trim().to_string())
        });
    let root = extract_multipart_string(&mut multipart, "root").await;
    let path = extract_multipart_string(&mut multipart, "path").await.unwrap_or_default();
    let overwrite = extract_multipart_string(&mut multipart, "overwrite")
        .await
        .map(|s| s == "true" || s == "1")
        .unwrap_or(false);
    let (file_data, filename) = extract_multipart_file(&mut multipart, "file").await;

    let root = match root {
        Some(r) => r,
        None => {
            return json_err(StatusCode::BAD_REQUEST, "缺少 root 参数");
        }
    };

    let target_path_norm = if path.is_empty() { "/" } else { path.trim_start_matches('/') };
    let target_path_for_check = format!("/{}", target_path_norm);

    if let Err(resp) = check_access_code(&state, &root, &target_path_for_check, &headers, code.as_ref()) {
        return resp;
    }

    let (target_dir, perms) = match resolve_root_path(&state, &root, &target_path_for_check) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "路径不存在"),
    };

    if !perms.upload {
        return json_err(StatusCode::FORBIDDEN, "无文件上传权限");
    }

    let (file_data, filename) = match (file_data, filename) {
        (Some(d), Some(f)) => (d, f),
        _ => return json_err(StatusCode::BAD_REQUEST, "缺少 file 字段"),
    };

    if !check_upload_ext(
        perms.upload_allowed_ext.as_ref(),
        perms.upload_denied_ext.as_ref(),
        &filename,
    ) {
        return json_err(StatusCode::FORBIDDEN, "该文件类型不允许上传");
    }

    let max_mb = perms.upload_max_file_mb.unwrap_or(0);
    if max_mb > 0 {
        let max_bytes = max_mb * 1024 * 1024;
        if file_data.len() as u64 > max_bytes {
            return json_err(
                StatusCode::PAYLOAD_TOO_LARGE,
                &format!("文件超过限制（最大 {} MB）", max_mb),
            );
        }
    }

    if !target_dir.exists() || !target_dir.is_dir() {
        return json_err(StatusCode::NOT_FOUND, "目标目录不存在");
    }

    let safe_name = Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("upload");
    let target_path = target_dir.join(safe_name);

    if target_path.exists() && !overwrite {
        return json_err(StatusCode::CONFLICT, "目标文件已存在，请传 overwrite=true 覆盖");
    }

    match std::fs::write(&target_path, &file_data) {
        Ok(_) => (
            StatusCode::OK,
            axum::Json(serde_json::json!({
                "ok": true,
                "path": target_path
                    .strip_prefix(&target_dir)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| filename.clone()),
            })),
        )
            .into_response(),
        Err(e) => json_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("写入失败: {}", e),
        ),
    }
}

/// 目录上传 API：POST /api/dir-upload
/// multipart 字段：root, path（目标目录），file（ZIP 文件）
pub async fn upload_dir(
    State(state): State<ServerState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Response {
    let code = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .find(|p| p.trim().starts_with("sharing_code_"))
                .and_then(|p| p.split('=').nth(1))
                .map(|v| v.trim().to_string())
        });
    let root = extract_multipart_string(&mut multipart, "root").await;
    let path = extract_multipart_string(&mut multipart, "path").await.unwrap_or_default();
    let (file_data, filename) = extract_multipart_file(&mut multipart, "file").await;

    let root = match root {
        Some(r) => r,
        None => return json_err(StatusCode::BAD_REQUEST, "缺少 root 参数"),
    };

    let target_path_for_check = if path.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", path.trim_start_matches('/'))
    };

    if let Err(resp) = check_access_code(&state, &root, &target_path_for_check, &headers, code.as_ref()) {
        return resp;
    }

    let (target_dir, perms) = match resolve_root_path(&state, &root, &target_path_for_check) {
        Some(p) => p,
        None => return json_err(StatusCode::NOT_FOUND, "路径不存在"),
    };

    if !perms.dir_upload {
        return json_err(StatusCode::FORBIDDEN, "无目录上传权限");
    }

    let (file_data, _) = match (file_data, filename) {
        (Some(d), f) if d.len() > 4 => (d, f.unwrap_or_default()),
        _ => return json_err(StatusCode::BAD_REQUEST, "缺少 ZIP 文件"),
    };

    let max_mb = perms.upload_max_file_mb.unwrap_or(0);
    if max_mb > 0 {
        let max_bytes = max_mb * 1024 * 1024;
        if file_data.len() as u64 > max_bytes {
            return json_err(
                StatusCode::PAYLOAD_TOO_LARGE,
                &format!("ZIP 超过限制（最大 {} MB）", max_mb),
            );
        }
    }

    if !target_dir.exists() || !target_dir.is_dir() {
        return json_err(StatusCode::NOT_FOUND, "目标目录不存在");
    }

    // 解析 ZIP 归档
    let mut archive = match zip::ZipArchive::new(std::io::Cursor::new(file_data)) {
        Ok(a) => a,
        Err(e) => {
            return json_err(StatusCode::BAD_REQUEST, &format!("无效的 ZIP: {}", e));
        }
    };

    for i in 0..archive.len() {
        let mut file = match archive.by_index(i) {
            Ok(f) => f,
            Err(e) => {
                return json_err(StatusCode::BAD_REQUEST, &format!("ZIP 读取失败: {}", e));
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
                    return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("创建文件失败: {}", e));
                }
            };
            if let Err(e) = std::io::copy(&mut file, &mut out) {
                return json_err(StatusCode::INTERNAL_SERVER_ERROR, &format!("写入失败: {}", e));
            }
        }
    }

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

async fn extract_multipart_string(mp: &mut Multipart, name: &str) -> Option<String> {
    while let Ok(Some(field)) = mp.next_field().await {
        if field.name().as_deref() == Some(name) {
            if let Ok(t) = field.text().await {
                return Some(t);
            }
        }
    }
    None
}

/// 从 multipart 中提取指定名字的文件字段（供 items_handler 复用）
pub async fn extract_multipart_file(mp: &mut Multipart, name: &str) -> (Option<Vec<u8>>, Option<String>) {
    while let Ok(Some(field)) = mp.next_field().await {
        if field.name().as_deref() == Some(name) {
            let filename = field.file_name().map(String::from);
            if let Ok(data) = field.bytes().await {
                return (Some(data.to_vec()), filename);
            }
        }
    }
    (None, None)
}
