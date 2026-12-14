import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// Tauri 开发服务器固定端口；生产构建产物由 Rust 内嵌。
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: ['es2022', 'chrome110', 'safari16'],
    chunkSizeWarningLimit: 2000,
    sourcemap: false,
  },
})
