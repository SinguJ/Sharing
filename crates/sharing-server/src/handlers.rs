//! 请求处理器
//!
//! 基于 VirtualFileSystem 的 API 处理器，支持新 RESTful 路由。

use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sharing_core::{Config, DirPermissions};

use crate::vfs::{self, get_vfs, list_dir as vfs_list_dir, mount_expired, resolve_path};

/// 服务状态
#[derive(Clone)]
pub struct ServerState {
    pub config: Config,
}

/// 目录列表 API 查询参数（兼容旧 API）
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub root: String,
    pub path: Option<String>,
    pub code: Option<String>,
}

/// 文件下载 API 查询参数
#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub root: String,
    pub path: String,
    pub code: Option<String>,
}

/// 共享根目录信息
#[derive(serde::Serialize)]
pub struct RootInfo {
    pub id: String,
    pub name: Option<String>,
}

/// 目录条目（兼容旧格式）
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

/// 获取路径上需校验的挂载路径列表（供前端生成 X-Access-Code 用，不需鉴权）
#[derive(Debug, Deserialize)]
pub struct ProtectedMountsQuery {
    pub path: Option<String>,
}

pub async fn get_protected_mounts(
    State(state): State<ServerState>,
    axum::extract::Path(root): axum::extract::Path<String>,
    Query(query): Query<ProtectedMountsQuery>,
) -> impl IntoResponse {
    let path = query
        .path
        .as_deref()
        .map(|p| normalize_mount_path(p))
        .unwrap_or_else(|| "/".to_string());
    let mut protected = vfs::collect_protected_mount_paths(&state.config, &root, &path)
        .unwrap_or_default();
    if get_required_access_code(&state, &root, &path).is_some() && !protected.iter().any(|p| p == "/") {
        protected.insert(0, "/".to_string());
    }
    axum::Json(serde_json::json!({ "protected_mount_paths": protected }))
}

/// 获取可用共享根目录列表
pub async fn list_roots(State(state): State<ServerState>) -> impl IntoResponse {
    let mut roots = Vec::<RootInfo>::new();
    for vfs in &state.config.virtual_file_systems {
        let has_valid = vfs
            .mounts
            .iter()
            .any(|m| m.enabled && !mount_expired(m.expires_at.as_ref()));
        if has_valid {
            roots.push(RootInfo {
                id: vfs.id.clone(),
                name: Some(vfs.name.clone()),
            });
        }
    }
    axum::Json(roots)
}

/// 检查路径上需要的访问码（简化版：返回第一个需要的 code，明文校验用）
fn get_required_access_code(state: &ServerState, root: &str, path: &str) -> Option<String> {
    let vfs = get_vfs(&state.config, root)?;
    if let Some(ref c) = vfs.access_code {
        return Some(c.clone());
    }
    let protected = vfs::collect_protected_mount_paths(&state.config, root, path)?;
    for mp in protected {
        for m in vfs.mounts.iter().filter(|m| m.enabled && !mount_expired(m.expires_at.as_ref())) {
            let mnorm = normalize_mount_path(&m.virtual_path);
            if mnorm == mp && m.access_code.is_some() {
                return m.access_code.clone();
            }
        }
    }
    None
}

fn normalize_mount_path(v: &str) -> String {
    let s = v.trim().trim_start_matches('/');
    if s.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", s.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/"))
    }
}

/// 从请求中提取访问码（优先 query，其次 Cookie）
fn extract_provided_code(
    headers: &HeaderMap,
    query_code: Option<&String>,
    root: &str,
) -> Option<String> {
    if let Some(c) = query_code {
        if !c.is_empty() {
            return Some(c.clone());
        }
    }
    let cookie_prefix = format!("sharing_code_{}=", root.replace(':', "_"));
    let cookie_header = headers.get(header::COOKIE).and_then(|v| v.to_str().ok())?;
    for part in cookie_header.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&cookie_prefix) {
            return Some(value.trim().to_string());
        }
    }
    None
}

/// 校验访问码：优先 X-Access-Code 加密凭证，否则回退到 query/cookie 明文
pub fn check_access_code(
    state: &ServerState,
    root: &str,
    path: &str,
    headers: &HeaderMap,
    query_code: Option<&String>,
) -> Result<(), Response> {
    if headers.get("X-Access-Code").is_some() {
        if let Err(resp) = crate::access::verify_access_encrypted(&state.config, root, path, headers)
        {
            return Err(resp);
        }
        return Ok(());
    }

    let required = match get_required_access_code(state, root, path) {
        None => {
            let protected = vfs::collect_protected_mount_paths(&state.config, root, path);
            if protected.as_ref().map(|p| !p.is_empty()).unwrap_or(false) {
                let pm = protected.unwrap_or_default();
                return Err((
                    StatusCode::FORBIDDEN,
                    axum::Json(serde_json::json!({
                        "error": "需要访问码或访问码错误",
                        "require_code": true,
                        "protected_mount_paths": pm,
                    })),
                )
                    .into_response());
            }
            return Ok(());
        }
        Some(c) => c,
    };
    let provided = extract_provided_code(headers, query_code, root);
    if let Some(p) = provided {
        if p == required {
            return Ok(());
        }
    }
    let protected = vfs::collect_protected_mount_paths(&state.config, root, path).unwrap_or_default();
    Err((
        StatusCode::FORBIDDEN,
        axum::Json(serde_json::json!({
            "error": "需要访问码或访问码错误",
            "require_code": true,
            "protected_mount_paths": protected,
        })),
    )
        .into_response())
}

