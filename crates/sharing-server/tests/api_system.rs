//! `/api/system/*` 接口集成测试：平台信息与客户端程序下载

mod support;

use axum::body::Body;
use axum::http::Method;
use http::header;
use support::{
    body_json, oneshot_request, router, user_agent_foreign_platform, user_agent_matching_server,
};

/// GET /api/system/platform：应返回 os、arch、platform 字段
#[tokio::test]
async fn platform_returns_runtime_triple() {
    let app = router(Default::default());
    let (status, bytes, _) =
        oneshot_request(app, Method::GET, "/api/system/platform", &[], Body::empty()).await;
    assert_eq!(status, 200);
    let v = body_json(&bytes);
    assert!(v.get("os").and_then(|x| x.as_str()).is_some());
    assert!(v.get("arch").and_then(|x| x.as_str()).is_some());
    assert!(v.get("platform").and_then(|x| x.as_str()).is_some());
}

/// GET /api/system/client：UA 与服务器平台不一致 → 400 + JSON 错误
#[tokio::test]
async fn download_client_rejects_platform_mismatch() {
    let app = router(Default::default());
    let (status, bytes, _) = oneshot_request(
        app,
        Method::GET,
        "/api/system/client",
        &[(header::USER_AGENT.as_str(), user_agent_foreign_platform())],
        Body::empty(),
    )
    .await;
    assert_eq!(status, 400);
    let v = body_json(&bytes);
    assert!(v.get("error").is_some());
}

/// GET /api/system/client：UA 与当前进程平台一致时应返回二进制附件（读取 current_exe）
#[tokio::test]
async fn download_client_success_when_platform_matches() {
    let app = router(Default::default());
    let (status, bytes, headers) = oneshot_request(
        app,
        Method::GET,
        "/api/system/client",
        &[(header::USER_AGENT.as_str(), &user_agent_matching_server())],
        Body::empty(),
    )
    .await;
    assert_eq!(status, 200, "body={}", String::from_utf8_lossy(&bytes));
    assert_eq!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok()),
        Some("application/octet-stream")
    );
    assert!(!bytes.is_empty());
}
