/**
 * Sharing 管理界面 - 前端逻辑
 *
 * 基于 virtual_file_systems 配置模型：每个 VFS 包含多个挂载
 */

function getInvoke() {
  return window.__TAURI__?.core?.invoke;
}

/** 虚拟文件系统数据（内存中的列表） */
let virtualFileSystems = [];

/** 获取完整分享链接 */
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
      shareUrlEl.textContent = shareUrl + '/share';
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

/** 默认权限对象 */
function defaultPerms() {
  return {
    download: true,
    dir_download: true,
    preview: true,
    upload: false,
    dir_upload: false,
    delete: false,
    rename: false,
    move: false,
    upload_max_file_mb: null,
    upload_allowed_ext: null,
    upload_denied_ext: null,
    download_allowed_ext: null,
    download_denied_ext: null,
    dir_download_max_files: null,
    dir_download_max_size_mb: null,
    preview_extensions: null,
  };
}

/** 权限配置弹窗：当前编辑的 vfsIndex, mountIndex, type */
let permsEditVfsIndex = -1;
let permsEditMountIndex = -1;

function openPermsModal(vfsIndex, mountIndex) {
  permsEditVfsIndex = vfsIndex;
  permsEditMountIndex = mountIndex;
  const vfs = virtualFileSystems[vfsIndex];
  const mount = vfs?.mounts?.[mountIndex];
  const p = mount?.permissions || defaultPerms();
  document.getElementById('perm-download').checked = p.download !== false;
  document.getElementById('perm-dir-download').checked = p.dir_download !== false;
  document.getElementById('perm-preview').checked = p.preview !== false;
  document.getElementById('perm-upload').checked = !!p.upload;
  document.getElementById('perm-dir-upload').checked = !!p.dir_upload;
  document.getElementById('perm-delete').checked = !!p.delete;
  document.getElementById('perm-rename').checked = !!p.rename;
  document.getElementById('perm-move').checked = !!p.move;
  document.getElementById('perm-upload-max-mb').value = p.upload_max_file_mb ?? '';
  document.getElementById('perm-upload-allowed').value = (p.upload_allowed_ext || []).join(', ');
  document.getElementById('perm-upload-denied').value = (p.upload_denied_ext || []).join(', ');
  document.getElementById('perm-download-allowed').value = (p.download_allowed_ext || []).join(', ');
  document.getElementById('perm-download-denied').value = (p.download_denied_ext || []).join(', ');
  document.getElementById('perm-dir-max-files').value = p.dir_download_max_files ?? '';
  document.getElementById('perm-dir-max-size-mb').value = p.dir_download_max_size_mb ?? '';
  document.getElementById('perm-preview-ext').value = (p.preview_extensions || []).join(', ');
  document.getElementById('perms-overlay').style.display = 'flex';
}

function savePermsFromModal() {
  if (permsEditVfsIndex < 0 || permsEditMountIndex < 0) return;
  const toArr = (s) =>
    (s || '')
      .split(',')
      .map((x) => x.trim().toLowerCase())
      .filter(Boolean);
  const toNum = (s) => {
    const n = parseInt(s, 10);
    return isNaN(n) || n <= 0 ? null : n;
  };
  const perms = {
    download: document.getElementById('perm-download').checked,
    dir_download: document.getElementById('perm-dir-download').checked,
    preview: document.getElementById('perm-preview').checked,
    upload: document.getElementById('perm-upload').checked,
    dir_upload: document.getElementById('perm-dir-upload').checked,
    delete: document.getElementById('perm-delete').checked,
    rename: document.getElementById('perm-rename').checked,
    move: document.getElementById('perm-move').checked,
    upload_max_file_mb: toNum(document.getElementById('perm-upload-max-mb').value),
    upload_allowed_ext: toArr(document.getElementById('perm-upload-allowed').value) || null,
    upload_denied_ext: toArr(document.getElementById('perm-upload-denied').value) || null,
    download_allowed_ext: toArr(document.getElementById('perm-download-allowed').value) || null,
    download_denied_ext: toArr(document.getElementById('perm-download-denied').value) || null,
    dir_download_max_files: toNum(document.getElementById('perm-dir-max-files').value),
    dir_download_max_size_mb: toNum(document.getElementById('perm-dir-max-size-mb').value),
    preview_extensions: toArr(document.getElementById('perm-preview-ext').value) || null,
  };
  const vfs = virtualFileSystems[permsEditVfsIndex];
  const mount = vfs?.mounts?.[permsEditMountIndex];
  if (mount) mount.permissions = perms;
  document.getElementById('perms-overlay').style.display = 'none';
  permsEditVfsIndex = -1;
  permsEditMountIndex = -1;
}

