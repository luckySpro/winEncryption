import { t } from './i18n'
import { fileUrl } from './api'

export const TEXT_LIMIT = 2 * 1024 * 1024

/** 读取文本文件的前 limit 字节；自动识别 UTF-8 / UTF-16 / GBK。 */
export async function loadText(idx: number, size: number, limit = TEXT_LIMIT): Promise<{ text: string; truncated: boolean; encoding: string }> {
  const end = Math.min(size, limit) - 1
  const res = await fetch(fileUrl(idx), size > limit ? { headers: { Range: `bytes=0-${end}` } } : undefined)
  if (!res.ok) throw new Error(t('读取失败（{s}）', { s: res.status }))
  const buf = new Uint8Array(await res.arrayBuffer())
  const truncated = size > limit
  let encoding = 'utf-8'
  if (buf[0] === 0xff && buf[1] === 0xfe) encoding = 'utf-16le'
  else if (buf[0] === 0xfe && buf[1] === 0xff) encoding = 'utf-16be'
  else {
    try {
      // 截断处可能切开多字节字符，只校验前面部分。
      new TextDecoder('utf-8', { fatal: true }).decode(truncated ? buf.subarray(0, Math.max(0, buf.length - 4)) : buf)
    } catch {
      encoding = 'gbk'
    }
  }
  return { text: new TextDecoder(encoding).decode(buf), truncated, encoding }
}

/** Office/TIFF 等需要整文件解析的格式的大小上限（与 seal:// 协议整文件读取上限一致）。 */
export const WHOLE_LIMIT = 256 * 1024 * 1024

export async function loadWhole(idx: number, size: number): Promise<ArrayBuffer> {
  if (size > WHOLE_LIMIT) throw new Error(t('文件超过 256 MB，无法在应用内预览，请申请完整导出'))
  const res = await fetch(fileUrl(idx))
  if (!res.ok) throw new Error(t('读取失败（{s}）', { s: res.status }))
  return res.arrayBuffer()
}

/** RFC 4180 风格的 CSV/TSV 解析（支持引号、转义引号、字段内换行）。 */
export function parseDelimited(text: string, sep: string, maxRows = Infinity): { rows: string[][]; truncated: boolean } {
  const rows: string[][] = []
  let row: string[] = []
  let f = ''
  let q = false
  let i = text.charCodeAt(0) === 0xfeff ? 1 : 0
  for (; i < text.length; i++) {
    const c = text[i]
    if (q) {
      if (c === '"') {
        if (text[i + 1] === '"') { f += '"'; i++ } else q = false
      } else f += c
    } else if (c === '"' && f === '') q = true
    else if (c === sep) { row.push(f); f = '' }
    else if (c === '\n' || c === '\r') {
      if (c === '\r' && text[i + 1] === '\n') i++
      row.push(f); f = ''
      rows.push(row); row = []
      if (rows.length >= maxRows) return { rows, truncated: i < text.length - 1 }
    } else f += c
  }
  if (f !== '' || row.length) { row.push(f); rows.push(row) }
  return { rows, truncated: false }
}
