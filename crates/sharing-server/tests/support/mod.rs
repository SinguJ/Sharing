//! 集成测试共享夹具
//!
//! - 使用临时目录构造真实磁盘布局与 `sharing_core::Config`
//! - 通过 `tower::ServiceExt::oneshot` 对 `create_router` 发起 HTTP 请求
//! - 提供与 `access.rs` 一致的 `X-Access-Code` 密文生成（nonce 须为 16 位字母数字，且全局防重放）
//!
//! 每个 `tests/*.rs` 会单独编译为 crate 并 `mod support`，故此处允许 `dead_code`：各测试文件只使用子集 API。
#![allow(dead_code)]

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit};
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::Router;
use base64::Engine;
use http_body_util::BodyExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sharing_core::{Config, DirPermissions, Mount, VirtualFileSystem};
use sharing_server::create_router;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tower::ServiceExt;

/// 与 `access.rs` 中明文拼接一致的分隔符
const ACCESS_PLAINTEXT_SEP: u8 = 0x01;

/// 派生密钥：SHA-256(access_code)，与 `access::derive_key` 一致
fn derive_access_key(access_code: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(access_code.as_bytes());
    hasher.finalize().into()
}

/// 生成单段 `密文@nonce`，供 `X-Access-Code` 或 `X-Access-Code-Target` 使用
///
/// `request_path` 须与处理器侧 `normalize_path` 结果一致（通常以 `/` 开头）
pub fn encrypt_access_token(
    access_code: &str,
    mount_path: &str,
    request_path: &str,
    nonce_16: &str,
) -> String {
    assert_eq!(
        nonce_16.len(),
        16,
        "nonce 必须为 16 字符以满足 parse_access_header 与 GCM nonce 截取规则"
    );
    assert!(
        nonce_16.chars().all(|c| c.is_ascii_alphanumeric()),
        "nonce 必须为字母数字"
    );
    let key = derive_access_key(access_code);
    let cipher = Aes256Gcm::new_from_slice(&key).expect("密钥长度应为 32");
    let nonce_bytes: Vec<u8> = nonce_16.as_bytes().iter().take(12).copied().collect();
    let nonce = aes_gcm::Nonce::from_slice(&nonce_bytes);
    let ts = chrono::Utc::now().timestamp().to_string();
    let mut plain = Vec::new();
    plain.extend_from_slice(access_code.as_bytes());
    plain.push(ACCESS_PLAINTEXT_SEP);
    plain.extend_from_slice(ts.as_bytes());
    plain.push(ACCESS_PLAINTEXT_SEP);
    plain.extend_from_slice(mount_path.as_bytes());
    plain.push(ACCESS_PLAINTEXT_SEP);
    plain.extend_from_slice(request_path.as_bytes());
    let ciphertext = cipher
        .encrypt(nonce, plain.as_ref())
        .expect("AES-GCM 加密失败");
    let b64 = base64::engine::general_purpose::STANDARD.encode(ciphertext);
    format!("{b64}@{nonce_16}")
}

/// 构造与当前测试进程平台一致的 User-Agent，使 `download_sharing` 走成功分支
pub fn user_agent_matching_server() -> String {
    use std::env::consts::{ARCH, OS};
    match OS {
        "windows" => "Mozilla/5.0 (Windows NT 10.0; Win64; x64)".to_string(),
        "linux" => match ARCH {
            "aarch64" => "Mozilla/5.0 (X11; Linux aarch64)".to_string(),
            _ => "Mozilla/5.0 (X11; Linux x86_64)".to_string(),
        },
        "macos" => match ARCH {
            "aarch64" | "arm64" => "Mozilla/5.0 (Macintosh; arm64 Mac OS X 10_15_7)".to_string(),
            _ => "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)".to_string(),
        },
        _ => format!("Mozilla/5.0 ({OS}; {ARCH})"),
    }
}

/// 与服务器平台不一致的 UA（用于 400 等价类）
pub fn user_agent_foreign_platform() -> &'static str {
    "Mozilla/5.0 (iPhone; CPU iPhone OS 14_0 like Mac OS X)"
}

/// 默认测试用 VFS 根 id
pub const TEST_ROOT_ID: &str = "v:test";

/// 在临时目录下创建子目录（相对 `tmp.path()`）
pub fn mkdir_under(tmp: &TempDir, rel: &str) -> PathBuf {
    let p = tmp.path().join(rel);
    std::fs::create_dir_all(&p).expect("创建临时子目录");
    p
}

/// 写入临时文件
pub fn write_file_under(tmp: &TempDir, rel: &str, content: &[u8]) -> PathBuf {
    let p = tmp.path().join(rel);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录");
    }
    std::fs::write(&p, content).expect("写入临时文件");
    p
}

