//! 根路径重定向与内嵌 `/share` 静态资源（SPA 回退）

mod support;

use axum::body::Body;
use axum::http::Method;
use support::{oneshot_request, router};

/// GET `/` → 重定向到 `/share`（Axum `Redirect::to` 使用 303 See Other）
#[tokio::test]
async fn root_redirects_to_share() {
    let app = router(Default::default());
    let (status, _, headers) = oneshot_request(app, Method::GET, "/", &[], Body::empty()).await;
    assert!(
        status == axum::http::StatusCode::SEE_OTHER || status == axum::http::StatusCode::FOUND,
        "unexpected redirect status {status}"
    );
    let loc = headers
        .get(axum::http::header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(loc, "/share");
}

/// GET `/share` 或 `/share/` 返回 HTML（内嵌 dist 或占位）
#[tokio::test]
async fn share_index_returns_html() {
    let app = router(Default::default());
    for path in ["/share", "/share/"] {
        let (status, bytes, headers) =
            oneshot_request(app.clone(), Method::GET, path, &[], Body::empty()).await;
        assert_eq!(status, 200, "path={path}");
        let ct = headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("");
        assert!(
            ct.contains("text/html"),
            "Content-Type 应为 HTML，实际 {ct}"
        );
        let s = String::from_utf8_lossy(&bytes);
        assert!(
            s.contains("<html") || s.contains("<!DOCTYPE"),
            "body 应像 HTML，实际前缀: {}",
            &s.chars().take(80).collect::<String>()
        );
    }
}

/// GET `/share/` 下不存在的 asset 路径 → SPA 回退为 index.html（200 HTML）
#[tokio::test]
async fn share_unknown_path_falls_back_to_spa() {
    let app = router(Default::default());
    let (status, bytes, headers) =
        oneshot_request(app, Method::GET, "/share/no-such-route", &[], Body::empty()).await;
    assert_eq!(status, 200);
    let ct = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/html"));
    let s = String::from_utf8_lossy(&bytes);
    assert!(s.contains("<html") || s.contains("<!DOCTYPE") || s.contains("Sharing"));
}
