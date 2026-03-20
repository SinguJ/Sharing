//! 目录打包下载：将目录压缩为 ZIP 并以**流式**传输
//!
//! - **缓存命中**：直接从磁盘缓存文件 `ReaderStream` 输出，不占用整包内存。
//! - **缓存位置**：落在**系统临时目录**（`std::env::temp_dir()/Sharing/zip`），便于系统在空间紧张或清理策略下自动回收；管理端仍可调用 [`clear_zip_cache`] 手动清空。
//! - **未缓存**：用 `async_zip` 边压缩边写入「磁盘临时文件 + HTTP 通道」（Tee），客户端实时收流；
//!   完成后若体积 < 阈值则 `rename` 为缓存，否则删除临时文件。
//!
//! 说明：旧版 `zip::ZipWriter` 依赖 `Seek`，必须先落盘再整读；现改用带数据描述符的异步写入，满足「zip stream → client, cache」。

use async_zip::tokio::write::ZipFileWriter;
use async_zip::{AttributeCompatibility, Compression, ZipEntryBuilder};
use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bytes::Bytes;
use futures_lite::io::AsyncWriteExt;
use serde::Deserialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{ready, Context, Poll};
use tokio::io::{AsyncReadExt, AsyncWrite};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::io::ReaderStream;
use tokio_util::sync::PollSender;
use walkdir::WalkDir;

use crate::handlers::{check_access_code, resolve_root_path, ServerState};

/// 目录 ZIP 下载查询参数
#[derive(Debug, Deserialize)]
pub struct ZipQuery {
    pub root: String,
    pub path: String,
    /// 访问码（可选，也可通过 Cookie 传递）
    pub code: Option<String>,
}

/// 获取 ZIP 缓存目录：固定放在系统临时目录下，由操作系统在适当时机清理（与用户配置目录 `dirs::cache_dir` 区分，避免长期占用「应用缓存」位）
fn zip_cache_dir() -> PathBuf {
    std::env::temp_dir().join("Sharing").join("zip")
}

/// 生成缓存文件名（root+path 的简单哈希）
fn cache_key(root: &str, path: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    root.hash(&mut hasher);
    path.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

/// 将 `async_zip::error::ZipError` 转成 `std::io::Error`，便于经 HTTP 流向上游报告失败
fn zip_err_to_io(e: async_zip::error::ZipError) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

/// 同时写磁盘缓存文件并把相同字节推入 `mpsc`，实现「边打包边下发客户端」
///
/// 当通道背压时，已写入文件的数据会积压在 `pending_chunks`，在后续 `poll_write` / `poll_flush` 中继续推送，
/// 保证**先落盘、再排队发往客户端**，避免缓存文件与流内容不一致。
struct ZipTeeWriter {
    /// 本地 `.part` 文件，供成功后 rename 为缓存或删除
    file: tokio::fs::File,
    /// 可在 `poll_write` 里 `poll_reserve` / `send_item` 的发送端
    poll_tx: PollSender<std::io::Result<Bytes>>,
    /// 与 `poll_tx` 同源克隆，供 `close()` 后异步 `send` 排空队列（不经过 Poll 上下文）
    async_tx: mpsc::Sender<std::io::Result<Bytes>>,
    /// 已写入磁盘、尚未成功 `start_send` 的片段（FIFO）
    pending_chunks: VecDeque<Bytes>,
    /// 当前正卡在 `poll_ready` 的片段（避免丢数据）
    flushing: Option<Bytes>,
    /// 已写入文件的总字节数（用于缓存大小阈值判断）
    written_to_file: u64,
}

impl ZipTeeWriter {
    fn new(file: tokio::fs::File, async_tx: mpsc::Sender<std::io::Result<Bytes>>) -> Self {
        Self {
            file,
            poll_tx: PollSender::new(async_tx.clone()),
            async_tx,
            pending_chunks: VecDeque::new(),
            flushing: None,
            written_to_file: 0,
        }
    }

    /// 把队列里剩余数据全部异步推到通道（`close()` 之后调用，因此不再有新的 `poll_write`）
    async fn drain_pending_to_client(mut self) -> std::io::Result<()> {
        loop {
            let chunk = match self
                .flushing
                .take()
                .or_else(|| self.pending_chunks.pop_front())
            {
                Some(c) => c,
                None => break,
            };
            self.async_tx
                .send(Ok(chunk))
                .await
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "客户端已断开"))?;
        }
        Ok(())
    }

    fn get_written_len(&self) -> u64 {
        self.written_to_file
    }

    /// 优先把积压片段推入通道，直到通道阻塞或队列空
    fn poll_flush_queue(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = self.as_mut().get_mut();
        loop {
            let chunk = match this
                .flushing
                .take()
                .or_else(|| this.pending_chunks.pop_front())
            {
                Some(c) => c,
                None => return Poll::Ready(Ok(())),
            };
            match this.poll_tx.poll_reserve(cx) {
                Poll::Pending => {
                    this.flushing = Some(chunk);
                    return Poll::Pending;
                }
                Poll::Ready(Err(_)) => {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::BrokenPipe,
                        "客户端已断开",
                    )));
                }
                Poll::Ready(Ok(())) => {
                    if let Err(_e) = this.poll_tx.send_item(Ok(chunk)) {
                        return Poll::Ready(Err(std::io::Error::new(
                            std::io::ErrorKind::BrokenPipe,
                            "客户端已断开",
                        )));
                    }
                }
            }
        }
    }
}