/// 构造单挂载 VFS：`virtual_path` 映射到 `real` 目录
pub fn single_mount_vfs(
    tmp: &TempDir,
    virtual_path: &str,
    rel_real: &str,
    permissions: DirPermissions,
    access_code: Option<String>,
) -> VirtualFileSystem {
    let real_path = mkdir_under(tmp, rel_real);
    VirtualFileSystem {
        id: TEST_ROOT_ID.to_string(),
        name: "测试根".to_string(),
        access_code: None,
        virtual_dirs: vec![],
        mounts: vec![Mount {
            virtual_path: virtual_path.to_string(),
            real_path,
            real_is_file: false,
            name: None,
            enabled: true,
            access_code,
            expires_at: None,
            permissions,
        }],
    }
}

/// VFS 级访问码（根路径受保护）
pub fn vfs_with_root_code(tmp: &TempDir, rel_real: &str, code: &str) -> VirtualFileSystem {
    let real_path = mkdir_under(tmp, rel_real);
    let perms = DirPermissions {
        upload: true,
        dir_upload: true,
        delete: true,
        rename: true,
        r#move: true,
        ..Default::default()
    };
    VirtualFileSystem {
        id: TEST_ROOT_ID.to_string(),
        name: "测试根".to_string(),
        access_code: Some(code.to_string()),
        virtual_dirs: vec![],
        mounts: vec![Mount {
            virtual_path: "/".to_string(),
            real_path,
            real_is_file: false,
            name: None,
            enabled: true,
            access_code: None,
            expires_at: None,
            permissions: perms,
        }],
    }
}

/// 从 `VirtualFileSystem` 构建 `Config`
pub fn config_with_vfs(vfs: VirtualFileSystem) -> Config {
    Config {
        virtual_file_systems: vec![vfs],
        ..Default::default()
    }
}

/// 设置索引文件路径环境变量（须配合 `serial_test` 避免并行污染）
pub fn set_index_path_for_test(path: &Path) {
    std::env::set_var(
        "SHARING_SERVER_INDEX_PATH",
        path.to_string_lossy().to_string(),
    );
}

pub fn clear_index_path_override() {
    std::env::remove_var("SHARING_SERVER_INDEX_PATH");
}

/// 发起一次请求并返回状态码、响应体字节、响应头
pub async fn oneshot_request(
    app: Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Body,
) -> (StatusCode, Vec<u8>, HeaderMap) {
    let mut req_builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
        req_builder = req_builder.header(*k, *v);
    }
    let req = req_builder.body(body).expect("构建请求");
    let resp = app.oneshot(req).await.expect("oneshot");
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .expect("读取 body")
        .to_bytes()
        .to_vec();
    (status, bytes, headers)
}

/// 解析 JSON 响应体；非 JSON 时用于断言失败信息
pub fn body_json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|_| panic!("响应非 JSON: {}", String::from_utf8_lossy(bytes)))
}

/// 便捷：创建 Router
pub fn router(config: Config) -> Router {
    create_router(config)
}

/// 生成唯一 16 位字母数字 nonce（防 `NONCE_CACHE` 冲突）
/// 构造仅含单个文件的 ZIP 字节（用于 multipart 解压测试）
pub fn zip_bytes_single_file(name_in_zip: &str, content: &[u8]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zw.start_file(name_in_zip, opts).expect("zip start_file");
        zw.write_all(content).expect("zip write");
        zw.finish().expect("zip finish");
    }
    buf.into_inner()
}

/// 构造 `multipart/form-data` 请求体（单文件字段 + 可选 extract 文本字段）
pub fn multipart_form_file(
    boundary: &str,
    file_field: &str,
    filename: &str,
    file_bytes: &[u8],
    extract: Option<bool>,
) -> (String, Vec<u8>) {
    let mut body: Vec<u8> = Vec::new();
    let sep = format!("--{boundary}\r\n");
    body.extend_from_slice(sep.as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"{file_field}\"; filename=\"{filename}\"\r\n\
             Content-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(b"\r\n");
    if let Some(ex) = extract {
        body.extend_from_slice(sep.as_bytes());
        body.extend_from_slice(b"Content-Disposition: form-data; name=\"extract\"\r\n\r\n");
        body.extend_from_slice(if ex { b"true" } else { b"false" });
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    let ct = format!("multipart/form-data; boundary={boundary}");
    (ct, body)
}

pub fn unique_nonce(test_name: &str, idx: u32) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    test_name.hash(&mut h);
    idx.hash(&mut h);
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos()
        .hash(&mut h);
    let n = h.finish();
    format!("{:016x}", n)[..16].to_string()
}
