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
 * 请求目录列表
 */
async function fetchList(root, path) {
    const params = new URLSearchParams({ root: String(root) });
    if (path) params.set('path', path);
    const res = await fetch(`/api/list?${params}`);
    if (!res.ok) throw new Error(await res.text());
    return res.json();
}

/**
 * 获取文件下载 URL
 */
function fileUrl(root, path) {
    return `/api/file?root=${encodeURIComponent(root)}&path=${encodeURIComponent(path)}`;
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
        const item = document.createElement(entry.is_dir ? 'a' : 'a');
        item.className = 'file-item';
        item.href = entry.is_dir ? '#' : fileUrl(currentRoot, entry.path);

        if (entry.is_dir) {
            item.addEventListener('click', (e) => {
                e.preventDefault();
                navigate(entry.path);
            });
        } else {
            item.setAttribute('download', entry.name);
        }

        const icon = entry.is_dir ? '📁' : '📄';
        const meta = entry.is_dir ? '' : (entry.size ? formatSize(entry.size) : '');
        item.innerHTML = `
            <span class="icon">${icon}</span>
            <span class="name">${escapeHtml(entry.name)}</span>
            <span class="meta">${meta}</span>
        `;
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
                    `<li><a href="#" data-root="${r.index}">${escapeHtml(r.alias || '目录 ' + r.index)}</a></li>`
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

    currentRoot = String(roots[0].index);
    const hash = window.location.hash.slice(1);
    const path = hash ? decodeURIComponent(hash) : '';
    currentPath = path;
    navigate(path);
}

init();
