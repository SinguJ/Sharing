//! `/api/roots/:root/items*` 全动词与 content/preview 集成测试

mod support;

use axum::body::Body;
use axum::http::Method;
use serial_test::serial;
use sharing_core::{DirPermissions, Mount, VirtualFileSystem};
use support::{
    body_json, config_with_vfs, encrypt_access_token, mkdir_under, multipart_form_file,
    oneshot_request, router, single_mount_vfs, unique_nonce, write_file_under,
    zip_bytes_single_file, TEST_ROOT_ID,
};

fn perms_all_file_ops() -> DirPermissions {
    DirPermissions {
        download: true,
        dir_download: true,
        preview: true,
        upload: true,
        dir_upload: true,
        delete: true,
        rename: true,
        r#move: true,
        upload_max_file_mb: Some(100),
        upload_allowed_ext: None,
        upload_denied_ext: None,
        download_allowed_ext: None,
        download_denied_ext: None,
        dir_download_max_files: None,
        dir_download_max_size_mb: None,
        preview_extensions: Some(vec!["txt".into(), "md".into()]),
    }
}

fn items_base() -> String {
    format!("/api/roots/{}/items", TEST_ROOT_ID)
}

/// GET items：未知 root（`resolve_path` 无法匹配 VFS）→ 404
///
/// 说明：单挂载 `/` 时任意虚拟子路径仍会解析到磁盘路径，缺失文件当前也会走「文件」分支而非 404，故用非法 root 覆盖「路径不存在」分支。
#[tokio::test]
async fn get_items_not_found_unknown_root() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = "/api/roots/no-such-root/items?path=/".to_string();
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 404);
    let v = body_json(&bytes);
    assert_eq!(v["error"].as_str(), Some("路径不存在"));
}

/// GET items：目录列表
#[tokio::test]
async fn get_items_directory_listing() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/a.txt", b"hi");
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    assert_eq!(v["type"].as_str(), Some("directory"));
    let children = v["children"].as_array().unwrap();
    assert!(children.iter().any(|c| c["name"] == "a.txt"));
}

/// GET items：虚拟挂载点非 `/`（如 /App）时，其下磁盘子目录须列出内容，不能误报空目录
///
/// 回归：list_dir 段 1 仅处理 virtual_path == path 的精确匹配，段 2 只合成更深挂载名；
/// 须在挂载点之下的真实路径上 read_dir（回归：非根挂载子路径上曾误报空目录）。
#[tokio::test]
async fn get_items_subdirectory_under_named_mount_lists_files() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "app/sub/inner.txt", b"x");
    let vfs = single_mount_vfs(&tmp, "/App", "app", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/App/sub", items_base());
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    assert_eq!(v["type"].as_str(), Some("directory"));
    let children = v["children"].as_array().unwrap();
    assert!(children.iter().any(|c| c["name"] == "inner.txt"));
}

/// GET items：文件元数据
#[tokio::test]
async fn get_items_file_metadata() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/x.txt", b"abc");
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/x.txt", items_base());
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    assert_eq!(v["type"].as_str(), Some("file"));
    assert_eq!(v["name"].as_str(), Some("x.txt"));
}

/// GET items：需访问码未提供 → 403
#[tokio::test]
async fn get_items_forbidden_without_code() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(
        &tmp,
        "/",
        "data",
        DirPermissions::default(),
        Some("c".into()),
    );
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
}

