/**
 * Sharing 管理界面 - 前端逻辑
 *
 * 基于 virtual_file_systems 配置模型：每个 VFS 包含多个挂载
 */

function getInvoke() {
  return window.__TAURI__?.core?.invoke;
}

/** 图标 SVG（16x16） */
const ICONS = {
  gear: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>',
  shield: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>',
  trash: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>',
  folderPlus: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/><line x1="12" y1="11" x2="12" y2="17"/><line x1="9" y1="14" x2="15" y2="14"/></svg>',
  folderOpen: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/><polyline points="2 12 5 12 7 12 12 12"/></svg>',
  filePlus: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="12" y1="18" x2="12" y2="12"/><line x1="9" y1="15" x2="15" y2="15"/></svg>',
  /** 统一挂载（本地文件或文件夹） */
  mountTarget: '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/><path d="M12 11v6"/><path d="M9 14h6"/></svg>',
};

/** 虚拟文件系统数据（内存中的列表） */
let virtualFileSystems = [];

/** 当前编辑的 VFS 索引（-1 表示无） */
let currentEditingVfsIndex = -1;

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

/** 权限配置弹窗：当前编辑的 vfsIndex, mountIndex */
let permsEditVfsIndex = -1;
let permsEditMountIndex = -1;

/** 节点配置弹窗：当前编辑的 vfsIndex, mountIndex；或虚拟目录模式 (mode='vdir', path) */
let nodeConfigVfsIndex = -1;
let nodeConfigMountIndex = -1;
/** 配置弹窗模式：'mount' 挂载节点 | 'vdir' 纯虚拟目录 */
let nodeConfigMode = 'mount';
/** 虚拟目录配置模式下编辑的路径 */
let vdirConfigPath = '';

/** 打开节点配置弹窗（挂载节点） */
function openNodeConfigModal(vfsIndex, mountIndex, path) {
  nodeConfigMode = 'mount';
  nodeConfigVfsIndex = vfsIndex;
  nodeConfigMountIndex = mountIndex;
  vdirConfigPath = '';
  const vfs = virtualFileSystems[vfsIndex];
  const mount = vfs?.mounts?.[mountIndex];
  if (!mount) return;

  const segments = (path || '/').replace(/\/+/g, '/').split('/').filter(Boolean);
  const id = segments.pop() || '';
  const parentPath = segments.length ? '/' + segments.join('/') : '/';
  const newPath = parentPath === '/' ? '/' + id : parentPath + '/' + id;

  document.getElementById('node-config-id').value = id;
  document.getElementById('node-config-name').value = mount.name || '';
  document.getElementById('node-config-access').value = mount.access_code || '';
  document.getElementById('node-config-expires').value = mount.expires_at ? mount.expires_at.slice(0, 16) : '';
  document.getElementById('node-config-path').textContent = mount.real_path || '';
  document.getElementById('node-config-path-group').style.display = 'block';
  document.getElementById('node-config-expires-group').style.display = 'block';
  document.getElementById('node-config-id-hint').textContent = '';
  document.getElementById('node-config-name-hint').textContent = '';
  document.getElementById('node-config-overlay').style.display = 'flex';

  const idEl = document.getElementById('node-config-id');
  const nameEl = document.getElementById('node-config-name');
  const idHint = document.getElementById('node-config-id-hint');
  const nameHint = document.getElementById('node-config-name-hint');

  function updateHints() {
    const idVal = idEl.value.trim();
    const nameVal = nameEl.value.trim();
    nameHint.textContent = !nameVal && idVal ? '将显示: ' + idVal : '';
    nameHint.className = 'hint' + (!nameVal && idVal ? ' placeholder' : '');
    idHint.textContent = !idVal && nameVal ? '将使用: ' + nameVal : '';
    idHint.className = 'hint' + (!idVal && nameVal ? ' placeholder' : '');
  }
  idEl.oninput = nameEl.oninput = updateHints;
  updateHints();
}

