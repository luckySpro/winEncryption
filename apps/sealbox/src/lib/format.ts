export function humanSize(n: number): string {
  const u = ['B', 'KB', 'MB', 'GB', 'TB']
  let f = n
  let i = 0
  while (f >= 1024 && i < u.length - 1) {
    f /= 1024
    i++
  }
  return i === 0 ? `${n} B` : `${f.toFixed(f >= 100 ? 0 : 1)} ${u[i]}`
}

export function fmtTime(sec: number): string {
  if (!sec) return '—'
  const d = new Date(sec * 1000)
  const p = (x: number) => String(x).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

export function extOf(path: string): string {
  const base = path.split('/').pop() ?? path
  const lower = base.toLowerCase()
  const i = lower.lastIndexOf('.')
  if (i === 0) return lower.slice(1)
  return i > 0 ? lower.slice(i + 1) : lower
}

export type Kind = 'pdf' | 'image' | 'svg' | 'video' | 'audio' | 'markdown' | 'text' | 'docx' | 'xlsx' | 'pptx' | 'csv' | 'tiff' | 'none'

const IMAGE = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'ico', 'avif']
const VIDEO = ['mp4', 'm4v', 'mov', 'webm']
const AUDIO = ['mp3', 'm4a', 'aac', 'wav', 'ogg', 'oga', 'flac']

export function kindOf(path: string, exportOnly: boolean): Kind {
  if (exportOnly) return 'none'
  const e = extOf(path)
  if (e === 'pdf') return 'pdf'
  if (e === 'svg') return 'svg'
  if (IMAGE.includes(e)) return 'image'
  if (VIDEO.includes(e)) return 'video'
  if (AUDIO.includes(e)) return 'audio'
  if (e === 'md' || e === 'markdown') return 'markdown'
  if (e === 'docx') return 'docx'
  if (e === 'xlsx' || e === 'xlsm') return 'xlsx'
  if (e === 'pptx') return 'pptx'
  if (e === 'csv' || e === 'tsv') return 'csv'
  if (e === 'tif' || e === 'tiff') return 'tiff'
  return 'text'
}

export function iconOf(path: string, dir: boolean, exportOnly: boolean): string {
  if (dir) return '📁'
  if (exportOnly) return '🔒'
  switch (kindOf(path, false)) {
    case 'pdf': return '📄'
    case 'image': case 'svg': case 'tiff': return '🖼'
    case 'video': return '🎬'
    case 'audio': return '🎵'
    case 'markdown': return '📝'
    case 'xlsx': case 'csv': return '📊'
    case 'pptx': return '📽'
    case 'docx': return '📝'
    default: return '📃'
  }
}

/** 类型名（简体中文原文，显示时经 t() 翻译）。 */
export const KIND_LABEL: Record<Kind, string> = {
  pdf: 'PDF 文档', image: '图片', svg: 'SVG 图像', video: '视频', audio: '音频',
  markdown: 'Markdown 文档', text: '文本 / 代码', docx: 'Word 文档', xlsx: 'Excel 工作簿', pptx: 'PowerPoint 演示文稿', csv: '表格（CSV）', tiff: 'TIFF 图像', none: '仅导出后可用',
}
