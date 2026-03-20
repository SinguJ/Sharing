//! Tauri 2 构建脚本：在调用 `tauri_build` 之前按需构建管理端 Web（Vite）。
//!
//! - **debug**：通过 `cargo:rerun-if-changed` 监听 `ui/` 源码与配置；若 `dist` 缺失或任一输入新于
//!   `dist/index.html`，则执行 `npm ci` + `npm run build`。
//! - **release**：只要本脚本被执行，就**始终**完整跑一遍 `npm ci` + `npm run build`（不做 mtime 跳过），
//!   保证发布构建总是带上当前依赖锁与最新前端产物。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// 读取路径的最后修改时间；失败则返回 `None`（例如路径不存在）。
fn path_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// 取两个时间中较新的一个。
fn max_time(a: Option<SystemTime>, b: Option<SystemTime>) -> Option<SystemTime> {
    match (a, b) {
        (Some(x), Some(y)) => Some(if x > y { x } else { y }),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

/// 递归遍历目录，返回树下所有常规文件的最新 mtime（不含目录本身的 mtime 语义，仅文件）。
fn tree_max_mtime(dir: &Path) -> Option<SystemTime> {
    if !dir.is_dir() {
        return None;
    }
    let mut max: Option<SystemTime> = None;
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return None,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            max = max_time(max, tree_max_mtime(&p));
        } else {
            max = max_time(max, path_mtime(&p));
        }
    }
    max
}

/// 声明：这些路径任一变更都会让 Cargo 重新执行本 `build.rs`。
///
/// **注意**：一旦 `build.rs` 输出任意 `cargo:rerun-if-*`，Cargo 将不再使用「包内任意文件变更即重跑脚本」的默认规则，
/// 因此必须显式列出本 crate 的 Rust 源码与 Tauri 配置，否则仅改 `.rs` 时 `tauri_build` 不会更新。
fn emit_rerun_if_changed(manifest_dir: &Path) {
    const UI_REL_PATHS: &[&str] = &[
        "../ui/package.json",
        "../ui/package-lock.json",
        "../ui/vite.config.ts",
        "../ui/index.html",
        "../ui/tsconfig.json",
        "../ui/tsconfig.app.json",
        "../ui/tsconfig.node.json",
        "../ui/src",
    ];
    for rel in UI_REL_PATHS {
        if manifest_dir.join(rel).exists() {
            println!("cargo:rerun-if-changed={rel}");
        }
    }

    const CRATE_REL_PATHS: &[&str] = &[
        "build.rs",
        "Cargo.toml",
        "tauri.conf.json",
        "tauri-vite.conf.json",
        "src",
        "capabilities",
        "icons",
    ];
    for rel in CRATE_REL_PATHS {
        if manifest_dir.join(rel).exists() {
            println!("cargo:rerun-if-changed={rel}");
        }
    }
}

/// 计算「前端输入」侧的最新修改时间，用于与 `dist/index.html` 比较。
fn ui_inputs_max_mtime(ui_dir: &Path) -> Option<SystemTime> {
    let mut max = None;
    let files = [
        "package.json",
        "package-lock.json",
        "vite.config.ts",
        "index.html",
        "tsconfig.json",
        "tsconfig.app.json",
        "tsconfig.node.json",
    ];
    for name in files {
        let p = ui_dir.join(name);
        if p.is_file() {
            max = max_time(max, path_mtime(&p));
        }
    }
    max_time(max, tree_max_mtime(&ui_dir.join("src")))
}

/// 在 `ui_dir` 下执行 npm；Windows 使用 `npm.cmd`。
fn run_npm_in_ui(ui_dir: &Path) {
    let npm = if cfg!(target_os = "windows") {
        "npm.cmd"
    } else {
        "npm"
    };

    let status = Command::new(npm).args(["ci"]).current_dir(ui_dir).status();
    if status.is_err() {
        panic!(
            "执行 npm 失败，请确保已安装 Node.js 18+ 与 npm。\
             管理端需要先构建 `crates/sharing-manager/ui`。"
        );
    }
    if !status.unwrap().success() {
        panic!("管理端 ui 目录下 `npm ci` 失败");
    }

    let status = Command::new(npm)
        .args(["run", "build"])
        .current_dir(ui_dir)
        .status();
    if status.is_err() || !status.unwrap().success() {
        panic!("管理端 ui 目录下 `npm run build` 失败");
    }

    let dist_index = ui_dir.join("dist/index.html");
    if !dist_index.is_file() {
        panic!("构建后未找到 {}", dist_index.display());
    }
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ui_dir = manifest_dir.join("../ui");
    let ui_dir = fs::canonicalize(&ui_dir).unwrap_or_else(|_| ui_dir.clone());

    let pkg_json = ui_dir.join("package.json");
    if !ui_dir.is_dir() || !pkg_json.is_file() {
        panic!(
            "管理端 ui 目录或 package.json 不存在，请将 Vite 前端置于 {}",
            ui_dir.display()
        );
    }

    emit_rerun_if_changed(&manifest_dir);

    let profile = std::env::var("PROFILE").unwrap_or_default();
    let dist_index = ui_dir.join("dist/index.html");

    let run_frontend = if profile == "release" {
        // release：不做增量跳过，每次执行本脚本都完整重装依赖并构建前端
        true
    } else {
        // debug：`dist` 不存在，或任一输入比产物新，则需要重编
        match path_mtime(&dist_index) {
            None => true,
            Some(out_mtime) => match ui_inputs_max_mtime(&ui_dir) {
                None => true,
                Some(in_mtime) => in_mtime > out_mtime,
            },
        }
    };

    if run_frontend {
        run_npm_in_ui(&ui_dir);
    }

    tauri_build::build()
}
