# Sharing

局域网 HTTP 文件共享软件，通过 Web 服务分享文件，配备 Tauri 管理客户端。

## 功能

- **HTTP 文件共享**：在局域网内通过 Web 访问共享文件
- **Web 界面**：可交互的文件浏览、下载
- **管理客户端**：系统托盘、双击打开管理界面，配置共享目录与启停服务

## 技术栈

- Rust + Axum（HTTP 服务）
- Tauri（管理端 GUI）
- Vue 3 + Vite + TypeScript + PrimeVue（共享页与管理端界面，构建产物由对应 crate 消费）

## 快速开始

```bash
# 管理端 GUI（workspace 默认）：先构建前端，再启动 Tauri（cargo run 不会自动起 Vite）
npm --prefix crates/sharing-manager/ui ci
npm --prefix crates/sharing-manager/ui run build
cargo run

# 管理端 + Vue 热重载（需已安装 tauri-cli，如 cargo install tauri-cli）
cd crates/sharing-manager/src-tauri && cargo tauri dev --config ./tauri-vite.conf.json

# 仅运行 HTTP 服务（调试用，需先配置共享目录）
cargo run -p sharing-server
```

说明：`tauri.conf.json` 中 `devUrl` 为 `null`，避免仅执行 `cargo run` 时 WebView 访问未启动的 `localhost:5173`。详见 [crates/sharing-manager/src-tauri/DEV.md](crates/sharing-manager/src-tauri/DEV.md)。

## 使用说明

1. 在项目根目录执行 `cargo run` 启动管理端
2. 点击「+ 添加目录」选择要共享的文件夹，可为每个目录设置别名
3. 配置监听地址和端口后，点击「保存配置」
4. 点击「启动服务」，双击系统托盘图标可打开/显示管理窗口
5. 在局域网内其他设备访问显示的分享链接即可浏览文件

## 项目结构

```
Sharing/
├── crates/
│   ├── sharing-core/      # 核心逻辑
│   ├── sharing-server/    # HTTP 服务（内含 ui：共享页前端源码）
│   └── sharing-manager/   # Tauri 管理端（内含 ui：管理界面前端源码）
└── assets/                # 图标等
```