impl AsyncWrite for ZipTeeWriter {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        ready!(self.as_mut().poll_flush_queue(cx))?;
        let this = self.as_mut().get_mut();
        let n = ready!(Pin::new(&mut this.file).poll_write(cx, buf))?;
        if n == 0 {
            return Poll::Ready(Ok(0));
        }
        this.written_to_file += n as u64;
        let chunk = Bytes::copy_from_slice(&buf[..n]);
        let mut pinned = self;
        let this = pinned.as_mut().get_mut();
        match this.poll_tx.poll_reserve(cx) {
            Poll::Pending => {
                this.pending_chunks.push_back(chunk);
            }
            Poll::Ready(Err(_)) => {
                return Poll::Ready(Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "客户端已断开",
                )));
            }
            Poll::Ready(Ok(())) => {
                if this.poll_tx.send_item(Ok(chunk)).is_err() {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::BrokenPipe,
                        "客户端已断开",
                    )));
                }
            }
        }
        Poll::Ready(Ok(n))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        ready!(self.as_mut().poll_flush_queue(cx))?;
        Pin::new(&mut self.get_mut().file).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        ready!(self.as_mut().poll_flush(cx))?;
        Pin::new(&mut self.get_mut().file).poll_shutdown(cx)
    }
}

/// 递归将目录写入异步 ZIP（流式条目 + 空目录用 Stored 整包写入）
async fn add_dir_to_zip_async(
    writer: &mut ZipFileWriter<&mut ZipTeeWriter>,
    dir_path: &Path,
    prefix: &str,
) -> Result<(), async_zip::error::ZipError> {
    for entry in WalkDir::new(dir_path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        let name = path.strip_prefix(dir_path).unwrap_or(path);
        let name_str = name.to_string_lossy().replace('\\', "/");
        if name_str.is_empty() {
            continue;
        }
        let full_name = if prefix.is_empty() {
            name_str.clone()
        } else {
            format!("{}/{}", prefix, name_str)
        };

        if path.is_dir() {
            let dir_name = if full_name.ends_with('/') {
                full_name
            } else {
                full_name + "/"
            };
            let builder = ZipEntryBuilder::new(dir_name.into(), Compression::Stored)
                .attribute_compatibility(AttributeCompatibility::Unix)
                .unix_permissions(0o755);
            writer.write_entry_whole(builder, &[]).await?;
        } else {
            let parts: Vec<_> = name_str.split('/').collect();
            if parts.iter().any(|p| p.starts_with('.')) {
                continue;
            }
            let mut file = tokio::fs::File::open(path).await?;
            let builder = ZipEntryBuilder::new(full_name.into(), Compression::Deflate)
                .attribute_compatibility(AttributeCompatibility::Unix)
                .unix_permissions(0o644);
            let mut entry_writer = writer.write_entry_stream(builder).await?;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = file.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                entry_writer.write_all(&buf[..n]).await?;
            }
            entry_writer.close().await?;
        }
    }
    Ok(())
}

/// 从已有缓存文件流式响应（带 Content-Length）
async fn response_from_cache_file(cache_path: &Path, filename: &str) -> std::io::Result<Response> {
    let meta = tokio::fs::metadata(cache_path).await?;
    let file = tokio::fs::File::open(cache_path).await?;
    let stream = ReaderStream::new(file);
    let mut res = Response::new(Body::from_stream(stream));
    res.headers_mut()
        .insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    if let Ok(v) = meta.len().to_string().parse() {
        res.headers_mut().insert(header::CONTENT_LENGTH, v);
    }
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{}\"", filename)
            .parse()
            .unwrap(),
    );
    Ok(res)
}