/** 打开虚拟目录配置弹窗（纯虚拟目录，无挂载） */
function openVirtualDirConfigModal(vfsIndex, path) {
  nodeConfigMode = 'vdir';
  nodeConfigVfsIndex = vfsIndex;
  nodeConfigMountIndex = -1;
  vdirConfigPath = (path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
  const vfs = virtualFileSystems[vfsIndex];
  const vdir = (vfs.virtual_dirs || []).find((vd) => {
    const p = (vd.path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
    return p === vdirConfigPath;
  });
  if (!vdir) return;

  const segs = vdirConfigPath === '/' ? [] : vdirConfigPath.slice(1).split('/');
  const id = segs.pop() || '';
  document.getElementById('node-config-id').value = vdir.id || id;
  document.getElementById('node-config-name').value = vdir.name || id;
  document.getElementById('node-config-access').value = vdir.access_code || '';
  document.getElementById('node-config-path-group').style.display = 'none';
  document.getElementById('node-config-expires-group').style.display = 'none';
  document.getElementById('node-config-id-hint').textContent = '';
  document.getElementById('node-config-name-hint').textContent = '';
  document.getElementById('node-config-overlay').style.display = 'flex';

  const idEl = document.getElementById('node-config-id');
  const nameEl = document.getElementById('node-config-name');
  const idHint = document.getElementById('node-config-id-hint');
  const nameHint = document.getElementById('node-config-name-hint');
  function updateHints() {
    const idVal = idEl.value.trim();
    const nameVal = nameEl.value.trim();
    nameHint.textContent = !nameVal && idVal ? '将显示: ' + idVal : '';
    nameHint.className = 'hint' + (!nameVal && idVal ? ' placeholder' : '');
    idHint.textContent = !idVal && nameVal ? '将使用: ' + nameVal : '';
    idHint.className = 'hint' + (!idVal && nameVal ? ' placeholder' : '');
  }
  idEl.oninput = nameEl.oninput = updateHints;
  updateHints();
}

/** 保存节点配置（挂载节点） */
function saveNodeConfig() {
  if (nodeConfigVfsIndex < 0 || nodeConfigMountIndex < 0) return;
  const vfs = virtualFileSystems[nodeConfigVfsIndex];
  const mount = vfs?.mounts?.[nodeConfigMountIndex];
  if (!mount) return;

  const idVal = document.getElementById('node-config-id').value.trim();
  const nameVal = document.getElementById('node-config-name').value.trim();
  const currentLast = (mount.virtual_path || '/').replace(/\/+/g, '/').split('/').filter(Boolean).pop() || 'm';
  const id = idVal || nameVal || currentLast;
  const name = nameVal || null;

  const segments = (mount.virtual_path || '/').replace(/\/+/g, '/').split('/').filter(Boolean);
  segments.pop();
  const parentPath = segments.length ? '/' + segments.join('/') : '/';
  const newPath = parentPath === '/' ? '/' + id : parentPath + '/' + id;

  mount.virtual_path = newPath;
  mount.name = nameVal || null;
  mount.access_code = document.getElementById('node-config-access').value.trim() || null;
  const expVal = document.getElementById('node-config-expires').value.trim();
  mount.expires_at = expVal ? expVal + ':00Z' : null;

  document.getElementById('node-config-overlay').style.display = 'none';
  nodeConfigVfsIndex = -1;
  nodeConfigMountIndex = -1;
  saveConfigSilent();
  renderVfsDetailMounts();
  renderVfsList();
  renderMainVfsPlaceholder();
}

/** 保存虚拟目录配置 */
function saveVirtualDirConfig() {
  if (nodeConfigVfsIndex < 0 || !vdirConfigPath) return;
  const vfs = virtualFileSystems[nodeConfigVfsIndex];
  const vdirIndex = (vfs.virtual_dirs || []).findIndex((vd) => {
    const p = (vd.path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
    return p === vdirConfigPath;
  });
  if (vdirIndex < 0) return;

  const idVal = document.getElementById('node-config-id').value.trim();
  const nameVal = document.getElementById('node-config-name').value.trim();
  const segs = vdirConfigPath === '/' ? [] : vdirConfigPath.slice(1).split('/');
  const oldId = segs.pop() || '';
  const id = (idVal || nameVal || oldId).replace(/[/\\]/g, '_');
  const parentPath = segs.length ? '/' + segs.join('/') : '/';
  const newPath = parentPath === '/' ? '/' + id : parentPath + '/' + id;

  /* 若 ID 变化，需校验同级唯一并更新路径及其子路径 */
  if (newPath !== vdirConfigPath) {
    const siblings = (vfs.virtual_dirs || []).filter((vd) => {
      const p = (vd.path || '/').replace(/\/+/g, '/');
      const pp = p === '/' ? '' : p.replace(/\/$/, '').replace(/\/[^/]+$/, '');
      return (parentPath === '/' ? '' : parentPath.replace(/\/$/, '')) === pp;
    });
    if (siblings.some((vd) => ((vd.id || vd.path.split('/').pop()) === id))) {
      alert('同级已存在相同 ID');
      return;
    }
    /* 更新该 vdir 及其所有子孙的 path */
    const oldPrefix = vdirConfigPath === '/' ? '/' : vdirConfigPath + '/';
    vfs.virtual_dirs = (vfs.virtual_dirs || []).map((vd) => {
      const p = (vd.path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
      if (p === vdirConfigPath) {
        return { ...vd, path: newPath, id, name: nameVal || id, access_code: document.getElementById('node-config-access').value.trim() || null };
      }
      if (p.startsWith(oldPrefix)) {
        const rest = p.slice(oldPrefix.length);
        return { ...vd, path: (newPath === '/' ? '' : newPath) + '/' + rest };
      }
      return vd;
    });
  } else {
    vfs.virtual_dirs[vdirIndex] = {
      ...vfs.virtual_dirs[vdirIndex],
      name: nameVal || id,
      access_code: document.getElementById('node-config-access').value.trim() || null,
    };
  }

  document.getElementById('node-config-overlay').style.display = 'none';
  nodeConfigVfsIndex = -1;
  vdirConfigPath = '';
  saveConfigSilent();
  renderVfsDetailMounts();
  renderVfsList();
  renderMainVfsPlaceholder();
}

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
  saveConfigSilent();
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

/** 将虚拟目录与挂载列表转换为树形结构 */
function mountsToTree(mounts, virtualDirs) {
  const root = { type: 'root', id: '', name: '/', children: [], path: '/' };
  const pathToNode = new Map();
  pathToNode.set('/', root);

  for (const vd of virtualDirs || []) {
    const p = (vd.path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
    if (p === '/') continue;
    const segs = p.slice(1).split('/');
    let parentPath = '/';
    let parent = root;
    for (const seg of segs) {
      const fullPath = parentPath === '/' ? '/' + seg : parentPath + '/' + seg;
      let node = pathToNode.get(fullPath);
      if (!node) {
        node = { type: 'vdir', id: seg, name: vd.name || seg, path: fullPath, accessCode: vd.access_code || null, children: [] };
        pathToNode.set(fullPath, node);
        parent.children.push(node);
      }
      parent = node;
      parentPath = fullPath;
    }
  }

  for (const m of mounts || []) {
    if (!m.enabled) continue;
    const pathNorm = (m.virtual_path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
    const segments = pathNorm === '/' ? [] : pathNorm.slice(1).split('/');
    let parentPath = '/';
    let parent = root;

    for (let i = 0; i < segments.length; i++) {
      const seg = segments[i];
      const fullPath = parentPath === '/' ? '/' + seg : parentPath + '/' + seg;
      let node = pathToNode.get(fullPath);

      const isLast = i === segments.length - 1;
      if (!node) {
        if (isLast) {
          /* 以配置中的 real_is_file 为准，避免无扩展名文件被误判为目录 */
          const looksLikeFile = !!m.real_is_file;
          node = {
            type: looksLikeFile ? 'file' : 'dir',
            id: seg,
            name: m.name || seg,
            path: fullPath,
            realPath: m.real_path,
            accessCode: m.access_code || null,
            expiresAt: m.expires_at || null,
            children: [],
          };
        } else {
          node = { type: 'vdir', id: seg, name: seg, path: fullPath, children: [] };
        }
        pathToNode.set(fullPath, node);
        parent.children.push(node);
      } else if (isLast) {
        /* 挂载路径与虚拟目录重合时，用挂载信息覆盖 */
        const looksLikeFile = !!m.real_is_file;
        node.type = looksLikeFile ? 'file' : 'dir';
        node.realPath = m.real_path;
        node.accessCode = m.access_code || null;
        node.expiresAt = m.expires_at || null;
        if (m.name) node.name = m.name;
      }
      parent = node;
      parentPath = fullPath;
    }
  }
  return root;
}

/** 判断挂载点是否已过期 */
function isMountExpired(expiresAt) {
  if (!expiresAt) return false;
  return new Date(expiresAt) < new Date();
}

/** 递归渲染树节点为 HTML */
function renderTreeNode(node, depth = 0) {
  const indent = '  '.repeat(depth);
  const icon = node.type === 'dir' ? '📁' : node.type === 'file' ? '📄' : '📂';
  const label = node.name || node.id || node.path;
  const expired = isMountExpired(node.expiresAt);
  let html = '';

  if (node.type !== 'root') {
    const hasAccessCode = node.accessCode ? ' <span class="tree-access-icon" title="访问码: ' + escapeHtml(node.accessCode) + '" aria-label="有访问码">🔒</span>' : '';
    const realPathTip = node.realPath ? ' title="真实路径: ' + escapeHtml(String(node.realPath)) + '"' : '';
    const expiredTip = expired ? ' title="已过期未启用"' : '';
    const cls = 'tree-node' + (expired ? ' expired' : '');
    html += '<div class="' + cls + '" data-path="' + escapeHtml(node.path) + '"' + realPathTip + expiredTip + '>' + indent + icon + ' ' + escapeHtml(label) + hasAccessCode + '</div>';
  }

  if (node.children && node.children.length > 0) {
    node.children.sort((a, b) => (a.id || '').localeCompare(b.id || ''));
    for (const c of node.children) {
      html += renderTreeNode(c, depth + 1);
    }
  }
  return html;
}

/** 渲染主界面 VFS 树（Tab + 树形展示） */
function renderMainVfsPlaceholder() {
  const el = document.getElementById('main-vfs-area');
  if (!el) return;
  if (virtualFileSystems.length === 0) {
    el.innerHTML = '<p class="hint">暂无虚拟文件系统，请前往设置中添加。</p>';
    return;
  }

  const activeTab = parseInt(el.dataset.activeTab || '0', 10);
  const vfsIndex = Math.min(activeTab, virtualFileSystems.length - 1);
  const vfs = virtualFileSystems[vfsIndex];

  let html = '<div class="vfs-tabs">';
  virtualFileSystems.forEach((v, i) => {
    const vfsId = v.id || `v:${i}`;
    html += '<button type="button" class="vfs-tab' + (i === vfsIndex ? ' active' : '') + '" data-vfs-index="' + i + '">' + escapeHtml(v.name || vfsId) + '</button>';
  });
  html += '</div>';

  const tree = mountsToTree(vfs.mounts || [], vfs.virtual_dirs || []);
  html += '<div class="vfs-tree">' + renderTreeNode(tree) + '</div>';
  if (tree.children.length === 0) {
    html += '<p class="hint">该 VFS 暂无挂载，请前往设置中添加。</p>';
  }

  el.innerHTML = html;
  el.dataset.activeTab = String(vfsIndex);

  el.querySelectorAll('.vfs-tab').forEach((btn) => {
    btn.addEventListener('click', () => {
      el.dataset.activeTab = btn.dataset.vfsIndex;
      renderMainVfsPlaceholder();
    });
  });
}

/** 渲染 VFS 列表（设置页表格） */
function renderVfsList() {
  const tbody = document.getElementById('vfs-list');
  if (!tbody) return;
  tbody.innerHTML = '';

  if (virtualFileSystems.length === 0) {
    tbody.innerHTML = '<tr><td colspan="4" class="dir-empty">暂无虚拟文件系统，请点击上方「创建」。</td></tr>';
    renderMainVfsPlaceholder();
    return;
  }

  virtualFileSystems.forEach((vfs, vfsIndex) => {
    const vfsId = vfs.id || `v:${vfsIndex}`;
    const mountCount = (vfs.mounts || []).length;
    const tr = document.createElement('tr');
    tr.dataset.vfsIndex = vfsIndex;
    tr.innerHTML = `
      <td>${escapeHtml(vfsId)}</td>
      <td>${escapeHtml(vfs.name || '未命名')}</td>
      <td>${mountCount}</td>
      <td class="vfs-table-actions-col"><button type="button" class="btn-icon btn-small vfs-list-settings" data-vfs-index="${vfsIndex}" title="设置">${ICONS.gear}</button><button type="button" class="btn-icon btn-small vfs-list-remove" data-vfs-index="${vfsIndex}" title="删除">${ICONS.trash}</button></td>
    `;
    tr.addEventListener('dblclick', (e) => {
      if (!e.target.closest('button')) openVfsDetail(vfsIndex);
    });
    tbody.appendChild(tr);
  });
  tbody.querySelectorAll('.vfs-list-settings').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openVfsDetail(parseInt(btn.dataset.vfsIndex, 10));
    });
  });
  tbody.querySelectorAll('.vfs-list-remove').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const idx = parseInt(btn.dataset.vfsIndex, 10);
      if (!confirm('确定要删除此虚拟文件系统吗？')) return;
      removeVfs(idx);
      saveConfigSilent();
      renderVfsList();
      renderMainVfsPlaceholder();
    });
  });
  renderMainVfsPlaceholder();
}

