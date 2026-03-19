//! GET /api/search 集成测试：鉴权、根存在性、索引加载与过滤

mod support;

use axum::body::Body;
use axum::http::Method;
use serial_test::serial;
use sharing_core::DirPermissions;
use support::{
    body_json, clear_index_path_override, config_with_vfs, oneshot_request, router,
    set_index_path_for_test, single_mount_vfs, TEST_ROOT_ID,
};

/// 不存在的 root → 404
#[tokio::test]
async fn search_unknown_root_returns_404() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let (status, bytes, _) = oneshot_request(
        app,
        Method::GET,
        "/api/search?root=missing",
        &[],
        Body::empty(),
    )
    .await;
    assert_eq!(status, 404);
    let v = body_json(&bytes);
    assert!(v.get("error").is_some());
}

/// 需要访问码但未提供 → 403
#[tokio::test]
async fn search_forbidden_without_code_when_required() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(
        &tmp,
        "/",
        "data",
        DirPermissions::default(),
        Some("secret".into()),
    );
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/search?root={}", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
    let v = body_json(&bytes);
    assert_eq!(v.get("require_code"), Some(&true.into()));
}

/// 明文 query code 正确 → 200；无索引文件时 entries 为空数组
#[tokio::test]
#[serial]
async fn search_ok_with_plain_code_empty_index() {
    let tmp = tempfile::tempdir().unwrap();
    let index_path = tmp.path().join("index.json");
    set_index_path_for_test(&index_path);
    let vfs = single_mount_vfs(
        &tmp,
        "/",
        "data",
        DirPermissions::default(),
        Some("secret".into()),
    );
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/search?root={}&code=secret", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    clear_index_path_override();
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    let entries = v["entries"].as_array().unwrap();
    assert!(entries.is_empty());
}

/// 写入最小索引 JSON：按 q / ext 过滤
#[tokio::test]
#[serial]
async fn search_filters_by_query_and_extension() {
    let tmp = tempfile::tempdir().unwrap();
    let index_path = tmp.path().join("index.json");
    let index_json = serde_json::json!({
        TEST_ROOT_ID: [
            { "path": "/a.txt", "name": "a.txt", "is_dir": false, "ext": "txt" },
            { "path": "/b.md", "name": "notes.md", "is_dir": false, "ext": "md" },
            { "path": "/c", "name": "c", "is_dir": true, "ext": null }
        ]
    });
    std::fs::write(&index_path, serde_json::to_string(&index_json).unwrap()).unwrap();
    set_index_path_for_test(&index_path);

    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/search?root={}&q=note&ext=md", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    clear_index_path_override();
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    let entries = v["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["name"].as_str(), Some("notes.md"));
}
