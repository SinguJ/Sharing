//! 请求处理器

use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sharing_core::{
    path::path_utils,
    Config, DirPermissions, SharedDir, VirtualMount,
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
    /// 访问码（可选，也可通过 Cookie 传递）
    pub code: Option<String>,
}

/// 文件下载 API 查询参数
#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub root: String,
    pub path: String,
    /// 访问码（可选，也可通过 Cookie 传递）
    pub code: Option<String>,
}

/// 共享根目录信息（id 兼容共享目录索引与虚拟挂载 v:0, v:1 等）
#[derive(serde::Serialize)]
pub struct RootInfo {
    /// 根标识：共享目录为 "0"/"1"，虚拟挂载为 "v:0"/"v:1"
    pub id: String,
    /// 共享目录索引（虚拟挂载为 None）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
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

/// 获取可用共享根目录列表（含共享目录与虚拟挂载）
pub async fn list_roots(State(state): State<ServerState>) -> impl IntoResponse {
    let mut roots = Vec::<RootInfo>::new();
    for (i, d) in state.config.shared_dirs.iter().enumerate().filter(|(_, d)| d.enabled) {
        roots.push(RootInfo {
            id: i.to_string(),
            index: Some(i),
            alias: d.alias.clone(),
        });
    }
    for (i, v) in state.config.virtual_mounts
        .iter()
        .enumerate()
        .filter(|(_, v)| v.enabled && !virtual_mount_expired(v.expires_at.as_ref()))
    {
        let alias = v.alias.clone().or_else(|| {
            v.virtual_path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .map(String::from)
        });
        roots.push(RootInfo {
            id: format!("v:{}", i),
            index: None,
            alias,
        });
    }
    axum::Json(roots)
}

/// 获取共享目录（通过索引或别名）
fn get_shared_dir<'a>(state: &'a ServerState, root: &str) -> Option<&'a SharedDir> {
    let dirs = &state.config.shared_dirs;
    if let Ok(idx) = root.parse::<usize>() {
        if let Some(d) = dirs.get(idx) {
            if d.enabled {
                return Some(d);
            }
        }
        return None;
    }
    dirs.iter().find(|d| d.enabled && d.alias.as_deref() == Some(root))
}

/// 检查虚拟挂载是否已过期（expires_at 为 ISO 8601 字符串）
fn virtual_mount_expired(expires_at: Option<&String>) -> bool {
    let Some(s) = expires_at else { return false };
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&chrono::Utc) < chrono::Utc::now())
        .unwrap_or(false)
}

/// 获取虚拟挂载（root 为 "v:0", "v:1" 等），已过期的挂载视为不存在
fn get_virtual_mount<'a>(state: &'a ServerState, root: &str) -> Option<&'a VirtualMount> {
    let prefix = "v:";
    root.strip_prefix(prefix)
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|idx| state.config.virtual_mounts.get(idx))
        .filter(|v| v.enabled && !virtual_mount_expired(v.expires_at.as_ref()))
}

/// 获取指定 root 的访问码（若配置了则需校验）
fn get_root_access_code<'a>(state: &'a ServerState, root: &str) -> Option<&'a str> {
    get_shared_dir(state, root)
        .and_then(|d| d.access_code.as_deref())
        .or_else(|| get_virtual_mount(state, root).and_then(|v| v.access_code.as_deref()))
}

/// 从请求中提取访问码（优先 query 参数，其次 Cookie）
fn extract_provided_code(headers: &HeaderMap, query_code: Option<&String>, root: &str) -> Option<String> {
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

/// 校验访问码，若需要但未提供或错误则返回 403 响应
pub fn check_access_code(
    state: &ServerState,
    root: &str,
    headers: &HeaderMap,
    query_code: Option<&String>,
) -> Result<(), Response> {
    let required = match get_root_access_code(state, root) {
        None => return Ok(()),
        Some(c) => c,
    };
    let provided = extract_provided_code(headers, query_code, root);
    if let Some(p) = provided {
        if p == required {
            return Ok(());
        }
    }
    Err((
        StatusCode::FORBIDDEN,
        axum::Json(serde_json::json!({
            "error": "需要访问码或访问码错误",
            "require_code": true,
        })),
    )
        .into_response())
}

/// 解析 root 对应的真实基路径及是否为目录（虚拟挂载可能为单个文件）
pub fn resolve_root_base(state: &ServerState, root: &str) -> Option<(std::path::PathBuf, bool)> {
    if let Some(shared) = get_shared_dir(state, root) {
        return Some((shared.path.clone(), true));
    }
    if let Some(v) = get_virtual_mount(state, root) {
        let is_dir = v.real_path.is_dir();
        return Some((v.real_path.clone(), is_dir));
    }
    None
}

/// 获取指定 root 的权限配置
pub fn get_root_permissions<'a>(
    state: &'a ServerState,
    root: &str,
) -> Option<&'a DirPermissions> {
    get_shared_dir(state, root)
        .map(|d| &d.permissions)
        .or_else(|| get_virtual_mount(state, root).map(|v| &v.permissions))
}

