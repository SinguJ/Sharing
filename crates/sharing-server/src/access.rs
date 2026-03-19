//! 访问码 AES-GCM 加密校验
//!
//! 客户端传输加密密文，密文与请求路径绑定；支持 nonce 防重放、多级顺序校验。
//! **渐进式门链**：无凭证或 token 数量不足时，403 只返回「下一道门」的挂载路径；前缀 token
//! 全部合法但仍缺后续门时，同样只返回尚未满足的挂载路径，便于前端逐级弹窗。

use axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use std::collections::{HashMap, HashSet};
use std::sync::RwLock;
use std::time::{Duration, Instant};

use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};
use sha2::{Digest, Sha256};

use crate::vfs::{self, get_vfs, mount_expired};
use sharing_core::Config;

/// 明文分隔符（不含于路径字符中）
const SEP: u8 = 0x01;

/// Nonce 缓存 TTL（秒）
const NONCE_TTL_SECS: u64 = 300;

/// Nonce 防重放缓存
struct NonceCache {
    /// nonce -> 插入时间
    seen: RwLock<HashMap<String, Instant>>,
}

impl NonceCache {
    fn new() -> Self {
        Self {
            seen: RwLock::new(HashMap::new()),
        }
    }

    /// 检查并记录 nonce，若已存在或无效则返回 Err
    fn check_and_insert(&self, nonce: &str) -> Result<(), ()> {
        if nonce.len() != 16 || !nonce.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(());
        }
        let mut guard = self.seen.write().unwrap();
        Self::evict_expired(&mut guard);
        if guard.contains_key(nonce) {
            return Err(());
        }
        guard.insert(nonce.to_string(), Instant::now());
        Ok(())
    }

    fn evict_expired(guard: &mut HashMap<String, Instant>) {
        let cutoff = Instant::now() - Duration::from_secs(NONCE_TTL_SECS);
        guard.retain(|_, t| *t > cutoff);
    }
}

lazy_static::lazy_static! {
    static ref NONCE_CACHE: NonceCache = NonceCache::new();
}

/// 派生密钥：SHA-256(access_code)
fn derive_key(access_code: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(access_code.as_bytes());
    hasher.finalize().into()
}

/// 解密并校验单条凭证
/// 返回 (access_code, mount_path, request_path)，校验失败返回 None
fn decrypt_and_verify(
    ciphertext_b64: &str,
    nonce_str: &str,
    expected_request_path: &str,
    possible_codes: &[(String, String)], // (access_code, mount_path)
) -> Option<()> {
    let ciphertext = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        ciphertext_b64.trim(),
    )
    .ok()?;
    if ciphertext.len() < 32 {
        return None;
    }

    for (access_code, _mount_path) in possible_codes {
        let key = derive_key(access_code);
        let cipher = Aes256Gcm::new_from_slice(&key).ok()?;
        let nonce_bytes: Vec<u8> = nonce_str.as_bytes().iter().take(12).copied().collect();
        if nonce_bytes.len() != 12 {
            continue;
        }
        let nonce = aes_gcm::Nonce::from_slice(&nonce_bytes);
        let plaintext = cipher.decrypt(nonce, ciphertext.as_ref()).ok()?;
        let parts: Vec<&[u8]> = plaintext.split(|&b| b == SEP).collect();
        if parts.len() != 4 {
            continue;
        }
        // parts[0]=access_code, [1]=timestamp, [2]=mount_path, [3]=request_path
        let ts_str = String::from_utf8(parts[1].to_vec()).ok()?;
        let ts: i64 = ts_str.parse().ok()?;
        let now = chrono::Utc::now().timestamp();
        if (now - ts).abs() > 180 {
            continue;
        }
        let decoded_req: String = String::from_utf8(parts[3].to_vec()).ok()?;
        if decoded_req != expected_request_path {
            continue;
        }
        return Some(());
    }
    None
}