function closePermsModal(save) {
  if (save) savePermsFromModal();
  else {
    document.getElementById('perms-overlay').style.display = 'none';
    permsEditVfsIndex = -1;
    permsEditMountIndex = -1;
  }
}

function escapeHtml(s) {
  if (!s) return '';
  const div = document.createElement('div');
  div.textContent = s;
  return div.innerHTML;
}

/** 检查挂载路径是否覆盖（A 是 B 的前缀或反之） */
function checkMountOverlap(virtualPath, vfsIndex, excludeMountIndex) {
  const vfs = virtualFileSystems[vfsIndex];
  if (!vfs) return null;
  const a = normalizePath(virtualPath);
  for (let i = 0; i < vfs.mounts.length; i++) {
    if (i === excludeMountIndex) continue;
    const b = normalizePath(vfs.mounts[i].virtual_path);
    if (a === b || a.startsWith(b + '/') || b.startsWith(a + '/')) {
      return vfs.mounts[i];
    }
  }
  return null;
}

function normalizePath(p) {
  const s = String(p || '').trim().replace(/\/+/g, '/');
  return s.startsWith('/') ? s : '/' + s;
}

/** 渲染主界面 VFS 占位区域（待 task 6 实现树形展示） */
function renderMainVfsPlaceholder() {
  const el = document.getElementById('main-vfs-area');
  if (!el) return;
  if (virtualFileSystems.length === 0) {
    el.innerHTML = '<p class="hint">暂无虚拟文件系统，请前往设置中添加。</p>';
    return;
  }
  el.innerHTML =
    '<p class="hint">共 ' +
    virtualFileSystems.length +
    ' 个虚拟文件系统，详见设置中的树形配置。</p>';
}