/** 打开 VFS 管理界面 */
function openVfsDetail(vfsIndex) {
  currentEditingVfsIndex = vfsIndex;
  selectedTreePath = '/';
  const vfs = virtualFileSystems[vfsIndex];
  document.getElementById('vfs-detail-id').textContent = vfs.id || `v:${vfsIndex}`;
  document.getElementById('vfs-detail-name').value = vfs.name || '';
  renderVfsDetailMounts();
  showView('view-vfs-detail');
}

/** 关闭 VFS 管理界面，返回设置页 */
function closeVfsDetail() {
  currentEditingVfsIndex = -1;
  showView('view-settings');
  showSettingsPanel('vfs');
  renderVfsList();
}

/** 当前在 TreeTable 中选中的路径（用于添加时的父路径） */
let selectedTreePath = '/';

/** 为树节点附加挂载的 mountIndex 映射（path -> mountIndex） */
function buildPathToMountIndex(mounts) {
  const map = new Map();
  (mounts || []).forEach((m, i) => {
    const p = (m.virtual_path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
    map.set(p, i);
  });
  return map;
}

/**
 * 递归渲染 VFS 管理界面的 TreeTable 节点
 * 按钮顺序统一为：子目录、挂载、权限、设置、删除
 */
function renderVfsTreeTableNode(node, depth, pathToMount, vfsIndex) {
  const indent = 20 * depth;
  const icon = node.type === 'dir' ? '📁' : node.type === 'file' ? '📄' : '📂';
  const label = node.name || node.id || node.path;
  const mountIndex = pathToMount.get(node.path);
  const hasMount = mountIndex >= 0;
  const expired = isMountExpired(node.expiresAt);
  const typeClass = node.type === 'vdir' ? ' tree-table-row--vdir' : node.type === 'dir' ? ' tree-table-row--dir' : node.type === 'file' ? ' tree-table-row--file' : '';
  const typeBadge = node.type === 'vdir' ? '<span class="tree-type-badge tree-type-badge--vdir">虚拟目录</span> ' : node.type === 'dir' ? '<span class="tree-type-badge tree-type-badge--dir">文件夹挂载</span> ' : node.type === 'file' ? '<span class="tree-type-badge tree-type-badge--file">文件挂载</span> ' : '';
  const row = document.createElement('div');
  row.className = 'tree-table-row' + typeClass + (selectedTreePath === node.path ? ' selected' : '') + (hasMount ? ' has-mount' : '') + (expired ? ' expired' : '');
  row.dataset.path = node.path;
  row.dataset.nodeType = node.type || 'unknown';
  row.style.paddingLeft = indent + 'px';
  if (expired) row.title = '已过期未启用';

  let actions = '';
  if (node.type !== 'root') {
    const canNest = node.type === 'vdir' || node.type === 'dir';

    /* 1. 子目录：仅 vdir / dir 可建子目录 */
    if (canNest) {
      actions += '<button type="button" class="btn-icon btn-small tree-add-vdir" data-vfs-index="' + vfsIndex + '" data-parent-path="' + escapeHtml(node.path) + '" title="子目录">' + ICONS.folderPlus + '</button> ';
    }
    /* 2. 挂载：仅 vdir / dir 可挂载 */
    if (canNest) {
      actions += '<button type="button" class="btn-icon btn-small tree-add-mount" data-vfs-index="' + vfsIndex + '" data-parent-path="' + escapeHtml(node.path) + '" title="挂载">' + ICONS.mountTarget + '</button> ';
    }
    /* 3. 权限：有挂载时打开权限弹窗；纯 vdir 为占位（提示无权限可配） */
    if (hasMount) {
      actions += '<button type="button" class="btn-icon btn-small btn-perms" data-vfs-index="' + vfsIndex + '" data-mount-index="' + mountIndex + '" title="权限">' + ICONS.shield + '</button> ';
    } else if (node.type === 'vdir') {
      actions += '<button type="button" class="btn-icon btn-small tree-perms-stub" title="该节点尚未挂载，无可配置文件系统权限">' + ICONS.shield + '</button> ';
    }
    /* 4. 设置：有挂载用挂载配置；纯 vdir 用虚拟目录配置 */
    if (hasMount) {
      actions += '<button type="button" class="btn-icon btn-small tree-node-config" data-vfs-index="' + vfsIndex + '" data-mount-index="' + mountIndex + '" data-path="' + escapeHtml(node.path) + '" title="设置">' + ICONS.gear + '</button> ';
    } else if (node.type === 'vdir') {
      actions += '<button type="button" class="btn-icon btn-small tree-vdir-config" data-vfs-index="' + vfsIndex + '" data-path="' + escapeHtml(node.path) + '" title="设置">' + ICONS.gear + '</button> ';
    } else {
      actions += '<button type="button" class="btn-icon btn-small tree-node-config" data-vfs-index="' + vfsIndex + '" data-mount-index="' + mountIndex + '" data-path="' + escapeHtml(node.path) + '" title="设置">' + ICONS.gear + '</button> ';
    }
    /* 5. 删除 */
    actions += '<button type="button" class="btn-icon btn-small tree-node-remove" data-path="' + escapeHtml(node.path) + '" title="删除">' + ICONS.trash + '</button>';
  }

  const accessIcon = node.accessCode ? '<span class="tree-access-icon" title="访问码: ' + escapeHtml(node.accessCode) + '" aria-label="有访问码">🔒</span>' : '';
  const realPathTip = node.realPath ? ' title="真实路径: ' + escapeHtml(String(node.realPath)) + '"' : '';
  row.innerHTML = '<span class="tree-table-label"' + realPathTip + '>' + typeBadge + icon + ' ' + escapeHtml(label) + accessIcon + '</span>' +
    '<span class="tree-table-actions">' + actions + '</span>';

  return row;
}

/** 渲染 VFS 管理界面的 TreeTable（可折叠） */
function renderVfsDetailMounts() {
  const container = document.getElementById('vfs-tree-container');
  if (!container || currentEditingVfsIndex < 0) return;

  const vfs = virtualFileSystems[currentEditingVfsIndex];
  const vi = currentEditingVfsIndex;
  const mounts = vfs.mounts || [];

  container.innerHTML = '';

  const virtualDirs = vfs.virtual_dirs || [];
  const tree = mountsToTree(mounts, virtualDirs);
  const pathToMount = buildPathToMountIndex(mounts);

  function appendNode(node, depth) {
    if (node.type === 'root') {
      const rootRow = document.createElement('div');
      rootRow.className = 'tree-table-row root-row tree-table-row--root' + (selectedTreePath === '/' ? ' selected' : '');
      rootRow.dataset.path = '/';
      rootRow.dataset.nodeType = 'root';
      const rootActions =
        '<button type="button" class="btn-icon btn-small tree-add-vdir" data-vfs-index="' +
        vi +
        '" data-parent-path="/" title="子目录">' +
        ICONS.folderPlus +
        '</button> ' +
        '<button type="button" class="btn-icon btn-small tree-add-mount" data-vfs-index="' +
        vi +
        '" data-parent-path="/" title="挂载">' +
        ICONS.mountTarget +
        '</button>';
      rootRow.innerHTML = '<span class="tree-table-label">📂 / （根）</span><span class="tree-table-actions">' + rootActions + '</span>';
      rootRow.addEventListener('click', (e) => {
        if (!e.target.closest('button')) {
          selectedTreePath = '/';
          renderVfsDetailMounts();
        }
      });
      container.appendChild(rootRow);
    } else {
      const row = renderVfsTreeTableNode(node, depth, pathToMount, vi);
      row.addEventListener('click', (e) => {
        if (!e.target.closest('button')) {
          selectedTreePath = node.path;
          renderVfsDetailMounts();
        }
      });
      container.appendChild(row);
    }
    if (node.children?.length) {
      node.children.sort((a, b) => (a.id || '').localeCompare(b.id || ''));
      node.children.forEach((c) => appendNode(c, depth + 1));
    }
  }

  appendNode(tree, 0);

  container.querySelectorAll('.tree-add-vdir').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openVirtualDirModal(parseInt(btn.dataset.vfsIndex, 10), btn.dataset.parentPath || '/');
    });
  });
  container.querySelectorAll('.tree-add-mount').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const idx = parseInt(btn.dataset.vfsIndex, 10);
      selectedTreePath = btn.dataset.parentPath || '/';
      addMount(idx, btn.dataset.parentPath || '/');
    });
  });
  container.querySelectorAll('.tree-node-config').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openNodeConfigModal(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10), btn.dataset.path);
    });
  });
  container.querySelectorAll('.tree-vdir-config').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openVirtualDirConfigModal(parseInt(btn.dataset.vfsIndex, 10), btn.dataset.path);
    });
  });
  container.querySelectorAll('.tree-perms-stub').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      alert('该节点尚未挂载，无可配置文件系统权限');
    });
  });
  container.querySelectorAll('.btn-perms').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openPermsModal(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10));
    });
  });
  container.querySelectorAll('.tree-node-remove').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const path = btn.dataset.path;
      if (path === '/') return; /* 根不可删除 */
      const pathPrefix = path === '/' ? '/' : path + '/';
      const vfs = virtualFileSystems[vi];
      const toRemoveMounts = (mounts || [])
        .map((m, i) => {
          const p = (m.virtual_path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
          return { i, p, match: p === path || p.startsWith(pathPrefix) };
        })
        .filter((x) => x.match)
        .sort((a, b) => b.i - a.i);
      const toRemoveVdirs = (vfs.virtual_dirs || [])
        .filter((vd) => (vd.path || '/').replace(/\/+/g, '/') !== '/')
        .map((vd, i) => {
          const p = (vd.path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
          return { vd, match: p === path || p.startsWith(pathPrefix) };
        })
        .filter((x) => x.match);
      const total = toRemoveMounts.length + toRemoveVdirs.length;
      if (total === 0) return;
      const msg = total === 1 ? '确定删除此项？' : '确定删除此节点及其下 ' + total + ' 项？';
      if (!confirm(msg)) return;
      toRemoveMounts.forEach(({ i }) => vfs.mounts.splice(i, 1));
      vfs.virtual_dirs = (vfs.virtual_dirs || []).filter((vd) => {
        const p = (vd.path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
        return p !== path && !p.startsWith(pathPrefix);
      });
      if (!vfs.virtual_dirs.some((vd) => (vd.path || '/') === '/')) {
        vfs.virtual_dirs.unshift({ path: '/', id: '', name: '/', access_code: null });
      }
      saveConfigSilent();
      renderVfsDetailMounts();
      renderVfsList();
    });
  });
}

