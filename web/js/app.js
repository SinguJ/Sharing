/**
 * Sharing - 共享页面前端逻辑
 * 通过 /api/list 和 /api/file 与后端交互
 */

// 当前选中的共享目录索引
let currentRoot = '0';
// 当前路径
let currentPath = '';

/**
 * 获取可用共享根目录列表
 */
async function fetchRoots() {
    const res = await fetch('/api/roots');
    if (!res.ok) return [{ index: 0, alias: '默认' }];
    return res.json();
}

/**
 * 设置访问码 Cookie（与后端 cookie 名称一致）
 */
function setAccessCodeCookie(root, code) {
    const safeRoot = String(root).replace(':', '_');
    document.cookie = `sharing_code_${safeRoot}=${encodeURIComponent(code)}; path=/; max-age=86400`;
}

/**
 * 请求目录列表（支持访问码：403 时弹窗输入并重试）
 */
async function fetchList(root, path, codeFromPrompt = null) {
    const params = new URLSearchParams({ root: String(root) });
    if (path) params.set('path', path);
    if (codeFromPrompt) params.set('code', codeFromPrompt);
    const res = await fetch(`/api/list?${params}`, { credentials: 'include' });
    if (res.status === 403) {
        const body = await res.json().catch(() => ({}));
        if (body.require_code) {
            const code = prompt('该目录需要访问码，请输入：');
            if (code !== null && code.trim()) {
                setAccessCodeCookie(root, code.trim());
                return fetchList(root, path, code.trim());
            }
            throw new Error('需要访问码才能访问');
        }
    }
    if (!res.ok) throw new Error(await res.text());
    return res.json();
}

/**
 * 获取文件下载 URL（访问码通过 Cookie 传递，同源请求会自动携带）
 */
function fileUrl(root, path) {
    return `/api/file?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`;
}

/**
 * 获取目录打包下载 URL（访问码通过 Cookie 传递）
 */
function zipUrl(root, path) {
    return `/api/zip?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`;
}

/**
 * 渲染面包屑
 */
function renderBreadcrumb(path) {
    const el = document.getElementById('breadcrumb');
    const parts = path.split('/').filter(Boolean);
    let html = '<a href="#" data-path="">/</a>';
    let acc = '';
    for (const p of parts) {
        acc += (acc ? '/' : '') + p;
        html += ` / <a href="#" data-path="${acc}">${escapeHtml(p)}</a>`;
    }
    el.innerHTML = html;
    el.querySelectorAll('a').forEach((a) => {
        a.addEventListener('click', (e) => {
            e.preventDefault();
            navigate(a.dataset.path);
        });
    });
}

function escapeHtml(s) {
    const div = document.createElement('div');
    div.textContent = s;
    return div.innerHTML;
}

/**
 * 渲染文件列表
 */
function renderList(data) {
    const container = document.getElementById('fileList');
    container.innerHTML = '';
    container.classList.remove('loading');

    renderBreadcrumb(data.path);

    for (const entry of data.entries) {
        const item = document.createElement('div');
        item.className = 'file-item';
        item.style.cursor = 'pointer';

        if (entry.is_dir) {
            const link = document.createElement('a');
            link.href = '#';
            link.style.flex = '1';
            link.style.display = 'flex';
            link.style.alignItems = 'center';
            link.style.textDecoration = 'none';
            link.style.color = 'inherit';
            link.innerHTML = `
                <span class="icon">📁</span>
                <span class="name">${escapeHtml(entry.name)}</span>
                <span class="meta"></span>
            `;
            link.addEventListener('click', (e) => {
                e.preventDefault();
                navigate(entry.path);
            });
            item.appendChild(link);
            const dlBtn = document.createElement('a');
            dlBtn.href = zipUrl(currentRoot, entry.path);
            dlBtn.download = entry.name + '.zip';
            dlBtn.className = 'btn-download-dir';
            dlBtn.title = '打包下载';
            dlBtn.textContent = '↓';
            dlBtn.addEventListener('click', (e) => e.stopPropagation());
            item.appendChild(dlBtn);
        } else {
            const link = document.createElement('a');
            link.href = fileUrl(currentRoot, entry.path);
            link.setAttribute('download', entry.name);
            link.style.flex = '1';
            link.style.display = 'flex';
            link.style.alignItems = 'center';
            link.style.textDecoration = 'none';
            link.style.color = 'inherit';
            link.innerHTML = `
                <span class="icon">📄</span>
                <span class="name">${escapeHtml(entry.name)}</span>
                <span class="meta">${entry.size ? formatSize(entry.size) : ''}</span>
            `;
            item.appendChild(link);
        }
        container.appendChild(item);
    }
}

