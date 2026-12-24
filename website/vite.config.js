import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// 静态资源（字体 / 图片 / 全局样式）放在 public/assets 下，
// 保持与原静态站一致的相对目录结构，CSS 内的 url("../fonts/...") 无需改动。
export default defineConfig({
  // GitHub Pages 项目站地址：https://ueuiuiuu.github.io/Flick/
  base: '/Flick/',
  plugins: [vue()],
  build: {
    // 构建产物直接写入仓库根目录的 docs/（Pages 从这里发布）。
    outDir: '../docs',
    emptyOutDir: true
  },
  server: {
    host: '127.0.0.1',
    port: 5173,
    open: false
  },
  preview: {
    host: '127.0.0.1',
    port: 4173
  }
})
