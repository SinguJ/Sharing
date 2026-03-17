# Sharing

局域网 HTTP 文件共享软件，通过 Web 服务分享文件，配备 Tauri 管理客户端。

## 功能

- **HTTP 文件共享**：在局域网内通过 Web 访问共享文件
- **Web 界面**：可交互的文件浏览、下载
- **管理客户端**：系统托盘、双击打开管理界面，配置共享目录与启停服务

## 技术栈

- Rust + Axum（HTTP 服务）
- Tauri（管理端 GUI）
- HTML + CSS + JavaScript（Web 界面）

## 快速开始

```bash
# 开发模式运行管理端（推荐）
cd crates/sharing-manager/src-tauri && cargo tauri dev

# 仅运行 HTTP 服务（CLI，需先配置共享目录）
cargo run -p sharing-server
```

## 使用说明

1. 启动管理端后，在配置中添加共享目录（JSON 格式，如 `[{"path":"D:/Share","alias":"我的共享","enabled":true}]`）
2. 保存配置后点击「启动服务」
3. 双击系统托盘图标可打开/显示管理窗口
4. 在局域网内其他设备访问显示的分享链接即可浏览文件

## 项目结构

```
Sharing/
├── crates/
│   ├── sharing-core/      # 核心逻辑
│   ├── sharing-server/    # HTTP 服务
│   └── sharing-manager/   # Tauri 管理端
├── web/                   # 共享页面静态资源
└── assets/                # 图标等
```