/** 加载配置 */
async function loadConfig() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const config = await invoke('get_config');
    document.getElementById('config-host').value = config.server?.host ?? '0.0.0.0';
    document.getElementById('config-port').value = config.server?.port ?? 8080;

    virtualFileSystems = (config.virtual_file_systems ?? []).map((vfs, i) => {
      let vdirs = (vfs.virtual_dirs || []).map((vd) => ({
        path: vd.path || '/',
        id: vd.id || '',
        name: vd.name || '',
        access_code: vd.access_code || null,
      }));
      if (vdirs.length === 0 || !vdirs.some((vd) => vd.path === '/')) {
        vdirs = [{ path: '/', id: '', name: '/', access_code: null }, ...vdirs];
      }
      return {
        id: vfs.id || `v:${i}`,
        name: vfs.name || '未命名',
        access_code: vfs.access_code || null,
        virtual_dirs: vdirs,
        mounts: (vfs.mounts || []).map((m) => ({
          virtual_path: m.virtual_path || '/',
          real_path: typeof m.real_path === 'string' ? m.real_path : String(m.real_path || ''),
          real_is_file: !!m.real_is_file,
          name: m.name || null,
          enabled: m.enabled !== false,
          access_code: m.access_code || null,
          expires_at: m.expires_at || null,
          permissions: m.permissions ? { ...defaultPerms(), ...m.permissions } : defaultPerms(),
        })),
      };
    });
    renderVfsList();
  } catch (e) {
    console.error('加载配置失败:', e);
  }
}

