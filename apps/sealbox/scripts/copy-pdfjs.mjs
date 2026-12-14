// 把 pdf.js 的 CJK 字符映射、标准字体和 wasm 解码器复制到 public/pdfjs，离线可用。
import { cpSync, existsSync, mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const root = dirname(require.resolve('pdfjs-dist/package.json'))
const out = join(import.meta.dirname, '..', 'public', 'pdfjs')
mkdirSync(out, { recursive: true })
for (const d of ['cmaps', 'standard_fonts', 'wasm', 'iccs']) {
  const src = join(root, d)
  if (existsSync(src)) cpSync(src, join(out, d), { recursive: true })
}
console.log('pdf.js 资源已复制到', out)
