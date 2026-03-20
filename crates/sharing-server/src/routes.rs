//! 路由定义
//!
//! RESTful API 设计，无 legacy 兼容。Web 共享页来自本 crate `ui/` 的构建产物，通过 include_dir 内嵌。

use axum::{
    extract::Path,
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use include_dir::{Dir, File};
use tower_http::cors::CorsLayer;

use crate::handlers::{download_sharing, get_protected_mounts, list_roots, platform, ServerState};
use crate::items_handler::{
    delete_items, get_items, get_items_content, get_items_preview, head_items, patch_items,
    post_content_grant, post_items,
};
use crate::search_handler::search;
use sharing_core::Config;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

/// 内嵌的共享页构建产物（由 build.rs 在 ui/ 下 npm build 生成）
#[allow(dead_code)]
static WEB_DIST: Dir<'_> = include_dir::include_dir!("$CARGO_MANIFEST_DIR/ui/dist");

/// 创建 Axum 路由
pub fn create_router(config: Config) -> Router {
    let state = ServerState {
        config: config.clone(),
        content_download_grants: Arc::new(Mutex::new(HashMap::new())),
    };

    Router::new()
        .route("/api/system/platform", get(platform))
        .route("/api/system/client", get(download_sharing))
        .route("/api/search", get(search))
        .route("/api/roots", get(list_roots))
        .route(
            "/api/roots/:root/protected-mounts",
            get(get_protected_mounts),
        )
        .route(
            "/api/roots/:root/items",
            get(get_items)
                .head(head_items)
                .post(post_items)
                .patch(patch_items)
                .delete(delete_items),
        )
        .route("/api/roots/:root/items/content", get(get_items_content))
        .route(
            "/api/roots/:root/items/content-grant",
            post(post_content_grant),
        )
        .route("/api/roots/:root/items/preview", get(get_items_preview))
        .route("/", get(redirect_to_share))
        .route("/share", get(serve_share_index))
        .route("/share/", get(serve_share_index))
        .route("/share/*path", get(serve_share_path))
        .with_state(state)
        .layer(CorsLayer::permissive())
}

/// 站点根路径 → 共享页枢纽 `/share`（由前端决定多根选择或单根再跳 `/share/{root}`）
async fn redirect_to_share() -> axum::response::Redirect {
    axum::response::Redirect::to("/share")
}

/// 提供共享页 index.html（/share、/share/）
async fn serve_share_index() -> impl IntoResponse {
    serve_share_html()
}

/// 处理 /share/*path：assets 下为静态文件，其余返回 index.html（SPA 回退）
async fn serve_share_path(Path(path): Path<String>) -> Response {
    let path = path.trim_start_matches('/');
    if path.starts_with("assets/") {
        if let Some(file) = WEB_DIST.get_file(path) {
            return serve_embedded_file(path, file);
        }
    }
    if let Some(file) = WEB_DIST.get_file(path) {
        return serve_embedded_file(path, file);
    }
    serve_share_html().into_response()
}

fn serve_share_html() -> axum::response::Html<&'static str> {
    let html = WEB_DIST
        .get_file("index.html")
        .and_then(|f| f.contents_utf8())
        .unwrap_or(r#"<!DOCTYPE html><html><body>Sharing</body></html>"#);
    axum::response::Html(html)
}

fn serve_embedded_file(path: &str, file: &File) -> Response {
    let contents = file.contents().to_vec();
    let mime = mime_guess::from_path(path)
        .first_raw()
        .unwrap_or("application/octet-stream");
    let mut res = Response::new(axum::body::Body::from(
        contents.into_iter().collect::<Vec<u8>>(),
    ));
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        mime.parse()
            .unwrap_or_else(|_| "application/octet-stream".parse().unwrap()),
    );
    res
}