/// 解析 X-Access-Code Header：格式为 "密文1@nonce1,密文2@nonce2,..."
/// 严格拒绝：含空位（如 ,, 或 leading/trailing comma）、无效格式
fn parse_access_header(header_value: Option<&axum::http::HeaderValue>) -> Vec<(String, String)> {
    let s = match header_value.and_then(|v| v.to_str().ok()) {
        Some(x) => x.trim(),
        None => return vec![],
    };
    if s.is_empty() {
        return vec![];
    }
    // 拒绝 leading/trailing comma（会产生空段）
    if s.starts_with(',') || s.ends_with(',') {
        return vec![];
    }
    let mut result = Vec::new();
    for part in s.split(',') {
        let part = part.trim();
        // 拒绝空位（方案：含空位均无效）
        if part.is_empty() {
            return vec![];
        }
        if let Some((ct, nc)) = part.split_once('@') {
            let ct = ct.trim();
            let nc = nc.trim();
            if !ct.is_empty() && nc.len() == 16 && nc.chars().all(|c| c.is_ascii_alphanumeric()) {
                result.push((ct.to_string(), nc.to_string()));
            } else {
                return vec![];
            }
        } else {
            return vec![];
        }
    }
    result
}

fn normalize_path(v: &str) -> String {
    let s = v.trim().trim_start_matches('/');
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

/// 403 JSON：`protected_mount_paths` 与加密头顺序一致（handlers / search 等可复用）
pub(crate) fn forbidden_access_json(paths: Vec<String>) -> Response {
    (
        StatusCode::FORBIDDEN,
        axum::Json(serde_json::json!({
            "error": "需要访问码或访问码错误",
            "require_code": true,
            "protected_mount_paths": paths,
        })),
    )
        .into_response()
}

/// 校验失败时返回**完整**门链（用户输错码或需对照全部门时）
fn forbidden_access_full_chain(config: &Config, root: &str, query_path: &str) -> Response {
    let pm = vfs::collect_access_gate_paths(config, root, query_path).unwrap_or_default();
    forbidden_access_json(pm)
}

/// 尚未带凭证：只提示**第一道门**（从前向后逐级输入）
fn forbidden_access_first_gate(required: &[(String, String)]) -> Response {
    if required.is_empty() {
        return forbidden_access_json(vec![]);
    }
    forbidden_access_json(vec![required[0].1.clone()])
}

/// 已验证前缀 token，仍缺后续门：只返回**尚未满足的挂载路径**（下一道门起）
fn forbidden_access_next_gates(required: &[(String, String)], satisfied_prefix_len: usize) -> Response {
    let pm: Vec<String> = required[satisfied_prefix_len..]
        .iter()
        .map(|(_, p)| p.clone())
        .collect();
    forbidden_access_json(pm)
}

/// 构建路径所需的 (access_code, mount_path) 列表，与 `collect_access_gate_paths` 顺序一致
fn get_required_codes(config: &Config, root: &str, path: &str) -> Vec<(String, String)> {
    let vfs = match get_vfs(config, root) {
        Some(v) => v,
        None => return vec![],
    };
    let Some(gates) = vfs::collect_access_gate_paths(config, root, path) else {
        return vec![];
    };
    let mut result = Vec::new();
    for mp in gates {
        if mp == "/" {
            // 门链里的 "/"：可能是 VFS 级访问码，也可能是 virtual_path 为 `/` 的挂载
            if let Some(ref c) = vfs.access_code {
                result.push((c.clone(), "/".to_string()));
            } else {
                for m in vfs
                    .mounts
                    .iter()
                    .filter(|m| m.enabled && !mount_expired(m.expires_at.as_ref()))
                {
                    if normalize_path(&m.virtual_path) == "/" {
                        if let Some(ref c) = m.access_code {
                            result.push((c.clone(), "/".to_string()));
                        }
                        break;
                    }
                }
            }
        } else {
            for m in vfs
                .mounts
                .iter()
                .filter(|m| m.enabled && !mount_expired(m.expires_at.as_ref()))
            {
                let mnorm = normalize_path(&m.virtual_path);
                if mnorm == mp {
                    if let Some(ref c) = m.access_code {
                        result.push((c.clone(), mp));
                    }
                    break;
                }
            }
        }
    }
    result
}

/// 校验单路径访问（使用 X-Access-Code Header 的加密凭证）
/// 若路径无需访问码则 Ok(())；若需要但未提供或校验失败则 Err(Box<Response>)
pub fn verify_access_encrypted(
    config: &Config,
    root: &str,
    path: &str,
    headers: &HeaderMap,
) -> Result<(), Box<Response>> {
    let path_norm = normalize_path(path);
    let required = get_required_codes(config, root, path);

    if required.is_empty() {
        return Ok(());
    }

    let header_value = headers.get("X-Access-Code");
    let tokens = parse_access_header(header_value);

    if tokens.is_empty() {
        return Err(Box::new(forbidden_access_first_gate(&required)));
    }

    if tokens.len() > required.len() {
        return Err(Box::new(forbidden_access_full_chain(config, root, path)));
    }

    let mut nonces = HashSet::new();
    for (i, (ct, nc)) in tokens.iter().enumerate() {
        if !nonces.insert(nc.clone()) {
            return Err(Box::new(forbidden_access_full_chain(config, root, path)));
        }
        if NONCE_CACHE.check_and_insert(nc).is_err() {
            return Err(Box::new(forbidden_access_full_chain(config, root, path)));
        }
        let possible = vec![required[i].clone()];
        if decrypt_and_verify(ct, nc, &path_norm, &possible).is_none() {
            return Err(Box::new(forbidden_access_full_chain(config, root, path)));
        }
    }

    if tokens.len() < required.len() {
        return Err(Box::new(forbidden_access_next_gates(
            &required,
            tokens.len(),
        )));
    }

    Ok(())
}

/// 校验跨路径访问（PATCH：from + to）
pub fn verify_access_patch(
    config: &Config,
    root: &str,
    from_path: &str,
    to_path: &str,
    headers: &HeaderMap,
) -> Result<(), Box<Response>> {
    if get_vfs(config, root).is_none() {
        return Ok(());
    }
    let required_from = get_required_codes(config, root, from_path);
    let required_to = get_required_codes(config, root, to_path);

    let from_norm = normalize_path(from_path);
    let to_norm = normalize_path(to_path);

    let header_from = headers.get("X-Access-Code");
    let header_to = headers.get("X-Access-Code-Target");

    let tokens_from = parse_access_header(header_from);
    let tokens_to = parse_access_header(header_to);

    if tokens_from.len() != required_from.len() || tokens_to.len() != required_to.len() {
        return Err(Box::new(forbidden_access_full_chain(
            config, root, from_path,
        )));
    }

    let mut all_nonces = HashSet::new();
    for (ct, nc) in &tokens_from {
        if !all_nonces.insert(nc.clone()) {
            return Err(Box::new(forbidden_access_full_chain(
                config, root, from_path,
            )));
        }
        if NONCE_CACHE.check_and_insert(nc).is_err() {
            return Err(Box::new(forbidden_access_full_chain(
                config, root, from_path,
            )));
        }
        let idx = tokens_from.iter().position(|(_, n)| n == nc).unwrap_or(0);
        let single = vec![required_from[idx].clone()];
        if decrypt_and_verify(ct, nc, &from_norm, &single).is_none() {
            return Err(Box::new(forbidden_access_full_chain(
                config, root, from_path,
            )));
        }
    }
    for (ct, nc) in &tokens_to {
        if !all_nonces.insert(nc.clone()) {
            return Err(Box::new(forbidden_access_full_chain(
                config, root, to_path,
            )));
        }
        if NONCE_CACHE.check_and_insert(nc).is_err() {
            return Err(Box::new(forbidden_access_full_chain(
                config, root, to_path,
            )));
        }
        let idx = tokens_to.iter().position(|(_, n)| n == nc).unwrap_or(0);
        let single = vec![required_to[idx].clone()];
        if decrypt_and_verify(ct, nc, &to_norm, &single).is_none() {
            return Err(Box::new(forbidden_access_full_chain(
                config, root, to_path,
            )));
        }
    }

    Ok(())
}