/** 渲染 VFS 列表 */
function renderVfsList() {
  const container = document.getElementById('vfs-list');
  container.innerHTML = '';

  if (virtualFileSystems.length === 0) {
    container.innerHTML =
      '<p class="dir-empty">暂无虚拟文件系统，点击下方按钮添加。每个 VFS 可包含多个挂载。</p>';
    return;
  }

  virtualFileSystems.forEach((vfs, vfsIndex) => {
    const vfsId = vfs.id || `v:${vfsIndex}`;
    const vfsCard = document.createElement('div');
    vfsCard.className = 'vfs-card';
    vfsCard.dataset.vfsIndex = vfsIndex;
    vfsCard.innerHTML = `
      <div class="vfs-header">
        <input type="text" class="vfs-name-input" placeholder="名称" value="${escapeHtml(vfs.name || '')}" data-vfs-index="${vfsIndex}">
        <span class="vfs-id">${escapeHtml(vfsId)}</span>
        <input type="text" class="vfs-access-input" placeholder="VFS 访问码（可选）" value="${escapeHtml(vfs.access_code || '')}" data-vfs-index="${vfsIndex}" title="整个 VFS 的访问码" style="width:120px">
        <button type="button" class="btn-remove vfs-remove" data-vfs-index="${vfsIndex}" title="移除该 VFS">移除</button>
      </div>
      <div class="vfs-mounts" data-vfs-index="${vfsIndex}"></div>
      <div class="dir-actions">
        <button type="button" class="btn-add add-mount-dir" data-vfs-index="${vfsIndex}">+ 挂载目录</button>
        <button type="button" class="btn-add add-mount-file" data-vfs-index="${vfsIndex}">+ 挂载文件</button>
      </div>
    `;
    container.appendChild(vfsCard);

    const mountsContainer = vfsCard.querySelector('.vfs-mounts');
    (vfs.mounts || []).forEach((mount, mountIndex) => {
      const item = document.createElement('div');
      item.className = 'dir-item mount-item';
      item.dataset.vfsIndex = vfsIndex;
      item.dataset.mountIndex = mountIndex;
      item.innerHTML = `
        <input type="checkbox" class="mount-enabled" ${mount.enabled !== false ? 'checked' : ''} data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" title="启用">
        <input type="text" class="mount-path-input" placeholder="/虚拟路径" value="${escapeHtml(mount.virtual_path || '/')}" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" style="width:100px">
        <span class="path" title="${escapeHtml(mount.real_path)}">→ ${escapeHtml(mount.real_path)}</span>
        <input type="text" class="mount-name-input" placeholder="名称" value="${escapeHtml(mount.name || '')}" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" style="width:80px">
        <input type="text" class="mount-access-input" placeholder="访问码（可选）" value="${escapeHtml(mount.access_code || '')}" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" title="该挂载的访问码" style="width:80px">
        <input type="datetime-local" class="mount-expires-input" value="${escapeHtml(mount.expires_at ? mount.expires_at.slice(0, 16) : '')}" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" title="过期时间" style="width:160px">
        <button type="button" class="btn-perms" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" title="权限">权限</button>
        <button type="button" class="btn-browse mount-browse" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" title="更换">浏览</button>
        <button type="button" class="btn-remove" data-vfs-index="${vfsIndex}" data-mount-index="${mountIndex}" title="移除挂载">移除</button>
      `;
      mountsContainer.appendChild(item);
    });

    // 绑定 VFS 级事件
    vfsCard.querySelector('.vfs-name-input').addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.vfsIndex, 10);
      virtualFileSystems[i].name = e.target.value.trim() || '未命名';
    });
    vfsCard.querySelector('.vfs-access-input').addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.vfsIndex, 10);
      virtualFileSystems[i].access_code = e.target.value.trim() || null;
    });
    vfsCard.querySelector('.vfs-remove').addEventListener('click', () => removeVfs(parseInt(vfsCard.querySelector('.vfs-remove').dataset.vfsIndex, 10)));

    vfsCard.querySelector('.add-mount-dir').addEventListener('click', () => addMount(parseInt(vfsCard.querySelector('.add-mount-dir').dataset.vfsIndex, 10), 'dir'));
    vfsCard.querySelector('.add-mount-file').addEventListener('click', () => addMount(parseInt(vfsCard.querySelector('.add-mount-file').dataset.vfsIndex, 10), 'file'));

    // 绑定挂载级事件
    mountsContainer.querySelectorAll('.mount-enabled').forEach((cb) => {
      cb.addEventListener('change', (e) => {
        const vi = parseInt(e.target.dataset.vfsIndex, 10);
        const mi = parseInt(e.target.dataset.mountIndex, 10);
        virtualFileSystems[vi].mounts[mi].enabled = e.target.checked;
      });
    });
    mountsContainer.querySelectorAll('.mount-path-input').forEach((input) => {
      input.addEventListener('change', (e) => {
        const vi = parseInt(e.target.dataset.vfsIndex, 10);
        const mi = parseInt(e.target.dataset.mountIndex, 10);
        const v = e.target.value.trim() || '/';
        const overlap = checkMountOverlap(v, vi, mi);
        if (overlap && !confirm(`路径 "${v}" 与 "${overlap.virtual_path}" 存在覆盖，是否继续？`)) {
          input.value = virtualFileSystems[vi].mounts[mi].virtual_path || '/';
          return;
        }
        virtualFileSystems[vi].mounts[mi].virtual_path = v;
      });
    });
    mountsContainer.querySelectorAll('.mount-name-input').forEach((input) => {
      input.addEventListener('change', (e) => {
        const vi = parseInt(e.target.dataset.vfsIndex, 10);
        const mi = parseInt(e.target.dataset.mountIndex, 10);
        virtualFileSystems[vi].mounts[mi].name = input.value.trim() || null;
      });
    });
    mountsContainer.querySelectorAll('.mount-access-input').forEach((input) => {
      input.addEventListener('change', (e) => {
        const vi = parseInt(e.target.dataset.vfsIndex, 10);
        const mi = parseInt(e.target.dataset.mountIndex, 10);
        virtualFileSystems[vi].mounts[mi].access_code = input.value.trim() || null;
      });
    });
    mountsContainer.querySelectorAll('.mount-expires-input').forEach((input) => {
      input.addEventListener('change', (e) => {
        const vi = parseInt(e.target.dataset.vfsIndex, 10);
        const mi = parseInt(e.target.dataset.mountIndex, 10);
        const v = e.target.value.trim();
        virtualFileSystems[vi].mounts[mi].expires_at = v ? v + ':00Z' : null;
      });
    });
    mountsContainer.querySelectorAll('.mount-browse').forEach((btn) => {
      btn.addEventListener('click', () =>
        browseMount(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10))
      );
    });
    mountsContainer.querySelectorAll('.btn-perms').forEach((btn) => {
      btn.addEventListener('click', () =>
        openPermsModal(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10))
      );
    });
    mountsContainer.querySelectorAll('.mount-item .btn-remove').forEach((btn) => {
      btn.addEventListener('click', () =>
        removeMount(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10))
      );
    });
  });
  renderMainVfsPlaceholder();
}

