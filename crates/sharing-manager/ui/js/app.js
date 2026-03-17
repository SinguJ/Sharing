/**
 * Sharing 管理界面 - 前端逻辑
 *
 * 完全 GUI 化：共享目录通过列表管理，无需编辑 JSON
 */

function getInvoke() {
  return window.__TAURI__?.core?.invoke;
}

/** 共享目录数据（内存中的列表） */
let sharedDirs = [];

/** 虚拟挂载数据 */
let virtualMounts = [];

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

/** 渲染共享目录列表 */
function renderDirList() {
  const container = document.getElementById('dir-list');
  container.innerHTML = '';

  if (sharedDirs.length === 0) {
    container.innerHTML = '<p class="dir-empty">暂无共享目录，点击下方按钮添加</p>';
    return;
  }

  sharedDirs.forEach((dir, index) => {
    const item = document.createElement('div');
    item.className = 'dir-item';
    item.dataset.index = index;
    item.innerHTML = `
      <input type="checkbox" class="dir-enabled" ${dir.enabled ? 'checked' : ''} data-index="${index}" title="启用">
      <span class="path" title="${escapeHtml(dir.path)}">${escapeHtml(dir.path)}</span>
      <input type="text" class="alias-input" placeholder="别名（可选）" value="${escapeHtml(dir.alias || '')}" data-index="${index}">
      <input type="text" class="access-code-input" placeholder="访问码（可选）" value="${escapeHtml(dir.access_code || '')}" data-index="${index}" title="设置后需输入正确访问码才能访问">
      <button type="button" class="btn-perms" data-index="${index}" data-type="dir" title="权限配置">权限</button>
      <button type="button" class="btn-browse" data-index="${index}" title="更换目录">浏览</button>
      <button type="button" class="btn-remove" data-index="${index}" title="移除">移除</button>
    `;
    container.appendChild(item);
  });

  // 绑定事件
  container.querySelectorAll('.dir-enabled').forEach((cb) => {
    cb.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      sharedDirs[i].enabled = e.target.checked;
    });
  });
  container.querySelectorAll('.alias-input').forEach((input) => {
    input.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      const v = e.target.value.trim();
      sharedDirs[i].alias = v || null;
    });
  });
  container.querySelectorAll('.access-code-input').forEach((input) => {
    input.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      const v = e.target.value.trim();
      sharedDirs[i].access_code = v || null;
    });
  });
  container.querySelectorAll('.btn-browse').forEach((btn) => {
    btn.addEventListener('click', () => browseDir(parseInt(btn.dataset.index, 10)));
  });
  container.querySelectorAll('.btn-remove').forEach((btn) => {
    btn.addEventListener('click', () => removeDir(parseInt(btn.dataset.index, 10)));
  });
  container.querySelectorAll('.btn-perms').forEach((btn) => {
    btn.addEventListener('click', () => openPermsModal(parseInt(btn.dataset.index, 10), btn.dataset.type || 'dir'));
  });
}

/** 权限配置弹窗：当前编辑的索引与类型 */
let permsModalIndex = -1;
let permsModalType = 'dir';

