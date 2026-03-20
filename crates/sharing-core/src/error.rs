//! 统一错误类型定义

use thiserror::Error;

/// 错误类型
#[derive(Debug, Error)]
pub enum Error {
    /// 配置相关错误
    #[error("配置错误: {0}")]
    Config(String),

    /// 路径相关错误
    #[error("路径错误: {0}")]
    Path(String),

    /// IO 错误
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    /// 序列化错误
    #[error("序列化错误: {0}")]
    Serde(#[from] serde_json::Error),
}

/// 结果类型别名
pub type Result<T> = std::result::Result<T, Error>;
