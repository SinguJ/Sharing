//! sharing-server CLI 入口
//!
//! 可独立运行 HTTP 文件共享服务。

use sharing_core::Config;
use sharing_server::create_router;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;

    if config.shared_dirs.is_empty() {
        eprintln!("未配置共享目录，请先在管理端添加共享目录");
        std::process::exit(1);
    }

    let addr = format!("{}:{}", config.server.host, config.server.port);
    let listener = TcpListener::bind(&addr).await?;
    println!("Sharing 服务已启动: http://{}", addr);

    let app = create_router(config);
    axum::serve(listener, app).await?;
    Ok(())
}
