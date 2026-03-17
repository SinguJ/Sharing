//! sharing-server - HTTP 文件共享服务
//!
//! 提供基于 Axum 的 HTTP 服务，支持目录浏览与文件下载。

mod file_ops_handler;
mod handlers;
mod routes;
mod upload_handler;
mod zip_handler;

pub use zip_handler::clear_zip_cache;

pub use routes::create_router;
pub use handlers::ServerState;