/// GET items：仅更深子挂载带访问码时，列**祖先**虚拟目录不需该子挂载码；进入子挂载树仍须校验
/// （虚拟路径与临时目录名均为**虚构**示例，与任何真实工程目录无关）
#[tokio::test]
async fn get_items_parent_open_when_only_child_mount_has_code() {
    let tmp = tempfile::tempdir().unwrap();
    let parent_real = mkdir_under(&tmp, "mnt_parent");
    let nested_real = mkdir_under(&tmp, "mnt_parent/nested");
    let vfs = VirtualFileSystem {
        id: TEST_ROOT_ID.to_string(),
        name: "测试".into(),
        access_code: None,
        virtual_dirs: vec![],
        mounts: vec![
            Mount {
                virtual_path: "/MountParent".into(),
                real_path: parent_real,
                real_is_file: false,
                name: None,
                enabled: true,
                access_code: None,
                expires_at: None,
                permissions: DirPermissions::default(),
            },
            Mount {
                virtual_path: "/MountParent/NestedSecret".into(),
                real_path: nested_real,
                real_is_file: false,
                name: None,
                enabled: true,
                access_code: Some("child_secret".into()),
                expires_at: None,
                permissions: DirPermissions::default(),
            },
        ],
    };
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/MountParent", items_base());
    let (status, _, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
}

/// GET items：进入带访问码的子挂载路径但未提供凭证 → 403
#[tokio::test]
async fn get_items_child_mount_forbidden_without_code() {
    let tmp = tempfile::tempdir().unwrap();
    let parent_real = mkdir_under(&tmp, "mnt_parent");
    let nested_real = mkdir_under(&tmp, "mnt_parent/nested");
    let vfs = VirtualFileSystem {
        id: TEST_ROOT_ID.to_string(),
        name: "测试".into(),
        access_code: None,
        virtual_dirs: vec![],
        mounts: vec![
            Mount {
                virtual_path: "/MountParent".into(),
                real_path: parent_real,
                real_is_file: false,
                name: None,
                enabled: true,
                access_code: None,
                expires_at: None,
                permissions: DirPermissions::default(),
            },
            Mount {
                virtual_path: "/MountParent/NestedSecret".into(),
                real_path: nested_real,
                real_is_file: false,
                name: None,
                enabled: true,
                access_code: Some("child_secret".into()),
                expires_at: None,
                permissions: DirPermissions::default(),
            },
        ],
    };
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/MountParent/NestedSecret", items_base());
    let (status, _, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
}

/// GET items：通过 Cookie 传递明文访问码（`Items` API 未从 query 读取 `code`，与 `/api/search` 不同）
#[tokio::test]
async fn get_items_ok_with_cookie_code() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(
        &tmp,
        "/",
        "data",
        DirPermissions::default(),
        Some("ok".into()),
    );
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    // 与 `handlers::extract_provided_code` 一致：`:` 替换为 `_`
    let cookie = format!("sharing_code_{}=ok", TEST_ROOT_ID.replace(':', "_"));
    let (status, _, _) = oneshot_request(
        app,
        Method::GET,
        &uri,
        &[("Cookie", cookie.as_str())],
        Body::empty(),
    )
    .await;
    assert_eq!(status, 200);
}

/// GET items：`X-Access-Code` 加密凭证（单段挂载访问码）
#[tokio::test]
#[serial]
async fn get_items_ok_with_encrypted_header() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/f.txt", b"x");
    let vfs = single_mount_vfs(
        &tmp,
        "/",
        "data",
        DirPermissions::default(),
        Some("secret".into()),
    );
    let app = router(config_with_vfs(vfs));
    let n = unique_nonce("get_enc", 1);
    let tok = encrypt_access_token("secret", "/", "/", &n);
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::GET,
        &uri,
        &[("X-Access-Code", tok.as_str())],
        Body::empty(),
    )
    .await;
    assert_eq!(status, 200);
}

/// HEAD items：文件存在 → 带 Content-Length
#[tokio::test]
async fn head_items_file_has_length() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/h.txt", b"12345");
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/h.txt", items_base());
    let (status, _, headers) = oneshot_request(app, Method::HEAD, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert_eq!(
        headers.get("X-Item-Type").and_then(|h| h.to_str().ok()),
        Some("file")
    );
    assert_eq!(
        headers.get("Content-Length").and_then(|h| h.to_str().ok()),
        Some("5")
    );
}

/// POST items：非法 Content-Type
#[tokio::test]
async fn post_items_bad_content_type() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "text/plain")],
        Body::from("x"),
    )
    .await;
    assert_eq!(status, 400);
}

/// POST JSON：无效 JSON → 400
#[tokio::test]
async fn post_items_json_invalid_body() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "application/json")],
        Body::from("{"),
    )
    .await;
    assert_eq!(status, 400);
}

/// POST JSON：mkdir 成功
#[tokio::test]
async fn post_items_mkdir_ok() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let body = serde_json::json!({"action":"mkdir","folder_name":"newdir"}).to_string();
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "application/json")],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 200);
    assert!(tmp.path().join("data/newdir").is_dir());
}

/// POST JSON：mkdir 目录已存在 → 409
#[tokio::test]
async fn post_items_mkdir_conflict() {
    let tmp = tempfile::tempdir().unwrap();
    mkdir_under(&tmp, "data/exists");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let body = serde_json::json!({"action":"mkdir","folder_name":"exists"}).to_string();
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "application/json")],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 409);
}

/// POST JSON：touch 成功
#[tokio::test]
async fn post_items_touch_ok() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let body = serde_json::json!({"action":"touch","file_name":"empty.txt"}).to_string();
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "application/json")],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 200);
    assert!(tmp.path().join("data/empty.txt").is_file());
}

/// POST JSON：copy 成功
#[tokio::test]
async fn post_items_copy_ok() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/src.txt", b"data");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/subdir", items_base());
    mkdir_under(&tmp, "data/subdir");
    let body = serde_json::json!({"action":"copy","source_path":"/src.txt"}).to_string();
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "application/json")],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 200);
    assert!(tmp.path().join("data/subdir/src.txt").exists());
}

