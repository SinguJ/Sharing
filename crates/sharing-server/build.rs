//! 构建前执行：在 web-share 目录下运行 npm ci 与 npm run build，
//! 产出 dist/ 供 include_dir 嵌入。若 npm 不可用则报错。

use std::process::Command;

fn main() {
    // 项目根目录（ workspace 根）
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let workspace_root = std::path::PathBuf::from(&manifest_dir)
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let web_share_dir = workspace_root.join("web-share");
    let dist_dir = web_share_dir.join("dist");

    // 若 dist 已存在且 package.json 未变更，可跳过构建（可选优化）
    let pkg_json = web_share_dir.join("package.json");
    if !web_share_dir.exists() || !pkg_json.exists() {
        panic!(
            "web-share 目录或 package.json 不存在，请先创建 Vite 前端项目于 {}",
            web_share_dir.display()
        );
    }

    println!("cargo:rerun-if-changed=../../web-share/package.json");
    println!("cargo:rerun-if-changed=../../web-share/vite.config.ts");
    println!("cargo:rerun-if-changed=../../web-share/index.html");
    println!("cargo:rerun-if-changed=../../web-share/src");

    // Windows 下使用 npm.cmd
    let npm = if cfg!(target_os = "windows") {
        "npm.cmd"
    } else {
        "npm"
    };

    // 运行 npm ci && npm run build
    let status = Command::new(npm)
        .args(["ci"])
        .current_dir(&web_share_dir)
        .status();

    if status.is_err() {
        panic!(
            "执行 npm 失败，请确保已安装 Node.js 18+ 与 npm。\
            构建 Sharing 需要先构建前端。"
        );
    }
    if !status.unwrap().success() {
        panic!("npm ci 失败");
    }

    let status = Command::new(npm)
        .args(["run", "build"])
        .current_dir(&web_share_dir)
        .status();

    if status.is_err() || !status.unwrap().success() {
        panic!("npm run build 失败");
    }

    if !dist_dir.exists() {
        panic!("构建后未找到 web-share/dist 目录");
    }
}