/** 加载配置 */
async function loadConfig() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const config = await invoke('get_config');
    document.getElementById('config-host').value = config.server?.host ?? '0.0.0.0';
    document.getElementById('config-port').value = config.server?.port ?? 8080;
    document.getElementById('config-allow-hidden').checked = config.server?.allow_hidden ?? false;

    virtualFileSystems = (config.virtual_file_systems ?? []).map((vfs, i) => ({
      id: vfs.id || `v:${i}`,
      name: vfs.name || '未命名',
      access_code: vfs.access_code || null,
      mounts: (vfs.mounts || []).map((m) => ({
        virtual_path: m.virtual_path || '/',
        real_path: typeof m.real_path === 'string' ? m.real_path : String(m.real_path || ''),
        name: m.name || null,
        enabled: m.enabled !== false,
        access_code: m.access_code || null,
        expires_at: m.expires_at || null,
        permissions: m.permissions ? { ...defaultPerms(), ...m.permissions } : defaultPerms(),
      })),
    }));
    renderVfsList();
  } catch (e) {
    console.error('加载配置失败:', e);
  }
}

/** 保存配置 */
async function saveConfig() {
  const invoke = getInvoke();
  if (!invoke) return;

  const host = document.getElementById('config-host').value.trim() || '0.0.0.0';
  const port = parseInt(document.getElementById('config-port').value, 10) || 8080;
  const allowHidden = document.getElementById('config-allow-hidden').checked;

  const config = {
    virtual_file_systems: virtualFileSystems.map((vfs, i) => ({
      id: vfs.id || `v:${i}`,
      name: vfs.name || '未命名',
      access_code: vfs.access_code || null,
      mounts: vfs.mounts.map((m) => ({
        virtual_path: m.virtual_path || '/',
        real_path: m.real_path,
        name: m.name || null,
        enabled: m.enabled !== false,
        access_code: m.access_code || null,
        expires_at: m.expires_at || null,
        permissions: m.permissions ? { ...defaultPerms(), ...m.permissions } : defaultPerms(),
      })),
    })),
    server: {
      host,
      port,
      allow_hidden: allowHidden,
      max_upload_size_mb: 0,
    },
    access: { require_password: false, password_hash: null },
  };

  try {
    await invoke('save_config', { config });
    alert('配置已保存');
  } catch (e) {
    alert('保存失败: ' + String(e));
  }
}

/** 添加虚拟文件系统 */
function addVfs() {
  const id = `v:${virtualFileSystems.length}`;
  virtualFileSystems.push({
    id,
    name: '新文件系统',
    access_code: null,
    mounts: [],
  });
  renderVfsList();
}

/** 移除虚拟文件系统 */
function removeVfs(vfsIndex) {
  virtualFileSystems.splice(vfsIndex, 1);
  // 重新分配 id
  virtualFileSystems.forEach((vfs, i) => {
    vfs.id = `v:${i}`;
  });
  renderVfsList();
}

/** 添加挂载 */
async function addMount(vfsIndex, type) {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = type === 'dir' ? await invoke('open_folder_dialog') : await invoke('open_file_dialog');
    if (!path) return;
    const name = path.replace(/^.*[/\\]/, '') || 'mount';
    const virtualPath = '/' + name;
    const overlap = checkMountOverlap(virtualPath, vfsIndex, -1);
    if (overlap && !confirm(`路径 "${virtualPath}" 与 "${overlap.virtual_path}" 存在覆盖，是否继续？`)) {
      return;
    }
    virtualFileSystems[vfsIndex].mounts.push({
      virtual_path: virtualPath,
      real_path: path,
      name: null,
      enabled: true,
      access_code: null,
      expires_at: null,
      permissions: defaultPerms(),
    });
    renderVfsList();
  } catch (e) {
    alert(type === 'dir' ? '选择目录失败: ' + String(e) : '选择文件失败: ' + String(e));
  }
}

