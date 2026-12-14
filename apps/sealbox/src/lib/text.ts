import { fileUrl } from './api'

export const TEXT_LIMIT = 2 * 1024 * 1024

/** 读取文本文件的前 limit 字节；自动识别 UTF-8 / UTF-16 / GBK。 */
export async function loadText(idx: number, size: number, limit = TEXT_LIMIT): Promise<{ text: string; truncated: boolean; encoding: string }> {
  const end = Math.min(size, limit) - 1
  const res = await fetch(fileUrl(idx), size > limit ? { headers: { Range: `bytes=0-${end}` } } : undefined)
  if (!res.ok) throw new Error(`读取失败（${res.status}）`)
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
