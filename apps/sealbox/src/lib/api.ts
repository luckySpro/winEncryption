// 与 Rust 端通信。在普通浏览器中（vite dev/preview、截图）使用演示数据。

export type Mode = 'viewer' | 'maker' | 'broken'

export interface SourceView { path: string; packageId: string; needsPassword: boolean }
export interface AppInfo { mode: Mode; maker: boolean; version: string; device: string; source: SourceView | null }
export interface EntryView { path: string; dir: boolean; size: number; mtime: number; exportOnly: boolean }
export interface PackageView {
  packageId: string; title: string; recipient: string; watermark: string
  created: number; viewUntil: number | null; fileCount: number; totalSize: number; entries: EntryView[]
}

export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<T>(cmd, args)
}

/** 包内第 idx 个文件的读取地址（seal:// 协议，支持 Range）。 */
let toSrc: (idx: number) => string = (idx) => mock.url(idx)
if (inTauri) {
  const { convertFileSrc } = await import('@tauri-apps/api/core')
  toSrc = (idx) => convertFileSrc(String(idx), 'seal')
}
export const fileUrl = (idx: number) => toSrc(idx)

export const api = {
  appInfo: (): Promise<AppInfo> => (inTauri ? invoke('app_info') : mock.appInfo()),
  unlock: (password?: string): Promise<PackageView> => (inTauri ? invoke('unlock', { password: password || null }) : mock.unlock(password)),
  openPackage: (path?: string): Promise<SourceView | null> => (inTauri ? invoke('open_package', { path: path ?? null }) : mock.open()),
  closePackage: (): Promise<void> => (inTauri ? invoke('close_package') : Promise.resolve()),
  async onFileDrop(cb: (paths: string[]) => void): Promise<() => void> {
    if (!inTauri) return () => {}
    const { getCurrentWebview } = await import('@tauri-apps/api/webview')
    return getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === 'drop') cb(e.payload.paths)
    })
  },
}

// ---------------- 演示数据 ----------------

const q = typeof location !== 'undefined' ? new URLSearchParams(location.search) : new URLSearchParams()
const DEMO: [string, number, string?][] = [
  ['01-设计文档', 0],
  ['01-设计文档/总体设计说明书 v3.2.pdf', 18_400_000, 'design.pdf'],
  ['01-设计文档/接口规范.docx', 2_100_000],
  ['01-设计文档/工程量清单.xlsx', 860_000],
  ['01-设计文档/管网总图.dwg', 96_000_000],
  ['01-设计文档/部署说明.md', 6_000, 'deploy.md'],
  ['02-源代码', 0],
  ['02-源代码/gateway', 0],
  ['02-源代码/gateway/main.rs', 4_200, 'main.rs'],
  ['02-源代码/gateway/config.json', 900, 'config.json'],
  ['03-汇报材料', 0],
  ['03-汇报材料/现场照片.png', 1_200_000, 'photo.png'],
  ['03-汇报材料/阶段汇报.pptx', 38_000_000],
  ['03-汇报材料/现场演示.mp4', 240_000_000],
  ['README.txt', 1_000, 'readme.txt'],
]

const mock = {
  url(idx: number) {
    const f = DEMO[idx]?.[2]
    return f ? `/demo/${f}` : 'about:blank'
  },
  async appInfo(): Promise<AppInfo> {
    const mode = (q.get('mode') as Mode) || 'viewer'
    return {
      mode, maker: mode !== 'viewer', version: '0.1.0', device: '7F3A-K2',
      source: mode === 'viewer' || q.get('open') ? { path: '二期交付-华东项目.exe', packageId: 'demo', needsPassword: q.get('pw') === '1' } : null,
    }
  },
  async unlock(password?: string): Promise<PackageView> {
    if (q.get('pw') === '1' && password !== '123456') throw new Error('密码不正确')
    const entries = DEMO.map(([path, size]) => ({ path, dir: size === 0, size, mtime: 1796884320, exportOnly: path.endsWith('.dwg') }))
    return {
      packageId: '80ab16bd55164e7170e37d35fca5b5be', title: '二期交付-华东项目', recipient: '华东设计院 · 王工',
      watermark: '{recipient} · {device} · {time}', created: 1797225960, viewUntil: null,
      fileCount: entries.filter((e) => !e.dir).length, totalSize: entries.reduce((a, e) => a + e.size, 0), entries,
    }
  },
  async open(): Promise<SourceView | null> {
    return { path: '演示.exe', packageId: 'demo', needsPassword: false }
  },
}