/** 更换挂载的真实路径 */
async function browseMount(vfsIndex, mountIndex) {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_folder_dialog');
    if (!path) return;
    virtualFileSystems[vfsIndex].mounts[mountIndex].real_path = path;
    renderVfsList();
  } catch (e) {
    alert('选择失败: ' + String(e));
  }
}

/** 移除挂载 */
function removeMount(vfsIndex, mountIndex) {
  virtualFileSystems[vfsIndex].mounts.splice(mountIndex, 1);
  renderVfsList();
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

/** 复制分享链接 */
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

/** 索引构建防抖 */
let indexBuildTimer = null;

function scheduleIndexBuild() {
  if (indexBuildTimer) clearTimeout(indexBuildTimer);
  indexBuildTimer = setTimeout(async () => {
    indexBuildTimer = null;
    const invoke = getInvoke();
    if (!invoke) return;
    try {
      await invoke('build_index');
    } catch (e) {
      console.warn('索引构建失败:', e);
    }
  }, 2000);
}

function cancelIndexBuild() {
  if (indexBuildTimer) {
    clearTimeout(indexBuildTimer);
    indexBuildTimer = null;
  }
}

/** 切换到指定视图 */
function showView(viewId) {
  document.getElementById('view-main').style.display = viewId === 'view-main' ? '' : 'none';
  document.getElementById('view-settings').style.display = viewId === 'view-settings' ? '' : 'none';
}

/** 切换到指定设置面板 */
function showSettingsPanel(panelId) {
  document.querySelectorAll('.settings-panel').forEach((p) => p.classList.remove('active'));
  document.querySelectorAll('.settings-menu-item').forEach((b) => b.classList.remove('active'));
  const panel = document.getElementById('panel-' + panelId);
  const btn = document.querySelector('.settings-menu-item[data-panel="' + panelId + '"]');
  if (panel) panel.classList.add('active');
  if (btn) btn.classList.add('active');
}

// 初始化
document.addEventListener('DOMContentLoaded', () => {
  loadConfig();
  refreshStatus();

  document.getElementById('btn-settings').addEventListener('click', () => {
    showView('view-settings');
    showSettingsPanel('service');
  });
  document.getElementById('btn-back').addEventListener('click', () => showView('view-main'));
  document.querySelectorAll('.settings-menu-item').forEach((btn) => {
    btn.addEventListener('click', () => showSettingsPanel(btn.dataset.panel));
  });
  document.getElementById('btn-clear-cache-settings').addEventListener('click', async () => {
    const invoke = getInvoke();
    if (!invoke) return;
    try {
      await invoke('clear_zip_cache');
      alert('缓存已清除');
    } catch (e) {
      alert('清除失败: ' + String(e));
    }
  });

  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      scheduleIndexBuild();
    } else {
      cancelIndexBuild();
    }
  });

  document.getElementById('btn-refresh').addEventListener('click', refreshStatus);
  document.getElementById('btn-save').addEventListener('click', saveConfig);
  document.getElementById('btn-start').addEventListener('click', startServer);
  document.getElementById('btn-stop').addEventListener('click', stopServer);
  document.getElementById('btn-copy')?.addEventListener('click', copyShareUrl);
  document.getElementById('btn-open')?.addEventListener('click', openShareUrl);
  document.getElementById('btn-add-vfs').addEventListener('click', addVfs);
  document.getElementById('btn-clear-cache')?.addEventListener('click', async () => {
    const invoke = getInvoke();
    if (!invoke) return;
    try {
      await invoke('clear_zip_cache');
      alert('缓存已清除');
    } catch (e) {
      alert('清除失败: ' + String(e));
    }
  });
  document.getElementById('perms-cancel')?.addEventListener('click', () => closePermsModal(false));
  document.getElementById('perms-save')?.addEventListener('click', () => closePermsModal(true));
});
