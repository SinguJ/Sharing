//! 构建前执行：在本 crate 的 `ui/`（Vite 共享页源码）下运行 npm ci 与 npm run build，
//! 产出 `ui/dist/` 供 include_dir 嵌入。若 npm 不可用则报错。

use std::path::PathBuf;
use std::process::Command;

fn main() {
    // sharing-server crate 根目录（含 Cargo.toml）
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let ui_dir = PathBuf::from(&manifest_dir).join("ui");
    let dist_dir = ui_dir.join("dist");

    let pkg_json = ui_dir.join("package.json");
    if !ui_dir.exists() || !pkg_json.exists() {
        panic!(
            "ui 目录或 package.json 不存在，请将 Vite 前端项目置于 {}",
            ui_dir.display()
        );
    }

    // 相对路径以本 crate 的 Cargo.toml 所在目录为基准
    println!("cargo:rerun-if-changed=ui/package.json");
    println!("cargo:rerun-if-changed=ui/vite.config.ts");
    println!("cargo:rerun-if-changed=ui/index.html");
    println!("cargo:rerun-if-changed=ui/src");

    // Windows 下使用 npm.cmd
    let npm = if cfg!(target_os = "windows") {
        "npm.cmd"
    } else {
        "npm"
    };

    let status = Command::new(npm).args(["ci"]).current_dir(&ui_dir).status();

    if status.is_err() {
        panic!(
            "执行 npm 失败，请确保已安装 Node.js 18+ 与 npm。\
            构建 Sharing 需要先构建共享页前端。"
        );
    }
    if !status.unwrap().success() {
        panic!("npm ci 失败");
    }

    let status = Command::new(npm)
        .args(["run", "build"])
        .current_dir(&ui_dir)
        .status();

    if status.is_err() || !status.unwrap().success() {
        panic!("npm run build 失败");
    }

    if !dist_dir.exists() {
        panic!("构建后未找到 ui/dist 目录");
    }
}