/// 边压缩边向客户端推流，并并行写入 `.part` 缓存文件
fn spawn_streaming_zip_job(
    full_path: PathBuf,
    archive_name: String,
    cache_dir: PathBuf,
    key: String,
    cache_path: PathBuf,
    tx: mpsc::Sender<std::io::Result<Bytes>>,
) {
    const CACHE_THRESHOLD: u64 = 1024 * 1024 * 1024; // 1GB
    let part_path = cache_dir.join(format!("{}.part", key));

    tokio::spawn(async move {
        let _ = tokio::fs::create_dir_all(&cache_dir).await;

        let file = match tokio::fs::File::create(&part_path).await {
            Ok(f) => f,
            Err(e) => {
                let _ = tx.send(Err(e)).await;
                return;
            }
        };

        let mut tee = ZipTeeWriter::new(file, tx.clone());
        let zip_build = async {
            let mut writer = ZipFileWriter::with_tokio(&mut tee);
            add_dir_to_zip_async(&mut writer, &full_path, &archive_name).await?;
            writer.close().await?;
            Ok::<_, async_zip::error::ZipError>(())
        }
        .await;

        if let Err(e) = zip_build {
            let _ = tx.send(Err(zip_err_to_io(e))).await;
            let _ = tokio::fs::remove_file(&part_path).await;
            return;
        }

        if let Err(e) = tee.file.sync_all().await {
            let _ = tx.send(Err(e)).await;
            let _ = tokio::fs::remove_file(&part_path).await;
            return;
        }

        let written = tee.get_written_len();

        if let Err(e) = tee.drain_pending_to_client().await {
            let _ = tx.send(Err(e)).await;
            let _ = tokio::fs::remove_file(&part_path).await;
            return;
        }

        if written < CACHE_THRESHOLD {
            let _ = tokio::fs::rename(&part_path, &cache_path).await;
        } else {
            let _ = tokio::fs::remove_file(&part_path).await;
        }
        // 显式 drop：关闭 Body 流，客户端收到完整 ZIP
        drop(tx);
    });
}

/// 目录 ZIP 下载 API（常规路径：校验访问码 / 加密头）
pub async fn serve_zip(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<ZipQuery>,
) -> Response {
    serve_zip_impl(&state, &headers, &query, false).await
}

/// 在 `items` 已用一次性 `grant` 完成鉴权后调用，避免重复 `check_access_code`（否则目录流会 403）
pub async fn serve_zip_trusted(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<ZipQuery>,
) -> Response {
    serve_zip_impl(&state, &headers, &query, true).await
}

async fn serve_zip_impl(
    state: &ServerState,
    headers: &HeaderMap,
    query: &ZipQuery,
    skip_access_check: bool,
) -> Response {
    if !skip_access_check {
        if let Err(resp) = check_access_code(
            state,
            &query.root,
            &query.path,
            headers,
            query.code.as_ref(),
        ) {
            return *resp;
        }
    }
    let (full_path, perms) = match resolve_root_path(state, &query.root, &query.path) {
        Some(p) => p,
        None => {
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({"error": "路径不存在"})),
            )
                .into_response()
        }
    };

    if !full_path.exists() {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({"error": "路径不存在"})),
        )
            .into_response();
    }

    if !full_path.is_dir() {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({"error": "只能打包目录"})),
        )
            .into_response();
    }

    if !perms.dir_download {
        return (
            StatusCode::FORBIDDEN,
            axum::Json(serde_json::json!({"error": "无目录打包下载权限"})),
        )
            .into_response();
    }

    let archive_name: String = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let cache_dir = zip_cache_dir();
    let key = cache_key(&query.root, &query.path);
    let cache_path = cache_dir.join(format!("{}.zip", key));
    let filename = format!("{}.zip", archive_name);

    // 缓存命中：直接磁盘流式读出（同样不整包进内存）
    if cache_path.is_file() {
        match response_from_cache_file(&cache_path, &filename).await {
            Ok(res) => return res,
            Err(_) => {
                // 缓存损坏或读失败时退回实时打包，避免用户无响应
            }
        }
    }

    let (tx, rx) = mpsc::channel::<std::io::Result<Bytes>>(32);
    spawn_streaming_zip_job(full_path, archive_name, cache_dir, key, cache_path, tx);

    let stream = ReceiverStream::new(rx);
    let mut res = Response::new(Body::from_stream(stream));
    res.headers_mut()
        .insert(header::CONTENT_TYPE, "application/zip".parse().unwrap());
    // 流式生成，长度未知，不设置 Content-Length
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{}\"", filename)
            .parse()
            .unwrap(),
    );
    res
}

/// 清除 ZIP 缓存（供管理端调用；与系统自动清理临时目录互补，不冲突）
pub fn clear_zip_cache() -> std::io::Result<()> {
    let cache_dir = zip_cache_dir();
    if cache_dir.exists() {
        std::fs::remove_dir_all(&cache_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
    }
    Ok(())
}