/// 检查文件扩展名是否允许下载（白名单/黑名单）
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

/// 目录列表 API（支持共享目录与虚拟挂载）
pub async fn list_dir(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &query.root, &headers, query.code.as_ref()) {
        return resp;
    }
    let (base_path, base_is_dir) = match resolve_root_base(&state, &query.root) {
        Some(p) => p,
        None => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "共享目录或虚拟挂载不存在"})),
            )
                .into_response()
        }
    };

    let sub_path = query.path.unwrap_or_default();
    let sub_path = sub_path.trim_start_matches('/');

    // 虚拟挂载为单个文件时，根路径即为该文件，无子路径
    if !base_is_dir {
        if sub_path.is_empty() {
            let name = base_path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
            let size = std::fs::metadata(&base_path).ok().map(|m| m.len());
            let modified = std::fs::metadata(&base_path).ok().and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
            let name_clone = name.clone();
            return (
                StatusCode::OK,
                axum::Json(serde_json::to_value(ListResponse {
                    path: "/".to_string(),
                    entries: vec![DirEntry {
                        name,
                        path: name_clone,
                        is_dir: false,
                        size,
                        modified: modified.map(|s| s.to_string()),
                    }],
                }).unwrap()),
            )
                .into_response();
        }
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"error": "路径不存在"})),
        )
            .into_response();
    }

    let full_path = if sub_path.is_empty() {
        base_path.clone()
    } else {
        base_path.join(sub_path)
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
            axum::Json(serde_json::json!({"error": "不是目录"})),
        )
            .into_response();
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
                .into_response()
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
        .into_response()
}

/// 获取服务端运行平台（OS-架构），用于「我也想要 Sharing」功能
pub async fn platform() -> impl IntoResponse {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    axum::Json(serde_json::json!({ "os": os, "arch": arch, "platform": format!("{}-{}", os, arch) }))
}

/// 下载 Sharing 程序
/// 仅当请求方与服务端系统及架构一致时返回可执行文件
pub async fn download_sharing(
    headers: axum::http::HeaderMap,
) -> Response {
    let server_os = std::env::consts::OS;
    let server_arch = std::env::consts::ARCH;

    // 从 User-Agent 解析客户端平台
    let ua = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let (client_os, client_arch) = parse_user_agent_platform(ua);
    let client_platform = format!("{}-{}", client_os, client_arch);

    if client_os != server_os || client_arch != server_arch {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({
                "error": "平台不一致，无法传输",
                "server": format!("{}-{}", server_os, server_arch),
                "client": client_platform,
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
                format!("attachment; filename=\"{}\"", filename)
                    .parse()
                    .unwrap(),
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

/// 从 User-Agent 解析客户端 OS 与架构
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

    let arch = if ua_lower.contains("x64") || ua_lower.contains("x86_64") || ua_lower.contains("win64") || ua_lower.contains("wow64") {
        "x86_64"
    } else if ua_lower.contains("aarch64") || ua_lower.contains("arm64") {
        "aarch64"
    } else if ua_lower.contains("x86") || ua_lower.contains("i686") {
        "x86"
    } else if os == "windows" || os == "linux" {
        // 默认假设 64 位
        "x86_64"
    } else if os == "macos" {
        // Intel Mac 或 Apple Silicon，难以从 UA 区分，默认 x86_64（Intel）
        "x86_64"
    } else {
        "unknown"
    };

    (os.to_string(), arch.to_string())
}

/// 文件下载 API（支持共享目录与虚拟挂载）
pub async fn serve_file(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<FileQuery>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &query.root, &headers, query.code.as_ref()) {
        return resp;
    }
    let (base_path, _) = match resolve_root_base(&state, &query.root) {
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

    if !full_path.exists() || full_path.is_dir() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"error": "文件不存在"})),
        )
            .into_response();
    }

    // 权限校验：下载权限及扩展名限制
    if let Some(perms) = get_root_permissions(&state, &query.root) {
        if !perms.download {
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({"error": "无文件下载权限"})),
            )
                .into_response();
        }
        let filename_for_ext = full_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if !check_download_ext(perms, filename_for_ext) {
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({"error": "该文件类型不允许下载"})),
            )
                .into_response();
        }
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