/** 打开权限配置弹窗 */
function openPermsModal(index, type) {
  permsModalIndex = index;
  permsModalType = type;
  const perms = type === 'dir' ? sharedDirs[index]?.permissions : virtualMounts[index]?.permissions;
  const p = perms || {};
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

/** 从权限表单收集数据并保存到当前项 */
function savePermsFromModal() {
  if (permsModalIndex < 0) return;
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
  if (permsModalType === 'dir') {
    sharedDirs[permsModalIndex].permissions = perms;
  } else {
    virtualMounts[permsModalIndex].permissions = perms;
  }
  document.getElementById('perms-overlay').style.display = 'none';
  permsModalIndex = -1;
}

/** 关闭权限弹窗（save=true 时先保存再关闭） */
function closePermsModal(save) {
  if (save) savePermsFromModal();
  else {
    document.getElementById('perms-overlay').style.display = 'none';
    permsModalIndex = -1;
  }
}

/** 渲染虚拟挂载列表 */
function renderVirtList() {
  const container = document.getElementById('virt-list');
  if (!container) return;
  container.innerHTML = '';

  if (virtualMounts.length === 0) {
    container.innerHTML = '<p class="dir-empty">暂无虚拟挂载，可将本地文件/目录挂载到虚拟路径</p>';
    return;
  }

  virtualMounts.forEach((v, index) => {
    const item = document.createElement('div');
    item.className = 'dir-item virt-item';
    item.dataset.index = index;
    item.innerHTML = `
      <input type="checkbox" class="virt-enabled" ${v.enabled ? 'checked' : ''} data-index="${index}" title="启用">
      <input type="text" class="virt-path-input" placeholder="/虚拟路径" value="${escapeHtml(v.virtual_path || '')}" data-index="${index}" style="width:100px">
      <span class="path" title="${escapeHtml(v.real_path)}">→ ${escapeHtml(v.real_path)}</span>
      <input type="text" class="virt-alias-input" placeholder="别名" value="${escapeHtml(v.alias || '')}" data-index="${index}" style="width:80px">
      <input type="text" class="virt-access-code-input" placeholder="访问码（可选）" value="${escapeHtml(v.access_code || '')}" data-index="${index}" title="设置后需输入正确访问码才能访问" style="width:80px">
      <input type="datetime-local" class="virt-expires-input" value="${escapeHtml(v.expires_at ? v.expires_at.slice(0, 16) : '')}" data-index="${index}" title="过期时间（UTC），超时后自动下线" style="width:160px">
      <button type="button" class="btn-perms" data-index="${index}" data-type="virt" title="权限配置">权限</button>
      <button type="button" class="btn-browse virt-browse" data-index="${index}" title="更换">浏览</button>
      <button type="button" class="btn-remove" data-index="${index}" title="移除">移除</button>
    `;
    container.appendChild(item);
  });

  container.querySelectorAll('.virt-enabled').forEach((cb) => {
    cb.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      virtualMounts[i].enabled = e.target.checked;
    });
  });
  container.querySelectorAll('.virt-path-input').forEach((input) => {
    input.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      virtualMounts[i].virtual_path = e.target.value.trim() || '/';
    });
  });
  container.querySelectorAll('.virt-alias-input').forEach((input) => {
    input.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      virtualMounts[i].alias = e.target.value.trim() || null;
    });
  });
  container.querySelectorAll('.virt-access-code-input').forEach((input) => {
    input.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      virtualMounts[i].access_code = e.target.value.trim() || null;
    });
  });
  container.querySelectorAll('.virt-expires-input').forEach((input) => {
    input.addEventListener('change', (e) => {
      const i = parseInt(e.target.dataset.index, 10);
      const v = e.target.value.trim();
      virtualMounts[i].expires_at = v ? v + ':00Z' : null;
    });
  });
  container.querySelectorAll('.virt-browse').forEach((btn) => {
    btn.addEventListener('click', () => browseVirt(parseInt(btn.dataset.index, 10)));
  });
  container.querySelectorAll('.virt-item .btn-remove').forEach((btn) => {
    btn.addEventListener('click', () => removeVirt(parseInt(btn.dataset.index, 10)));
  });
  container.querySelectorAll('#virt-list .btn-perms').forEach((btn) => {
    btn.addEventListener('click', () => openPermsModal(parseInt(btn.dataset.index, 10), 'virt'));
  });
}

/** 权限弹窗：当前编辑的 index 与 type */
let permsEditIndex = -1;
let permsEditType = 'dir';

/** 打开权限配置弹窗 */
function openPermsModal(index, type) {
  permsEditIndex = index;
  permsEditType = type;
  const p = type === 'dir' ? sharedDirs[index]?.permissions : virtualMounts[index]?.permissions;
  if (!p) return;
  // 填充表单
  document.getElementById('perm-download').checked = p.download !== false;
  document.getElementById('perm-dir-download').checked = p.dir_download !== false;
  document.getElementById('perm-preview').checked = p.preview !== false;
  document.getElementById('perm-upload').checked = p.upload === true;
  document.getElementById('perm-dir-upload').checked = p.dir_upload === true;
  document.getElementById('perm-delete').checked = p.delete === true;
  document.getElementById('perm-rename').checked = p.rename === true;
  document.getElementById('perm-move').checked = p.move === true;
  document.getElementById('perm-upload-max-mb').value = p.upload_max_file_mb != null ? p.upload_max_file_mb : '';
  document.getElementById('perm-upload-allowed').value = (p.upload_allowed_ext || []).join(',');
  document.getElementById('perm-upload-denied').value = (p.upload_denied_ext || []).join(',');
  document.getElementById('perm-download-allowed').value = (p.download_allowed_ext || []).join(',');
  document.getElementById('perm-download-denied').value = (p.download_denied_ext || []).join(',');
  document.getElementById('perm-dir-max-files').value = p.dir_download_max_files != null ? p.dir_download_max_files : '';
  document.getElementById('perm-dir-max-size-mb').value = p.dir_download_max_size_mb != null ? p.dir_download_max_size_mb : '';
  document.getElementById('perm-preview-ext').value = (p.preview_extensions || []).join(',');
  document.getElementById('perms-overlay').style.display = 'flex';
}