/**
 * 静默保存配置（不弹提示）
 * 触发时机：监听地址/端口失焦、从服务面板切换至其他面板、设置页返回主界面时
 */
async function saveConfigSilent() {
  const invoke = getInvoke();
  if (!invoke) return;
  const host = document.getElementById('config-host')?.value?.trim() || '0.0.0.0';
  const port = parseInt(document.getElementById('config-port')?.value, 10) || 8080;
  const config = {
    virtual_file_systems: virtualFileSystems.map((vfs, i) => ({
      id: vfs.id || `v:${i}`,
      name: vfs.name || '未命名',
      access_code: vfs.access_code || null,
      virtual_dirs: (vfs.virtual_dirs || []).length ? vfs.virtual_dirs : [{ path: '/', id: '', name: '/', access_code: null }],
      mounts: vfs.mounts.map((m) => ({
        virtual_path: m.virtual_path || '/',
        real_path: m.real_path,
        real_is_file: !!m.real_is_file,
        name: m.name || null,
        enabled: m.enabled !== false,
        access_code: m.access_code || null,
        expires_at: m.expires_at || null,
        permissions: m.permissions ? { ...defaultPerms(), ...m.permissions } : defaultPerms(),
      })),
    })),
    server: { host, port, max_upload_size_mb: 0 },
    access: { require_password: false, password_hash: null },
  };
  try {
    await invoke('save_config', { config });
  } catch (e) {
    console.error('保存失败:', e);
  }
}

