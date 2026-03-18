//! sharing-server - HTTP 文件共享服务
//!
//! 提供基于 Axum 的 HTTP 服务，支持目录浏览与文件下载。

mod access;
mod file_ops_handler;
mod items_handler;
mod handlers;
mod index;
mod routes;
mod search_handler;
mod upload_handler;
mod vfs;
mod zip_handler;

pub use index::{build_index, load_index, search_index, IndexEntry};
pub use zip_handler::clear_zip_cache;

pub use routes::create_router;
pub use handlers::ServerState;