/// POST JSON：copy 目标已存在且无 overwrite → 409
#[tokio::test]
async fn post_items_copy_conflict_without_overwrite() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/a.txt", b"1");
    write_file_under(&tmp, "data/b.txt", b"2");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/", items_base());
    let body = serde_json::json!({"action":"copy","source_path":"/a.txt"}).to_string();
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", "application/json")],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 409);
}

/// POST multipart：单文件上传成功
#[tokio::test]
async fn post_items_multipart_upload_ok() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let boundary = "----testboundary";
    let (ct, body) = multipart_form_file(boundary, "file", "up.txt", b"zzz", None);
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", ct.as_str())],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        std::fs::read(tmp.path().join("data/up.txt")).unwrap(),
        b"zzz"
    );
}

/// POST multipart：扩展名黑名单拒绝
#[tokio::test]
async fn post_items_multipart_denied_extension() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = perms_all_file_ops();
    p.upload_denied_ext = Some(vec!["exe".into()]);
    let vfs = single_mount_vfs(&tmp, "/", "data", p, None);
    let app = router(config_with_vfs(vfs));
    let boundary = "----b2";
    let (ct, body) = multipart_form_file(boundary, "file", "x.exe", b"MZ", None);
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", ct.as_str())],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 403);
}

/// POST multipart：ZIP 解压（extract=true）
#[tokio::test]
async fn post_items_multipart_zip_extract() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let z = zip_bytes_single_file("inner/hello.txt", b"inzip");
    let boundary = "----b3";
    let (ct, body) = multipart_form_file(boundary, "file", "a.zip", &z, Some(true));
    let uri = format!("{}?path=/", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::POST,
        &uri,
        &[("Content-Type", ct.as_str())],
        Body::from(body),
    )
    .await;
    assert_eq!(status, 200);
    let extracted = tmp.path().join("data/inner/hello.txt");
    assert!(extracted.is_file());
    assert_eq!(std::fs::read(&extracted).unwrap(), b"inzip");
}

/// PATCH items：源与目标相同 → 400
#[tokio::test]
async fn patch_items_same_path_bad_request() {
    let tmp = tempfile::tempdir().unwrap();
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?from=/a&to=/a", items_base());
    let (status, _, _) = oneshot_request(app, Method::PATCH, &uri, &[], Body::empty()).await;
    assert_eq!(status, 400);
}

/// PATCH items：重命名成功（明文访问码场景下无挂载码）
#[tokio::test]
async fn patch_items_rename_ok() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/old.txt", b"x");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?from=/old.txt&to=/new.txt", items_base());
    let (status, _, _) = oneshot_request(app, Method::PATCH, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert!(!tmp.path().join("data/old.txt").exists());
    assert!(tmp.path().join("data/new.txt").is_file());
}

/// PATCH items：无重命名/移动权限 → 403
#[tokio::test]
async fn patch_items_forbidden_without_rename_perm() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/a.txt", b"x");
    let p = DirPermissions {
        download: true,
        ..Default::default()
    };
    let vfs = single_mount_vfs(&tmp, "/", "data", p, None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?from=/a.txt&to=/b.txt", items_base());
    let (status, _, _) = oneshot_request(app, Method::PATCH, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
}

/// PATCH items：使用加密 Header（from/to 各一段凭证）
#[tokio::test]
#[serial]
async fn patch_items_encrypted_headers_ok() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/p1.txt", b"x");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), Some("sec".into()));
    let app = router(config_with_vfs(vfs));
    let n1 = unique_nonce("patch_a", 1);
    let n2 = unique_nonce("patch_b", 2);
    let t1 = encrypt_access_token("sec", "/", "/p1.txt", &n1);
    let t2 = encrypt_access_token("sec", "/", "/p2.txt", &n2);
    let uri = format!("{}?from=/p1.txt&to=/p2.txt", items_base());
    let (status, _, _) = oneshot_request(
        app,
        Method::PATCH,
        &uri,
        &[
            ("X-Access-Code", t1.as_str()),
            ("X-Access-Code-Target", t2.as_str()),
        ],
        Body::empty(),
    )
    .await;
    assert_eq!(status, 200);
    assert!(tmp.path().join("data/p2.txt").is_file());
}

/// DELETE items：成功删除文件
#[tokio::test]
async fn delete_items_file_ok() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/del.txt", b"x");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/del.txt", items_base());
    let (status, _, _) = oneshot_request(app, Method::DELETE, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert!(!tmp.path().join("data/del.txt").exists());
}

