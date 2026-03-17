//! sharing-server - HTTP 文件共享服务
//!
//! 提供基于 Axum 的 HTTP 服务，支持目录浏览与文件下载。

mod handlers;
mod routes;

pub use routes::create_router;
pub use handlers::ServerState;
