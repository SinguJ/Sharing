//! sharing-server CLI 入口
//!
//! 可独立运行 HTTP 文件共享服务。

use sharing_core::Config;
use sharing_server::create_router;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load()?;

    if config.virtual_file_systems.is_empty() {
        eprintln!("未配置虚拟文件系统，请先在管理端添加");
        std::process::exit(1);
    }

    let addr = format!("{}:{}", config.server.host, config.server.port);
    let listener = TcpListener::bind(&addr).await?;
    println!("Sharing 服务已启动: http://{}", addr);

    let app = create_router(config);
    axum::serve(listener, app).await?;
    Ok(())
}
