/**
 * Sharing 管理界面 - 前端逻辑
 *
 * 使用 Tauri invoke 调用 Rust 端命令：
 * get_config, save_config, start_server, stop_server, get_server_status, get_local_ip
 *
 * 通过 withGlobalTauri 使用全局 window.__TAURI__.core.invoke
 */
function getInvoke() {
  return window.__TAURI__?.core?.invoke;
}

/** 获取完整分享链接（用本机 IP 替换 0.0.0.0） */
function getShareUrl(status, localIp) {
  if (!status.running || !localIp) return null;
  const addr = status.address || '';
  return addr.replace(/^http:\/\/[^:]+/, `http://${localIp}`);
}

/** 更新服务状态显示 */
async function refreshStatus() {
  const invoke = getInvoke();
  if (!invoke) return;

  const statusText = document.getElementById('status-text');
  const localIpEl = document.getElementById('local-ip');
  const serverAddr = document.getElementById('server-addr');
  const shareUrlEl = document.getElementById('share-url');
  const shareUrlWrap = document.getElementById('share-url-wrap');
  const btnStart = document.getElementById('btn-start');
  const btnStop = document.getElementById('btn-stop');

  try {
    const [status, ip] = await Promise.all([
      invoke('get_server_status'),
      invoke('get_local_ip').catch(() => null),
    ]);

    statusText.textContent = status.running ? '运行中' : '已停止';
    statusText.className = status.running ? 'running' : 'stopped';
    localIpEl.textContent = ip || '-';
    serverAddr.textContent = status.running ? status.address : '-';

    const shareUrl = getShareUrl(status, ip);
    if (shareUrl) {
      shareUrlWrap.style.display = 'block';
      shareUrl.textContent = shareUrl + '/share';
    } else {
      shareUrlWrap.style.display = 'none';
    }

    btnStart.disabled = status.running;
    btnStop.disabled = !status.running;
  } catch (e) {
    statusText.textContent = '错误: ' + String(e);
    localIpEl.textContent = '-';
    serverAddr.textContent = '-';
    shareUrlWrap.style.display = 'none';
  }
}

/** 加载配置到表单 */
async function loadConfig() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const config = await invoke('get_config');
    document.getElementById('config-host').value = config.server?.host ?? '0.0.0.0';
    document.getElementById('config-port').value = config.server?.port ?? 8080;
    document.getElementById('config-dirs').value = JSON.stringify(config.shared_dirs ?? [], null, 2);
  } catch (e) {
    console.error('加载配置失败:', e);
  }
}

/** 从表单保存配置 */
async function saveConfig() {
  const invoke = getInvoke();
  if (!invoke) return;
  const host = document.getElementById('config-host').value.trim() || '0.0.0.0';
  const port = parseInt(document.getElementById('config-port').value, 10) || 8080;
  let sharedDirs;
  try {
    sharedDirs = JSON.parse(document.getElementById('config-dirs').value || '[]');
  } catch {
    alert('共享目录 JSON 格式错误');
    return;
  }

  const config = {
    shared_dirs: sharedDirs,
    server: { host, port, allow_hidden: false, max_upload_size_mb: 0 },
    access: { require_password: false, password_hash: null },
  };

  try {
    await invoke('save_config', { config });
    alert('配置已保存');
  } catch (e) {
    alert('保存失败: ' + String(e));
  }
}

/** 启动服务 */
async function startServer() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const addr = await invoke('start_server');
    alert('服务已启动: ' + addr);
    await refreshStatus();
  } catch (e) {
    alert('启动失败: ' + String(e));
  }
}

/** 停止服务 */
async function stopServer() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    await invoke('stop_server');
    alert('已发送停止命令');
    await refreshStatus();
  } catch (e) {
    alert('停止失败: ' + String(e));
  }
}

/** 复制分享链接到剪贴板 */
async function copyShareUrl() {
  const shareUrlEl = document.getElementById('share-url');
  const url = shareUrlEl?.textContent;
  if (!url) {
    alert('暂无分享链接');
    return;
  }
  try {
    await navigator.clipboard.writeText(url);
    alert('已复制到剪贴板');
  } catch (e) {
    alert('复制失败: ' + String(e));
  }
}

/** 在浏览器中打开分享链接 */
async function openShareUrl() {
  const invoke = getInvoke();
  if (!invoke) return;
  const shareUrlEl = document.getElementById('share-url');
  const url = shareUrlEl?.textContent;
  if (!url) {
    alert('暂无分享链接');
    return;
  }
  try {
    await invoke('plugin:shell|open', { path: url });
  } catch (e) {
    alert('打开失败: ' + String(e));
  }
}

/** 添加共享目录（打开文件夹选择对话框） */
async function addSharedDir() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_folder_dialog');
    if (!path) return;
    const textarea = document.getElementById('config-dirs');
    let dirs = [];
    try {
      dirs = JSON.parse(textarea.value || '[]');
    } catch {}
    dirs.push({ path, alias: null, enabled: true });
    textarea.value = JSON.stringify(dirs, null, 2);
  } catch (e) {
    alert('选择目录失败: ' + String(e));
  }
}

// 初始化
document.addEventListener('DOMContentLoaded', () => {
  loadConfig();
  refreshStatus();

  document.getElementById('btn-refresh').addEventListener('click', refreshStatus);
  document.getElementById('btn-save').addEventListener('click', saveConfig);
  document.getElementById('btn-start').addEventListener('click', startServer);
  document.getElementById('btn-stop').addEventListener('click', stopServer);
  document.getElementById('btn-copy')?.addEventListener('click', copyShareUrl);
  document.getElementById('btn-open')?.addEventListener('click', openShareUrl);
  document.getElementById('btn-add-dir')?.addEventListener('click', addSharedDir);
});