/// DELETE items：无删除权限 → 403
#[tokio::test]
async fn delete_items_forbidden() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/x.txt", b"x");
    let vfs = single_mount_vfs(&tmp, "/", "data", DirPermissions::default(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("{}?path=/x.txt", items_base());
    let (status, _, _) = oneshot_request(app, Method::DELETE, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
}

/// GET content：单文件下载
#[tokio::test]
async fn get_items_content_file_download() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/dl.bin", b"BIN");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/items/content?path=/dl.bin", TEST_ROOT_ID);
    let (status, bytes, headers) =
        oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert_eq!(bytes, b"BIN");
    assert!(headers.get("Content-Disposition").is_some());
}

/// GET content：关闭 download → 403
#[tokio::test]
async fn get_items_content_forbidden_when_download_disabled() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/a.txt", b"x");
    let mut p = perms_all_file_ops();
    p.download = false;
    let vfs = single_mount_vfs(&tmp, "/", "data", p, None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/items/content?path=/a.txt", TEST_ROOT_ID);
    let (status, _, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
}

/// POST content-grant + GET content?grant=：目录 ZIP 仍可下载（模拟无 FilePicker 时的原生超链流）
#[tokio::test]
async fn get_items_content_directory_zip_via_one_shot_grant() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/sub/f.txt", b"1");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let grant_uri = format!("/api/roots/{}/items/content-grant", TEST_ROOT_ID);
    let body = serde_json::json!({ "path": "/sub" }).to_string();
    let (st, bytes, _) = oneshot_request(
        app.clone(),
        Method::POST,
        &grant_uri,
        &[("content-type", "application/json")],
        Body::from(body),
    )
    .await;
    assert_eq!(st, 200);
    let v = body_json(&bytes);
    let grant = v["grant"].as_str().expect("grant 字段");
    let dl = format!(
        "/api/roots/{}/items/content?path=/sub&grant={}",
        TEST_ROOT_ID, grant
    );
    let (st2, zip_bytes, headers) =
        oneshot_request(app, Method::GET, &dl, &[], Body::empty()).await;
    assert_eq!(st2, 200);
    assert_eq!(&zip_bytes[..2], b"PK");
    assert_eq!(
        headers.get("Content-Type").and_then(|h| h.to_str().ok()),
        Some("application/zip")
    );
}

/// GET content：目录 → ZIP（魔数 PK）
#[tokio::test]
async fn get_items_content_directory_returns_zip() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/sub/f.txt", b"1");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/items/content?path=/sub", TEST_ROOT_ID);
    let (status, bytes, headers) =
        oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert_eq!(&bytes[..2], b"PK");
    assert_eq!(
        headers.get("Content-Type").and_then(|h| h.to_str().ok()),
        Some("application/zip")
    );
}

/// GET preview：允许扩展名 → inline
#[tokio::test]
async fn get_items_preview_ok_for_whitelisted_ext() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/p.txt", b"text");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/items/preview?path=/p.txt", TEST_ROOT_ID);
    let (status, bytes, headers) =
        oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert_eq!(bytes, b"text");
    let disp = headers
        .get("Content-Disposition")
        .and_then(|h| h.to_str().ok())
        .unwrap();
    assert!(disp.starts_with("inline"));
    assert_eq!(
        headers
            .get("X-Preview-Strategy")
            .and_then(|h| h.to_str().ok()),
        Some("passthrough")
    );
}

/// GET preview：`preview_extensions` 为 null/未配置时**不限制**扩展名（与上传白名单语义一致）
#[tokio::test]
async fn get_items_preview_ok_when_preview_extensions_none() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/any.bin", b"ok");
    let mut p = DirPermissions::default();
    p.preview = true;
    p.download = true;
    let vfs = single_mount_vfs(&tmp, "/", "data", p, None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/items/preview?path=/any.bin", TEST_ROOT_ID);
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 200);
    assert_eq!(bytes, b"ok");
}

/// GET preview：mode=adapt 尚未实现 → 501
#[tokio::test]
async fn get_items_preview_mode_adapt_not_implemented() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/p.txt", b"text");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!(
        "/api/roots/{}/items/preview?path=/p.txt&mode=adapt",
        TEST_ROOT_ID
    );
    let (status, bytes, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 501);
    let v = body_json(&bytes);
    assert!(v["error"].as_str().unwrap().contains("尚未实现"));
}

/// GET preview：扩展名不在白名单 → 403
#[tokio::test]
async fn get_items_preview_rejects_non_whitelisted_ext() {
    let tmp = tempfile::tempdir().unwrap();
    write_file_under(&tmp, "data/x.bin", b"\0");
    let vfs = single_mount_vfs(&tmp, "/", "data", perms_all_file_ops(), None);
    let app = router(config_with_vfs(vfs));
    let uri = format!("/api/roots/{}/items/preview?path=/x.bin", TEST_ROOT_ID);
    let (status, _, _) = oneshot_request(app, Method::GET, &uri, &[], Body::empty()).await;
    assert_eq!(status, 403);
}