/** 从表单收集权限并关闭弹窗 */
function closePermsModal(save) {
  if (save && permsEditIndex >= 0) {
    const perms = {
      download: document.getElementById('perm-download').checked,
      dir_download: document.getElementById('perm-dir-download').checked,
      preview: document.getElementById('perm-preview').checked,
      upload: document.getElementById('perm-upload').checked,
      dir_upload: document.getElementById('perm-dir-upload').checked,
      delete: document.getElementById('perm-delete').checked,
      rename: document.getElementById('perm-rename').checked,
      move: document.getElementById('perm-move').checked,
      upload_max_file_mb: parseNum(document.getElementById('perm-upload-max-mb').value),
      upload_allowed_ext: parseCommaList(document.getElementById('perm-upload-allowed').value),
      upload_denied_ext: parseCommaList(document.getElementById('perm-upload-denied').value),
      download_allowed_ext: parseCommaList(document.getElementById('perm-download-allowed').value),
      download_denied_ext: parseCommaList(document.getElementById('perm-download-denied').value),
      dir_download_max_files: parseNum(document.getElementById('perm-dir-max-files').value),
      dir_download_max_size_mb: parseNum(document.getElementById('perm-dir-max-size-mb').value),
      preview_extensions: parseCommaList(document.getElementById('perm-preview-ext').value),
    };
    if (permsEditType === 'dir' && sharedDirs[permsEditIndex]) {
      sharedDirs[permsEditIndex].permissions = perms;
    } else if (permsEditType === 'virt' && virtualMounts[permsEditIndex]) {
      virtualMounts[permsEditIndex].permissions = perms;
    }
  }
  document.getElementById('perms-overlay').style.display = 'none';
  permsEditIndex = -1;
}

function parseNum(s) {
  const n = parseInt(String(s).trim(), 10);
  return isNaN(n) || n < 0 ? null : n;
}

function parseCommaList(s) {
  const arr = String(s || '')
    .split(',')
    .map((x) => x.trim().toLowerCase())
    .filter(Boolean);
  return arr.length ? arr : null;
}

function escapeHtml(s) {
  if (!s) return '';
  const div = document.createElement('div');
  div.textContent = s;
  return div.innerHTML;
}

/** 加载配置到表单 */
async function loadConfig() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const config = await invoke('get_config');
    document.getElementById('config-host').value = config.server?.host ?? '0.0.0.0';
    document.getElementById('config-port').value = config.server?.port ?? 8080;
    document.getElementById('config-allow-hidden').checked = config.server?.allow_hidden ?? false;

    // 默认权限：下载、目录下载、预览启用；其余关闭
    const defaultPerms = () => ({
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
    });
    sharedDirs = (config.shared_dirs ?? []).map((d) => ({
      path: typeof d.path === 'string' ? d.path : (d.path?.toString?.() || ''),
      alias: d.alias || null,
      enabled: d.enabled !== false,
      access_code: d.access_code || null,
      permissions: d.permissions ? { ...defaultPerms(), ...d.permissions } : defaultPerms(),
    }));
    virtualMounts = (config.virtual_mounts ?? []).map((v) => ({
      virtual_path: v.virtual_path || '/',
      real_path: typeof v.real_path === 'string' ? v.real_path : (v.real_path?.toString?.() || ''),
      alias: v.alias || null,
      enabled: v.enabled !== false,
      access_code: v.access_code || null,
      expires_at: v.expires_at || null,
      permissions: v.permissions ? { ...defaultPerms(), ...v.permissions } : defaultPerms(),
    }));
    renderDirList();
    renderVirtList();
  } catch (e) {
    console.error('加载配置失败:', e);
  }
}