/// 解析 root+path 到真实路径及权限
pub fn resolve_root_path(
    state: &ServerState,
    root: &str,
    path: &str,
) -> Option<(std::path::PathBuf, DirPermissions)> {
    resolve_path(&state.config, root, path).map(|r| (r.real_path, r.permissions))
}

/// 获取指定路径的权限配置
pub fn get_path_permissions(
    state: &ServerState,
    root: &str,
    path: &str,
) -> Option<DirPermissions> {
    resolve_path(&state.config, root, path).map(|r| r.permissions)
}

/// 检查文件扩展名是否允许下载
fn check_download_ext(perms: &DirPermissions, filename: &str) -> bool {
    let ext = filename
        .rsplit('.')
        .next()
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    if let Some(ref allowed) = perms.download_allowed_ext {
        if !allowed.is_empty() && !allowed.iter().any(|e| e.to_lowercase() == ext) {
            return false;
        }
    }
    if let Some(ref denied) = perms.download_denied_ext {
        if denied.iter().any(|e| e.to_lowercase() == ext) {
            return false;
        }
    }
    true
}

/// 目录列表 API
pub async fn list_dir(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    let path = query.path.as_deref().unwrap_or("/");
    if let Err(resp) =
        check_access_code(&state, &query.root, path, &headers, query.code.as_ref())
    {
        return resp;
    }

    let allow_hidden = state.config.server.allow_hidden;
    let entries = match vfs_list_dir(&state.config, &query.root, path, allow_hidden) {
        Some(e) => e,
        None => {
            let resolved = resolve_path(&state.config, &query.root, path);
            if let Some(r) = resolved {
                if r.is_dir {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        axum::Json(serde_json::json!({"error": "无法读取目录"})),
                    )
                        .into_response();
                }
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
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "路径不存在"})),
            )
                .into_response();
        }
    };

    let dir_entries: Vec<DirEntry> = entries
        .into_iter()
        .map(|e| DirEntry {
            name: e.name,
            path: e.path,
            is_dir: e.is_dir,
            size: e.size,
            modified: e.modified,
        })
        .collect();

    (
        StatusCode::OK,
        axum::Json(
            serde_json::to_value(ListResponse {
                path: path.to_string(),
                entries: dir_entries,
            })
            .unwrap(),
        ),
    )
        .into_response()
}

/// 获取服务端运行平台
pub async fn platform() -> impl IntoResponse {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    axum::Json(serde_json::json!({
        "os": os,
        "arch": arch,
        "platform": format!("{}-{}", os, arch)
    }))
}

/// 下载 Sharing 程序
pub async fn download_sharing(headers: axum::http::HeaderMap) -> Response {
    let server_os = std::env::consts::OS;
    let server_arch = std::env::consts::ARCH;
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let (client_os, client_arch) = parse_user_agent_platform(ua);

    if client_os != server_os || client_arch != server_arch {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({
                "error": "平台不一致，无法传输",
                "server": format!("{}-{}", server_os, server_arch),
                "client": format!("{}-{}", client_os, client_arch),
            })),
        )
            .into_response();
    }

    let exe_path = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({"error": "无法获取程序路径"})),
            )
                .into_response()
        }
    };

    if !exe_path.exists() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"error": "程序文件不存在"})),
        )
            .into_response();
    }

    let filename = exe_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Sharing");

    match tokio::fs::read(&exe_path).await {
        Ok(data) => {
            let mut res = Response::new(Body::from(data));
            res.headers_mut().insert(
                header::CONTENT_TYPE,
                "application/octet-stream".parse().unwrap(),
            );
            res.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{}\"", filename).parse().unwrap(),
            );
            res
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({"error": "无法读取程序文件"})),
        )
            .into_response(),
    }
}

fn parse_user_agent_platform(ua: &str) -> (String, String) {
    let ua_lower = ua.to_lowercase();
    let os = if ua_lower.contains("windows") || ua_lower.contains("win32") {
        "windows"
    } else if ua_lower.contains("macintosh") || ua_lower.contains("mac os") {
        "macos"
    } else if ua_lower.contains("linux") {
        "linux"
    } else {
        return ("unknown".to_string(), "unknown".to_string());
    };
    let arch = if ua_lower.contains("x64")
        || ua_lower.contains("x86_64")
        || ua_lower.contains("win64")
        || ua_lower.contains("wow64")
    {
        "x86_64"
    } else if ua_lower.contains("aarch64") || ua_lower.contains("arm64") {
        "aarch64"
    } else if ua_lower.contains("x86") || ua_lower.contains("i686") {
        "x86"
    } else if os == "windows" || os == "linux" {
        "x86_64"
    } else if os == "macos" {
        "x86_64"
    } else {
        "unknown"
    };
    (os.to_string(), arch.to_string())
}

/// 文件下载 API
pub async fn serve_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<FileQuery>,
) -> Response {
    if let Err(resp) =
        check_access_code(&state, &query.root, &query.path, &headers, query.code.as_ref())
    {
        return resp;
    }

    let (full_path, perms) = match resolve_root_path(&state, &query.root, &query.path) {
        Some(p) => p,
        None => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "路径不存在"})),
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

    if !perms.download {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({"error": "无文件下载权限"})),
        )
            .into_response();
    }

    let filename = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    if !check_download_ext(&perms, filename) {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({"error": "该文件类型不允许下载"})),
        )
            .into_response();
    }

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
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({"error": "无法读取文件"})),
        )
            .into_response(),
    }
}
