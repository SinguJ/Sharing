//! 路由定义

use axum::{
    http::header,
    routing::get,
    Router,
};
use tower_http::cors::CorsLayer;

use crate::handlers::{download_sharing, list_dir, list_roots, platform, serve_file, ServerState};
use crate::zip_handler::serve_zip;
use sharing_core::Config;

/// 创建 Axum 路由
pub fn create_router(config: Config) -> Router {
    let state = ServerState {
        config: config.clone(),
    };

    Router::new()
        .route("/api/roots", get(list_roots))
        .route("/api/list", get(list_dir))
        .route("/api/file", get(serve_file))
        .route("/api/zip", get(serve_zip))
        .route("/api/platform", get(platform))
        .route("/api/download-sharing", get(download_sharing))
        .route("/web/css/style.css", get(serve_css))
        .route("/web/js/app.js", get(serve_js))
        .route("/", get(redirect_to_share))
        .route("/share", get(serve_index))
        .route("/share/*path", get(serve_index))
        .with_state(state)
        .layer(CorsLayer::permissive())
}

/// 根路径重定向到 /share
async fn redirect_to_share() -> axum::response::Redirect {
    axum::response::Redirect::to("/share")
}

/// 提供 Web 前端页面（index.html）
async fn serve_index() -> impl axum::response::IntoResponse {
    let html = include_str!("../../../web/index.html");
    axum::response::Html(html)
}

/// 提供 CSS
async fn serve_css() -> impl axum::response::IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../../../web/css/style.css"),
    )
}

/// 提供 JS
async fn serve_js() -> impl axum::response::IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../../../web/js/app.js"),
    )
}
