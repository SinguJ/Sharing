//! 文件检索 API
//!
//! 基于索引支持文件名、文件类型筛选。索引由管理端在后台时触发构建。

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::handlers::{check_access_code, ServerState};
use crate::index::{load_index, search_index};
use crate::vfs::get_vfs;

/// 检索查询参数
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub root: String,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub ext: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
}

/// 检索 API：GET /api/search
/// 需索引已构建，否则返回空列表
pub async fn search(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Response {
    if let Err(resp) = check_access_code(&state, &query.root, "/", &headers, query.code.as_ref()) {
        return *resp;
    }
    if get_vfs(&state.config, &query.root).is_none() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"error": "共享目录或虚拟挂载不存在"})),
        )
            .into_response();
    }

    let index = match load_index() {
        Some(idx) => idx,
        None => {
            return (
                StatusCode::OK,
                axum::Json(serde_json::json!({"entries": []})),
            )
                .into_response();
        }
    };

    let q = query
        .q
        .as_ref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.as_str());
    let ext = query
        .ext
        .as_ref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.as_str());
    let entries: Vec<serde_json::Value> = search_index(&index, &query.root, q, ext)
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "path": e.path,
                "name": e.name,
                "is_dir": e.is_dir,
            })
        })
        .collect();

    (
        StatusCode::OK,
        axum::Json(serde_json::json!({ "entries": entries })),
    )
        .into_response()
}