function formatSize(bytes) {
    if (bytes < 1024) return bytes + ' B';
    if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + ' KB';
    return (bytes / (1024 * 1024)).toFixed(1) + ' MB';
}

/**
 * 导航到指定路径
 */
async function navigate(path) {
    currentPath = path;
    const loading = document.getElementById('loading');
    const fileList = document.getElementById('fileList');
    fileList.innerHTML = '';
    fileList.appendChild(loading);
    loading.style.display = 'block';

    try {
        const data = await fetchList(currentRoot, path);
        renderList(data);
    } catch (err) {
        fileList.innerHTML = `<p class="loading">加载失败: ${escapeHtml(err.message)}</p>`;
    }
}

/**
 * 刷新
 */
document.getElementById('btnRefresh')?.addEventListener('click', () => navigate(currentPath));

/**
 * 从 User-Agent 解析客户端平台（与后端 parse_user_agent_platform 逻辑一致）
 */
function detectClientPlatform() {
    const ua = navigator.userAgent.toLowerCase();
    let os = 'unknown';
    if (ua.includes('windows') || ua.includes('win32')) os = 'windows';
    else if (ua.includes('macintosh') || ua.includes('mac os')) os = 'macos';
    else if (ua.includes('linux')) os = 'linux';

    let arch = 'unknown';
    if (ua.includes('x64') || ua.includes('x86_64') || ua.includes('win64') || ua.includes('wow64'))
        arch = 'x86_64';
    else if (ua.includes('aarch64') || ua.includes('arm64')) arch = 'aarch64';
    else if (ua.includes('x86') || ua.includes('i686')) arch = 'x86';
    else if (os !== 'unknown') arch = os === 'macos' ? 'x86_64' : 'x86_64';

    return { os, arch };
}

/**
 * 检查平台是否一致，若一致则显示「我也想要 Sharing」按钮
 */
async function initWantSharingButton() {
    const btn = document.getElementById('btnWantSharing');
    if (!btn) return;
    try {
        const res = await fetch('/api/platform');
        const server = await res.json();
        const client = detectClientPlatform();
        if (server.os === client.os && server.arch === client.arch) {
            btn.style.display = 'inline-block';
            btn.onclick = async () => {
                btn.disabled = true;
                try {
                    const r = await fetch('/api/download-sharing');
                    const blob = await r.blob();
                    if (!r.ok) {
                        const err = await blob.text();
                        const j = JSON.parse(err);
                        alert(j.error || '下载失败');
                        return;
                    }
                    const cd = r.headers.get('Content-Disposition');
                    const m = cd && cd.match(/filename="?([^";\n]+)"?/);
                    const filename = m ? m[1] : 'Sharing';
                    const a = document.createElement('a');
                    a.href = URL.createObjectURL(blob);
                    a.download = filename;
                    a.click();
                    URL.revokeObjectURL(a.href);
                } catch (e) {
                    alert('下载失败: ' + e.message);
                } finally {
                    btn.disabled = false;
                }
            };
        }
    } catch {
        // 静默失败，不显示按钮
    }
}

/**
 * 初始化：获取根目录列表，若有多个则显示选择器
 */
async function init() {
    const roots = await fetchRoots();
    if (roots.length === 0) {
        document.getElementById('fileList').innerHTML =
            '<p class="loading">暂无共享目录</p>';
        return;
    }
    if (roots.length > 1) {
        const rootList = document.getElementById('rootList');
        const rootSelector = document.getElementById('rootSelector');
        const fileList = document.getElementById('fileList');
        fileList.innerHTML = '';
        rootSelector.style.display = 'block';
        rootList.innerHTML = roots
            .map(
                (r) =>
                    `<li><a href="#" data-root="${r.id ?? r.index}">${escapeHtml(r.alias || '目录 ' + (r.id ?? r.index))}</a></li>`
            )
            .join('');
        rootList.querySelectorAll('a').forEach((a) => {
            a.addEventListener('click', (e) => {
                e.preventDefault();
                currentRoot = String(a.dataset.root);
                rootSelector.style.display = 'none';
                const hash = window.location.hash.slice(1);
                currentPath = hash ? decodeURIComponent(hash) : '';
                navigate(currentPath);
            });
        });
        return;
    }

    currentRoot = String(roots[0].id ?? roots[0].index);
    const hash = window.location.hash.slice(1);
    const path = hash ? decodeURIComponent(hash) : '';
    currentPath = path;
    navigate(path);
}

// 初始化：获取根目录、设置「我也想要 Sharing」按钮
(async () => {
    await initWantSharingButton();
    await init();
})();