/** 添加虚拟文件系统 */
function addVfs() {
  const id = `v:${virtualFileSystems.length}`;
  virtualFileSystems.push({
    id,
    name: '新文件系统',
    access_code: null,
    virtual_dirs: [{ path: '/', id: '', name: '/', access_code: null }],
    mounts: [],
  });
  renderVfsList();
}

/** 创建虚拟目录弹窗：待写入的 VFS 与父路径 */
let virtualDirPendingVfs = -1;
let virtualDirPendingParent = '/';

/** 打开「创建虚拟目录」弹窗（与权限弹窗同风格的遮罩卡片） */
function openVirtualDirModal(vfsIndex, parentPath) {
  virtualDirPendingVfs = vfsIndex;
  virtualDirPendingParent = parentPath || '/';
  document.getElementById('virtual-dir-id-input').value = '';
  document.getElementById('virtual-dir-overlay').style.display = 'flex';
  setTimeout(() => document.getElementById('virtual-dir-id-input').focus(), 80);
}

function closeVirtualDirModal() {
  document.getElementById('virtual-dir-overlay').style.display = 'none';
  virtualDirPendingVfs = -1;
}

/**
 * 在指定父路径下创建虚拟目录（路径段 ID 同级唯一）
 * @param {number} vfsIndex
 * @param {string} parentPath 父虚拟路径，如 "/" 或 "/a"
 * @param {string} rawName 用户输入的 ID
 */