/** 从表单收集配置并保存 */
async function saveConfig() {
  const invoke = getInvoke();
  if (!invoke) return;

  // 同步输入框中的别名和访问码到 sharedDirs
  document.querySelectorAll('.alias-input').forEach((input) => {
    const i = parseInt(input.dataset.index, 10);
    if (sharedDirs[i]) sharedDirs[i].alias = input.value.trim() || null;
  });
  document.querySelectorAll('.access-code-input').forEach((input) => {
    const i = parseInt(input.dataset.index, 10);
    if (sharedDirs[i]) sharedDirs[i].access_code = input.value.trim() || null;
  });

  const host = document.getElementById('config-host').value.trim() || '0.0.0.0';
  const port = parseInt(document.getElementById('config-port').value, 10) || 8080;
  const allowHidden = document.getElementById('config-allow-hidden').checked;

  document.querySelectorAll('.virt-path-input').forEach((input) => {
    const i = parseInt(input.dataset.index, 10);
    if (virtualMounts[i]) virtualMounts[i].virtual_path = input.value.trim() || '/';
  });
  document.querySelectorAll('.virt-alias-input').forEach((input) => {
    const i = parseInt(input.dataset.index, 10);
    if (virtualMounts[i]) virtualMounts[i].alias = input.value.trim() || null;
  });
  document.querySelectorAll('.virt-access-code-input').forEach((input) => {
    const i = parseInt(input.dataset.index, 10);
    if (virtualMounts[i]) virtualMounts[i].access_code = input.value.trim() || null;
  });
  document.querySelectorAll('.virt-expires-input').forEach((input) => {
    const i = parseInt(input.dataset.index, 10);
    const v = input.value.trim();
    if (virtualMounts[i]) virtualMounts[i].expires_at = v ? v + ':00Z' : null;
  });

  const defaultPerms = () => ({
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
  });
  const config = {
    shared_dirs: sharedDirs.map((d) => ({
      path: d.path,
      alias: d.alias,
      enabled: d.enabled,
      access_code: d.access_code || null,
      permissions: d.permissions ? { ...defaultPerms(), ...d.permissions } : defaultPerms(),
    })),
    virtual_mounts: virtualMounts.map((v) => ({
      virtual_path: v.virtual_path,
      real_path: v.real_path,
      alias: v.alias,
      enabled: v.enabled,
      access_code: v.access_code || null,
      expires_at: v.expires_at || null,
      permissions: v.permissions ? { ...defaultPerms(), ...v.permissions } : defaultPerms(),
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

/** 添加共享目录 */
async function addSharedDir() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_folder_dialog');
    if (!path) return;
    sharedDirs.push({
      path,
      alias: null,
      enabled: true,
      access_code: null,
      permissions: { download: true, dir_download: true, preview: true },
    });
    renderDirList();
  } catch (e) {
    alert('选择目录失败: ' + String(e));
  }
}

/** 更换目录（浏览按钮） */
async function browseDir(index) {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_folder_dialog');
    if (!path) return;
    sharedDirs[index].path = path;
    renderDirList();
  } catch (e) {
    alert('选择目录失败: ' + String(e));
  }
}

/** 移除共享目录 */
function removeDir(index) {
  sharedDirs.splice(index, 1);
  renderDirList();
}

/** 添加虚拟挂载（目录） */
async function addVirtDir() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_folder_dialog');
    if (!path) return;
    const name = path.replace(/^.*[/\\]/, '') || 'virt';
    virtualMounts.push({
      virtual_path: '/' + name,
      real_path: path,
      alias: null,
      enabled: true,
      access_code: null,
      expires_at: null,
      permissions: { download: true, dir_download: true, preview: true },
    });
    renderVirtList();
  } catch (e) {
    alert('选择目录失败: ' + String(e));
  }
}

/** 添加虚拟挂载（文件） */
async function addVirtFile() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_file_dialog');
    if (!path) return;
    const name = path.replace(/^.*[/\\]/, '') || 'file';
    virtualMounts.push({
      virtual_path: '/' + name,
      real_path: path,
      alias: null,
      enabled: true,
      access_code: null,
      expires_at: null,
      permissions: { download: true, dir_download: true, preview: true },
    });
    renderVirtList();
  } catch (e) {
    alert('选择文件失败: ' + String(e));
  }
}

/** 更换虚拟挂载的真实路径 */
async function browseVirt(index) {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const path = await invoke('open_folder_dialog');
    if (!path) return;
    virtualMounts[index].real_path = path;
    renderVirtList();
  } catch (e) {
    alert('选择失败: ' + String(e));
  }
}

/** 移除虚拟挂载 */
function removeVirt(index) {
  virtualMounts.splice(index, 1);
  renderVirtList();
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

/** 索引构建防抖定时器（界面后台/最小化/托盘时触发） */
let indexBuildTimer = null;

/** 当界面变为隐藏时，防抖 2 秒后构建索引 */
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

/** 取消待执行的索引构建 */
function cancelIndexBuild() {
  if (indexBuildTimer) {
    clearTimeout(indexBuildTimer);
    indexBuildTimer = null;
  }
}

// 初始化
document.addEventListener('DOMContentLoaded', () => {
  loadConfig();
  refreshStatus();

  // 界面后台/最小化/托盘时，防抖后构建索引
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
  document.getElementById('btn-add-dir')?.addEventListener('click', addSharedDir);
  document.getElementById('btn-add-virt-dir')?.addEventListener('click', addVirtDir);
  document.getElementById('btn-add-virt-file')?.addEventListener('click', addVirtFile);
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
