import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig({
  plugins: [vue()],
  optimizeDeps: {
    /** pdf.js 体积大，预打包避免首次打开 PDF 预览时长时间白屏 */
    include: ['pdfjs-dist', 'vue-pdf-embed'],
  },
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  base: '/share/',
  build: {
    outDir: 'dist',
  },
})