function addVirtualDirWithId(vfsIndex, parentPath, rawName) {
  if (!rawName || !String(rawName).trim()) {
    alert('请输入目录 ID');
    return;
  }
  const id = String(rawName).trim().replace(/[/\\]/g, '_');
  const parent = parentPath === '/' ? '' : String(parentPath).replace(/\/$/, '');
  const path = parent ? parent + '/' + id : '/' + id;
  const vfs = virtualFileSystems[vfsIndex];
  if (!vfs.virtual_dirs) vfs.virtual_dirs = [{ path: '/', id: '', name: '/', access_code: null }];
  const siblings = vfs.virtual_dirs.filter((vd) => {
    const p = (vd.path || '/').replace(/\/+/g, '/');
    const pp = p === '/' ? '' : p.replace(/\/$/, '').replace(/\/[^/]+$/, '');
    return (parent || '') === pp;
  });
  if (siblings.some((vd) => (vd.id || vd.path.split('/').pop()) === id)) {
    alert('同级已存在相同 ID');
    return;
  }
  vfs.virtual_dirs.push({ path, id, name: id, access_code: null });
  saveConfigSilent();
  closeVirtualDirModal();
  if (currentEditingVfsIndex === vfsIndex) renderVfsDetailMounts();
  renderVfsList();
  renderMainVfsPlaceholder();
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

/**
 * 添加挂载：统一入口，先系统选文件夹，取消后再选文件；虚拟路径取所选项名称。
 * @param {number} vfsIndex
 * @param {string} parentPath 挂载父路径
 */
async function addMount(vfsIndex, parentPath) {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const res = await invoke('open_mount_target_dialog');
    if (!res || !res.path) return;
    const path = res.path;
    const isFile = !!res.is_file;
    const name = path.replace(/^.*[/\\]/, '') || 'mount';
    const parent = parentPath === '/' ? '' : String(parentPath).replace(/\/$/, '');
    const virtualPath = parent ? parent + '/' + name : '/' + name;
    const overlap = checkMountOverlap(virtualPath, vfsIndex, -1);
    if (overlap && !confirm(`路径 "${virtualPath}" 与 "${overlap.virtual_path}" 存在覆盖，是否继续？`)) {
      return;
    }
    virtualFileSystems[vfsIndex].mounts.push({
      virtual_path: virtualPath,
      real_path: path,
      real_is_file: isFile,
      name: null,
      enabled: true,
      access_code: null,
      expires_at: null,
      permissions: defaultPerms(),
    });
    saveConfigSilent();
    if (currentEditingVfsIndex === vfsIndex) {
      renderVfsDetailMounts();
    }
    renderVfsList();
    renderMainVfsPlaceholder();
  } catch (e) {
    alert('选择失败: ' + String(e));
  }
}

