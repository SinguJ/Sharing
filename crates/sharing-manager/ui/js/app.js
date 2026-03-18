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

/** 节点配置弹窗：当前编辑的 vfsIndex, mountIndex */
let nodeConfigVfsIndex = -1;
let nodeConfigMountIndex = -1;

/** 打开节点配置弹窗 */
function openNodeConfigModal(vfsIndex, mountIndex, path) {
  nodeConfigVfsIndex = vfsIndex;
  nodeConfigMountIndex = mountIndex;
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
  document.getElementById('node-config-perms-group').style.display = 'block';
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

/** 保存节点配置 */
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

/** 将扁平挂载列表转换为树形结构 */
function mountsToTree(mounts) {
  const root = { type: 'root', id: '', name: '/', children: [], path: '/' };
  if (!mounts || mounts.length === 0) return root;

  const pathToNode = new Map();
  pathToNode.set('/', root);

  for (const m of mounts) {
    if (!m.enabled) continue;
    const pathNorm = (m.virtual_path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
    const segments = pathNorm === '/' ? [] : pathNorm.slice(1).split('/');
    let parentPath = '/';
    let parent = root;

    for (let i = 0; i < segments.length; i++) {
      const seg = segments[i];
      const fullPath = parentPath === '/' ? '/' + seg : parentPath + '/' + seg;
      let node = pathToNode.get(fullPath);

      if (!node) {
        const isLast = i === segments.length - 1;
        if (isLast) {
          const looksLikeFile = /\.\w{1,6}$/.test(seg);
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

  const tree = mountsToTree(vfs.mounts || []);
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
    tbody.innerHTML = '<tr><td colspan="3" class="dir-empty">暂无虚拟文件系统，点击下方按钮添加。</td></tr>';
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
    `;
    tr.addEventListener('click', () => openVfsDetail(vfsIndex));
    tbody.appendChild(tr);
  });
  renderMainVfsPlaceholder();
}

/** 打开 VFS 管理界面 */
function openVfsDetail(vfsIndex) {
  currentEditingVfsIndex = vfsIndex;
  selectedTreePath = '/';
  const vfs = virtualFileSystems[vfsIndex];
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

/** 递归渲染 VFS 管理界面的 TreeTable 节点 */
function renderVfsTreeTableNode(node, depth, pathToMount, vfsIndex) {
  const indent = 20 * depth;
  const icon = node.type === 'dir' ? '📁' : node.type === 'file' ? '📄' : '📂';
  const label = node.name || node.id || node.path;
  const mountIndex = pathToMount.get(node.path);
  const hasMount = mountIndex >= 0;
  const expired = isMountExpired(node.expiresAt);
  const row = document.createElement('div');
  row.className = 'tree-table-row' + (selectedTreePath === node.path ? ' selected' : '') + (hasMount ? ' has-mount' : '') + (expired ? ' expired' : '');
  row.dataset.path = node.path;
  row.style.paddingLeft = indent + 'px';
  if (expired) row.title = '已过期未启用';

  let actions = '';
  if (node.type !== 'root') {
    if (hasMount) {
      actions = '<button type="button" class="btn-small tree-node-config" data-vfs-index="' + vfsIndex + '" data-mount-index="' + mountIndex + '" data-path="' + escapeHtml(node.path) + '" title="设置">设置</button> ' +
        '<button type="button" class="btn-perms btn-small" data-vfs-index="' + vfsIndex + '" data-mount-index="' + mountIndex + '" title="权限">权限</button> ' +
        '<button type="button" class="btn-browse btn-small mount-browse" data-vfs-index="' + vfsIndex + '" data-mount-index="' + mountIndex + '" title="更换路径">浏览</button> ';
    }
    actions += '<button type="button" class="btn-remove btn-small tree-node-remove" data-path="' + escapeHtml(node.path) + '" title="删除">删除</button>';
  }

  const accessIcon = node.accessCode ? '<span class="tree-access-icon" title="访问码: ' + escapeHtml(node.accessCode) + '" aria-label="有访问码">🔒</span>' : '';
  const realPathTip = node.realPath ? ' title="真实路径: ' + escapeHtml(String(node.realPath)) + '"' : '';
  row.innerHTML = '<span class="tree-table-label"' + realPathTip + '>' + icon + ' ' + escapeHtml(label) + accessIcon + '</span>' +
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

  if (mounts.length === 0) {
    container.innerHTML = '<p class="dir-empty">暂无挂载，点击下方按钮添加。</p>';
    selectedTreePath = '/';
    return;
  }

  const tree = mountsToTree(mounts);
  const pathToMount = buildPathToMountIndex(mounts);

  function appendNode(node, depth) {
    if (node.type === 'root') {
      const rootRow = document.createElement('div');
      rootRow.className = 'tree-table-row root-row' + (selectedTreePath === '/' ? ' selected' : '');
      rootRow.dataset.path = '/';
      rootRow.innerHTML = '<span class="tree-table-label">📂 / （根）</span><span class="tree-table-actions"></span>';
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

  container.querySelectorAll('.mount-browse').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      browseMount(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10));
    });
  });
  container.querySelectorAll('.tree-node-config').forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      openNodeConfigModal(parseInt(btn.dataset.vfsIndex, 10), parseInt(btn.dataset.mountIndex, 10), btn.dataset.path);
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
      const pathPrefix = path === '/' ? '/' : path + '/';
      const toRemove = mounts
        .map((m, i) => {
          const p = (m.virtual_path || '/').replace(/\/+/g, '/').replace(/\/$/, '') || '/';
          return { i, p, match: p === path || p.startsWith(pathPrefix) };
        })
        .filter((x) => x.match)
        .sort((a, b) => b.i - a.i);
      if (toRemove.length === 0) return;
      const msg = toRemove.length === 1 ? '确定删除此挂载？' : '确定删除此节点及其下 ' + toRemove.length + ' 个挂载？';
      if (!confirm(msg)) return;
      toRemove.forEach(({ i }) => virtualFileSystems[vi].mounts.splice(i, 1));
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
    const parent = (selectedTreePath === '/' ? '' : selectedTreePath.replace(/\/$/, ''));
    const virtualPath = parent ? parent + '/' + name : '/' + name;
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
    if (currentEditingVfsIndex === vfsIndex) {
      renderVfsDetailMounts();
    }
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
    if (currentEditingVfsIndex === vfsIndex) {
      renderVfsDetailMounts();
    }
    renderVfsList();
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

  document.getElementById('btn-vfs-back').addEventListener('click', closeVfsDetail);
  document.getElementById('btn-vfs-save').addEventListener('click', async () => {
    if (currentEditingVfsIndex >= 0) {
      virtualFileSystems[currentEditingVfsIndex].name =
        document.getElementById('vfs-detail-name').value.trim() || '未命名';
    }
    await saveConfig();
  });
  document.getElementById('btn-vfs-clear-expired').addEventListener('click', clearExpiredMounts);
  document.getElementById('btn-vfs-remove').addEventListener('click', () => {
    if (currentEditingVfsIndex < 0) return;
    if (!confirm('确定要删除此虚拟文件系统吗？')) return;
    removeVfs(currentEditingVfsIndex);
    closeVfsDetail();
  });
  document.getElementById('btn-add-mount-dir-detail').addEventListener('click', () => {
    if (currentEditingVfsIndex >= 0) addMount(currentEditingVfsIndex, 'dir');
  });
  document.getElementById('btn-add-mount-file-detail').addEventListener('click', () => {
    if (currentEditingVfsIndex >= 0) addMount(currentEditingVfsIndex, 'file');
  });

  document.getElementById('node-config-cancel').addEventListener('click', () => {
    document.getElementById('node-config-overlay').style.display = 'none';
    nodeConfigVfsIndex = -1;
    nodeConfigMountIndex = -1;
  });
  document.getElementById('node-config-save').addEventListener('click', saveNodeConfig);
  document.getElementById('node-config-browse').addEventListener('click', async () => {
    if (nodeConfigMountIndex < 0) return;
    const invoke = getInvoke();
    if (!invoke) return;
    try {
      const path = await invoke('open_folder_dialog');
      if (!path) return;
      virtualFileSystems[nodeConfigVfsIndex].mounts[nodeConfigMountIndex].real_path = path;
      document.getElementById('node-config-path').textContent = path;
    } catch (e) {
      alert('选择失败: ' + String(e));
    }
  });
  document.getElementById('node-config-perms-btn').addEventListener('click', () => {
    document.getElementById('node-config-overlay').style.display = 'none';
    openPermsModal(nodeConfigVfsIndex, nodeConfigMountIndex);
    nodeConfigVfsIndex = -1;
    nodeConfigMountIndex = -1;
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
