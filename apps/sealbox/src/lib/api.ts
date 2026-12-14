// 与 Rust 端通信。在普通浏览器中（vite dev/preview、截图）使用演示数据。

export type Mode = 'viewer' | 'maker' | 'broken'

export interface SourceView { path: string; packageId: string; needsPassword: boolean }
export interface AppInfo { mode: Mode; maker: boolean; version: string; device: string; source: SourceView | null }
export interface EntryView { path: string; dir: boolean; size: number; mtime: number; exportOnly: boolean }
export interface PackageView {
  packageId: string; title: string; recipient: string; watermark: string
  created: number; viewUntil: number | null; fileCount: number; totalSize: number; entries: EntryView[]
}

export interface Settings { issuerPub: string; watermark: string; excludes: string[]; lastOutputDir: string | null }
export interface ScanEntry { path: string; dir: boolean; size: number; exportOnly: boolean }
export type ScanView =
  | { kind: 'package' }
  | { kind: 'source'; path: string; name: string; files: number; dirs: number; total: number; exportOnly: number; entries: ScanEntry[]; excluded: string[]; skipped: string[] }
export interface Target { id: string; label: string; ext: string; available: boolean }
export interface BuildRequest { source: string; title: string; recipient: string; watermark: string; password: string | null; viewUntil: number | null; target: string }
export interface BuildProgress { stage: 'scan' | 'encrypt' | 'finish'; done: number; total: number; current: string }
export interface HistoryItem { time: number; title: string; recipient: string; packageId: string; output: string; target: string; files: number; plainBytes: number; outputBytes: number; password: boolean }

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
  settings: (): Promise<Settings> => (inTauri ? invoke('maker_settings') : mock.settings()),
  saveSettings: (settings: Settings): Promise<Settings> => (inTauri ? invoke('save_settings', { settings }) : Promise.resolve(settings)),
  generateIssuer: (): Promise<Settings | null> => (inTauri ? invoke('generate_issuer') : mock.settings()),
  pickSource: (folder: boolean): Promise<string | null> => (inTauri ? invoke('pick_source', { folder }) : Promise.resolve('D:\\交付\\二期交付-华东项目')),
  scan: (path: string): Promise<ScanView> => (inTauri ? invoke('scan', { path }) : mock.scan(path)),
  targets: (): Promise<Target[]> => (inTauri ? invoke('targets') : Promise.resolve([{ id: 'windows', label: 'Windows', ext: '.exe', available: true }, { id: 'linux', label: 'Linux', ext: '', available: false }])),
  async build(req: BuildRequest, onProgress: (p: BuildProgress) => void): Promise<HistoryItem | null> {
    if (!inTauri) return mock.build(req, onProgress)
    const { Channel } = await import('@tauri-apps/api/core')
    const ch = new Channel<BuildProgress>()
    ch.onmessage = onProgress
    return invoke('build', { req, onProgress: ch })
  },
  cancelBuild: (): Promise<void> => (inTauri ? invoke('cancel_build') : Promise.resolve()),
  history: (): Promise<HistoryItem[]> => (inTauri ? invoke('history') : mock.history()),
  reveal: (path: string): Promise<void> => (inTauri ? invoke('reveal', { path }) : Promise.resolve()),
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
  async settings(): Promise<Settings> {
    return { issuerPub: q.get('nokey') ? '' : '3b6a27bcceb6a42d62a3a8d02a6f0d73a27f3c2a1f0e5e3a7f1b2c3d4e5f6a7b', watermark: '{recipient} · {device} · {time}', excludes: ['.git', '.svn', 'node_modules', '.DS_Store', 'Thumbs.db', 'desktop.ini', '__MACOSX'], lastOutputDir: null }
  },
  async scan(path: string): Promise<ScanView> {
    const u = await this.unlock('123456')
    const entries = u.entries.map((e) => ({ path: e.path, dir: e.dir, size: e.size, exportOnly: e.exportOnly }))
    return { kind: 'source', path, name: '二期交付-华东项目', files: 486, dirs: 37, total: 1_954_000_000, exportOnly: 23, entries, excluded: ['.git', '02-源代码/web/node_modules'], skipped: [] }
  },
  async build(_req: BuildRequest, onProgress: (p: BuildProgress) => void): Promise<HistoryItem | null> {
    onProgress({ stage: 'encrypt', done: 1_210_000_000, total: 1_954_000_000, current: '02-源代码/gateway/main.rs' })
    return new Promise(() => {})
  },
  async history(): Promise<HistoryItem[]> {
    return [
      { time: 1797225960, title: '二期交付-华东项目', recipient: '华东设计院 · 王工', packageId: '80ab16bd55164e7170e37d35fca5b5be', output: 'D:\\交付包\\二期交付-华东项目.exe', target: 'windows', files: 486, plainBytes: 1_954_000_000, outputBytes: 1_402_000_000, password: false },
      { time: 1796791920, title: '一期补充资料', recipient: '市政集团 · 李工', packageId: 'c21d8m0a93f1e6b2d4c57a8e9f0b1c2d', output: 'D:\\交付包\\一期补充资料.exe', target: 'windows', files: 58, plainBytes: 212_000_000, outputBytes: 168_000_000, password: true },
    ]
  },
  async open(): Promise<SourceView | null> {
    return { path: '演示.exe', packageId: 'demo', needsPassword: false }
  },
}