/** 更换挂载的真实路径（与新建挂载相同：先文件夹后文件） */
async function browseMount(vfsIndex, mountIndex) {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    const res = await invoke('open_mount_target_dialog');
    if (!res || !res.path) return;
    const m = virtualFileSystems[vfsIndex].mounts[mountIndex];
    m.real_path = res.path;
    m.real_is_file = !!res.is_file;
    saveConfigSilent();
    if (currentEditingVfsIndex === vfsIndex) {
      renderVfsDetailMounts();
    }
    renderVfsList();
    renderMainVfsPlaceholder();
    document.getElementById('node-config-path').textContent = res.path;
  } catch (e) {
    alert('选择失败: ' + String(e));
  }
}

/** 清除当前 VFS 中已过期的挂载点 */
function clearExpiredMounts() {
  if (currentEditingVfsIndex < 0) return;
  const vfs = virtualFileSystems[currentEditingVfsIndex];
  if (!vfs?.mounts) return;
  const now = new Date();
  const before = vfs.mounts.length;
  vfs.mounts = vfs.mounts.filter((m) => {
    if (!m.expires_at) return true;
    const exp = new Date(m.expires_at);
    return exp >= now;
  });
  const removed = before - vfs.mounts.length;
  if (removed > 0) {
    saveConfigSilent();
    renderVfsDetailMounts();
    renderVfsList();
    alert(`已移除 ${removed} 个到期挂载点`);
  } else {
    alert('无到期挂载点');
  }
}

/** 移除挂载 */
function removeMount(vfsIndex, mountIndex) {
  virtualFileSystems[vfsIndex].mounts.splice(mountIndex, 1);
  if (currentEditingVfsIndex === vfsIndex) {
    renderVfsDetailMounts();
  }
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
  document.getElementById('view-vfs-detail').style.display = viewId === 'view-vfs-detail' ? '' : 'none';
}

/** 当前激活的设置面板 ID */
let activeSettingsPanel = 'service';

/** 切换到指定设置面板 */
function showSettingsPanel(panelId) {
  const prevPanel = activeSettingsPanel;
  if (prevPanel === 'service' && panelId !== 'service') {
    saveConfigSilent();
  }
  activeSettingsPanel = panelId;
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
  document.getElementById('btn-back').addEventListener('click', () => {
    if (activeSettingsPanel === 'service') saveConfigSilent();
    showView('view-main');
  });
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

  document.getElementById('btn-vfs-back').addEventListener('click', closeVfsDetail);
  document.getElementById('vfs-detail-name').addEventListener('blur', () => {
    if (currentEditingVfsIndex >= 0) {
      const v = virtualFileSystems[currentEditingVfsIndex];
      if (v) {
        v.name = document.getElementById('vfs-detail-name').value.trim() || '未命名';
        saveConfigSilent();
      }
    }
  });
  document.getElementById('btn-vfs-clear-expired').addEventListener('click', clearExpiredMounts);
  document.getElementById('node-config-cancel').addEventListener('click', () => {
    document.getElementById('node-config-overlay').style.display = 'none';
    nodeConfigVfsIndex = -1;
    nodeConfigMountIndex = -1;
    nodeConfigMode = 'mount';
    vdirConfigPath = '';
  });
  document.getElementById('node-config-save').addEventListener('click', () => {
    if (nodeConfigMode === 'vdir') saveVirtualDirConfig();
    else saveNodeConfig();
  });
  document.getElementById('node-config-browse').addEventListener('click', async () => {
    if (nodeConfigMountIndex < 0 || nodeConfigVfsIndex < 0) return;
    await browseMount(nodeConfigVfsIndex, nodeConfigMountIndex);
  });

  document.getElementById('virtual-dir-cancel').addEventListener('click', closeVirtualDirModal);
  document.getElementById('virtual-dir-confirm').addEventListener('click', () => {
    if (virtualDirPendingVfs < 0) return;
    addVirtualDirWithId(
      virtualDirPendingVfs,
      virtualDirPendingParent,
      document.getElementById('virtual-dir-id-input').value,
    );
  });
  document.getElementById('virtual-dir-overlay').addEventListener('click', (e) => {
    if (e.target.id === 'virtual-dir-overlay') closeVirtualDirModal();
  });
  document.getElementById('virtual-dir-id-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      document.getElementById('virtual-dir-confirm').click();
    }
  });
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      scheduleIndexBuild();
    } else {
      cancelIndexBuild();
    }
  });

  document.getElementById('config-host').addEventListener('blur', saveConfigSilent);
  document.getElementById('config-port').addEventListener('blur', saveConfigSilent);
  document.getElementById('btn-refresh').addEventListener('click', refreshStatus);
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
