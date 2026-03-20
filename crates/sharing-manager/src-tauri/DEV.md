# 管理端开发说明（Tauri + Vite）

## 为何 `tauri.conf.json` 里 `devUrl` 为 `null`？

`cargo run` **不会**执行 `beforeDevCommand`，也不会自动启动 Vite。若配置了 `devUrl: "http://localhost:5173"`，调试版窗口会去连本机 5173 端口，而 Vite 未启动时就会出现 **localhost 拒绝连接**。

将 `devUrl` 设为 `null` 后，调试与发布均从 `frontendDist`（`../ui/dist`）加载静态资源，与「先构建前端再跑 Rust」的流程一致。

## 日常怎么跑？

1. **与 README 一致：`cargo run`（workspace 默认）**  
   `build.rs` 会在调用 `tauri_build` 前处理前端：**debug** 下若 `../ui/dist` 落后于源码/锁文件则执行 `npm ci` + `npm run build`；**release** 下只要构建脚本执行就会完整跑一遍 npm。一般无需再手动 `npm run build`。

   ```bash
   cargo run
   ```

2. **需要 Vue 热重载：使用 Tauri CLI 并合并 Vite 配置**

   在 `src-tauri` 目录执行（会启动 Vite 并等待 5173 就绪）：

   ```bash
   cd crates/sharing-manager/src-tauri
   cargo tauri dev --config ./tauri-vite.conf.json
   ```

   `tauri-vite.conf.json` 仅覆盖 `devUrl` 与 `beforeDevCommand`，其余仍继承 `tauri.conf.json`。
