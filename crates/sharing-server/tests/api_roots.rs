//! `/api/roots` 与受保护挂载列表 API

mod support;

use axum::body::Body;
use axum::http::Method;
use serde_json::Value;
use sharing_core::{DirPermissions, Mount};
use support::{
    body_json, config_with_vfs, mkdir_under, oneshot_request, router, single_mount_vfs,
    vfs_with_root_code, TEST_ROOT_ID,
};

/// 无有效 VFS（空配置）→ 空数组
#[tokio::test]
async fn list_roots_empty_when_no_vfs() {
    let app = router(Default::default());
    let (status, bytes, _) =
        oneshot_request(app, Method::GET, "/api/roots", &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
    assert!(v.is_empty());
}

/// 所有挂载均禁用 → 根列表为空
#[tokio::test]
async fn list_roots_skips_when_all_mounts_disabled() {
    let tmp = tempfile::tempdir().unwrap();
    let real = mkdir_under(&tmp, "data");
    let vfs = sharing_core::VirtualFileSystem {
        id: TEST_ROOT_ID.to_string(),
        name: "x".to_string(),
        access_code: None,
        virtual_dirs: vec![],
        mounts: vec![Mount {
            virtual_path: "/".to_string(),
            real_path: real,
            real_is_file: false,
            name: None,
            enabled: false,
            access_code: None,
            expires_at: None,
            permissions: DirPermissions::default(),
        }],
    };
    let app = router(config_with_vfs(vfs));
    let (status, bytes, _) =
        oneshot_request(app, Method::GET, "/api/roots", &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
    assert!(v.is_empty());
}

/// 存在启用且未过期挂载 → 返回对应根 id
#[tokio::test]
async fn list_roots_includes_valid_vfs() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let (status, bytes, _) =
        oneshot_request(app, Method::GET, "/api/roots", &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0]["id"].as_str(), Some(TEST_ROOT_ID));
}

/// protected-mounts：默认 path 为根，无访问码时列表通常为空
#[tokio::test]
async fn protected_mounts_open_vfs_empty_list() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/protected-mounts", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    let arr = v["protected_mount_paths"].as_array().unwrap();
    assert!(arr.is_empty());
}

/// 挂载级访问码：应出现在 protected_mount_paths 中
#[tokio::test]
async fn protected_mounts_lists_mount_with_code() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(
        &tmp,
        "/",
        "data",
        DirPermissions::default(),
        Some("secret".into()),
    );
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/protected-mounts", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    let arr = v["protected_mount_paths"].as_array().unwrap();
    assert!(arr.iter().any(|p| p.as_str() == Some("/")));
}

/// VFS 级 access_code 且子路径查询：若需要根级码，应确保列表含 "/"
#[tokio::test]
async fn protected_mounts_inserts_root_when_vfs_code_required() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = vfs_with_root_code(&tmp, "data", "rootpass");
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/protected-mounts?path=/subdir", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    let arr = v["protected_mount_paths"].as_array().unwrap();
    assert!(
        arr.iter().any(|p| p.as_str() == Some("/")),
        "VFS 级访问码时应在路径链上包含根挂载 /"
    );
}
