# Sharing 管理端前端（`sharing-manager/ui`）

## 技术栈

与 `crates/sharing-server/ui` 一致：**Vue 3 + Vite + TypeScript + PrimeVue**。

## 常用命令

```bash
cd crates/sharing-manager/ui
npm ci
npm run dev    # 与 src-tauri 中 devUrl 联调，需另开终端 cargo tauri dev
npm run build  # 产出 dist/，供 Tauri frontendDist 打包嵌入
```

## 说明

- 业务状态集中在 `src/composables/useManagerStore.ts`（模块级单例），与 Tauri `invoke` 读写配置一致。
- 虚拟路径树算法在 `src/lib/vfsTree.ts`，与已移除的 `ui-old` 行为对齐。
