// 与 Rust 端通信。在普通浏览器中（vite dev/preview、截图）使用演示数据。

export type Mode = 'viewer' | 'maker' | 'broken' | 'issuer'

export interface SourceView { path: string; packageId: string; needsPassword: boolean }
export interface AppInfo { mode: Mode; maker: boolean; version: string; device: string; source: SourceView | null }
export interface EntryView { path: string; dir: boolean; size: number; mtime: number; exportOnly: boolean }
export interface PackageView {
  packageId: string; device: string; exportUnlocked: boolean; title: string; recipient: string; watermark: string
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

export interface RequestView { code: string; device: string }
export interface LicenseView { issued: number; expires: number }
export interface ExportProgress { done: number; total: number; current: string }
export interface ExportResult { dir: string; files: number; bytes: number; renamed?: number }

export interface UpdateView { status: 'up_to_date' | 'optional' | 'required' | 'unknown'; current: string; latest: string | null; minimum: string | null; notes: string; fresh: boolean; downloadPage: string }
export interface InstallProgress { done: number; total: number | null }
export interface IssuerStatus { configured: boolean; unlocked: boolean; publicKey: string; created: number; lockIn: number }
export interface RequestInfo { packageId: string; device: string; time: number }
export interface Issued { license: string; device: string; expires: number }
export interface IssuedItem { time: number; packageId: string; device: string; expires: number; note: string; license: string }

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
  targets: (): Promise<Target[]> => (inTauri ? invoke('targets') : Promise.resolve([{ id: 'windows', label: 'Windows', ext: '.exe', available: true }, { id: 'macos', label: 'macOS', ext: '.zip', available: true }, { id: 'linux', label: 'Linux', ext: '', available: false }])),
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
  exportRequest: (): Promise<RequestView> => (inTauri ? invoke('export_request') : Promise.resolve({ code: 'SBX1-NVTQK-2QM9W-XDH4T-ZPL8C-JN2RV-E6YB3-KAQ7M-F0TUS-AVR3Q-LMZ4D-HXW2P-C7NKE-B5YTG-QJ3MS-RV6LZ-UA2XP-F9KDT-W4NHE-C8QJM-ZR5VB-LT3YA-PX6KG', device: '7F3A-K2' })),
  exportUnlock: (code: string): Promise<LicenseView> => (inTauri ? invoke('export_unlock', { code }) : code.trim() ? Promise.resolve({ issued: 1797225960, expires: 1797830760 }) : Promise.reject(new Error('代码格式不正确，请完整复制后再粘贴'))),
  async exportAll(onProgress: (p: ExportProgress) => void): Promise<ExportResult | null> {
    if (!inTauri) {
      onProgress({ done: 820_000_000, total: 1_954_000_000, current: '02-源代码/gateway/main.rs' })
      return q.get('exported') ? { dir: 'D:\\导出\\二期交付-华东项目', files: 486, bytes: 1_954_000_000 } : new Promise(() => {})
    }
    const { Channel } = await import('@tauri-apps/api/core')
    const ch = new Channel<ExportProgress>()
    ch.onmessage = onProgress
    return invoke('export_all', { onProgress: ch })
  },
  exportCancel: (): Promise<void> => (inTauri ? invoke('export_cancel') : Promise.resolve()),
  updateCheck: (): Promise<UpdateView> => {
    if (inTauri) return invoke('update_check')
    const st = (q.get('update') as UpdateView['status']) || 'up_to_date'
    return Promise.resolve({ status: st, current: '0.1.0', latest: st === 'up_to_date' ? '0.1.0' : '0.2.0', minimum: st === 'required' ? '0.2.0' : '0.1.0', notes: '修复 macOS 交付包在 Apple 芯片上的启动问题；Excel 预览支持冻结窗格。', fresh: true, downloadPage: 'https://github.com/luckySpro/winEncryption/releases/latest' })
  },
  async updateInstall(onProgress: (p: InstallProgress) => void): Promise<void> {
    if (!inTauri) {
      onProgress({ done: 7_400_000, total: 18_200_000 })
      return new Promise(() => {})
    }
    const { Channel } = await import('@tauri-apps/api/core')
    const ch = new Channel<InstallProgress>()
    ch.onmessage = onProgress
    return invoke('update_install', { onProgress: ch })
  },
  updateOpenPage: (): Promise<void> => (inTauri ? invoke('update_open_page') : Promise.resolve()),
  revealDir: (path: string): Promise<void> => (inTauri ? invoke('reveal_dir', { path }) : Promise.resolve()),
  issuer: {
    status: (): Promise<IssuerStatus> => (inTauri ? invoke('status') : Promise.resolve({ configured: q.get('kg') !== 'new', unlocked: !q.get('kg'), publicKey: '3b6a27bcceb6a42d62a3a8d02a6f0d73a27f3c2a1f0e5e3a7f1b2c3d4e5f6a7b', created: 1796000000, lockIn: 900 })),
    setup: (passphrase: string, imp: boolean): Promise<IssuerStatus | null> => (inTauri ? invoke('setup', { passphrase, import: imp }) : Promise.resolve(null)),
    unlock: (passphrase: string): Promise<IssuerStatus> => (inTauri ? invoke('unlock', { passphrase }) : Promise.reject(new Error('口令不正确'))),
    lock: (): Promise<IssuerStatus> => (inTauri ? invoke('lock') : Promise.reject(new Error('demo'))),
    parseRequest: (code: string): Promise<RequestInfo> => (inTauri ? invoke('parse_request', { code }) : Promise.resolve({ packageId: '80ab16bd55164e7170e37d35fca5b5be', device: '7F3A-K2', time: 1797225600 })),
    issue: (code: string, days: number, note: string): Promise<Issued> => (inTauri ? invoke('issue', { code, days, note }) : Promise.resolve({ license: 'SBL1-QK3M8-ZPAT7-XV2NH-CWJ4R-LD9EY-B6SF7-GUMC5-KXR8P-HA2TV-N7QJE-3WPZ4-L6KDB-RT5MA-YQ2XC-V8NJH-E4WPL-K7SDG-M3ZBF-Q9TXA-H5RVC-NJ2LE-W6YKP-D8MZT-QA3GB-XS7VH-R4NCJ-L2EPW-Y9KTM-F5QDA-ZBG7X-HN3RV-C6JLS-P8EWT-K4MQY-A2DZG-X7BVN', device: '7F3A-K2', expires: 1797830760 })),
    log: (): Promise<IssuedItem[]> => (inTauri ? invoke('issued_log') : Promise.resolve([
      { time: 1797225960, packageId: '80ab16bd55164e7170e37d35fca5b5be', device: '7F3A-K2', expires: 1797830760, note: '二期验收后正式移交', license: '' },
      { time: 1796791920, packageId: 'c21d8m0a93f1e6b2d4c57a8e9f0b1c2d', device: 'C21D-8M', expires: 0, note: '一期补充资料', license: '' },
    ])),
    exportLog: (): Promise<string | null> => (inTauri ? invoke('export_log') : Promise.resolve(null)),
    backup: (): Promise<string | null> => (inTauri ? invoke('backup') : Promise.resolve(null)),
  },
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
  ['01-设计文档/施工说明.docx', 37296, 'sample.docx'],
  ['01-设计文档/工程量清单.xlsx', 6074, 'sample.xlsx'],
  ['01-设计文档/设备清单.csv', 160, 'sample.csv'],
  ['01-设计文档/扫描图纸.tif', 46080, 'sample.tif'],
  ['01-设计文档/管网总图.dwg', 96_000_000],
  ['01-设计文档/部署说明.md', 6_000, 'deploy.md'],
  ['02-源代码', 0],
  ['02-源代码/gateway', 0],
  ['02-源代码/gateway/main.rs', 4_200, 'main.rs'],
  ['02-源代码/gateway/config.json', 900, 'config.json'],
  ['03-汇报材料', 0],
  ['03-汇报材料/现场照片.png', 1_200_000, 'photo.png'],
  ['03-汇报材料/交付汇报.pptx', 30511, 'sample.pptx'],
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
      mode, maker: mode === 'maker', version: '0.1.0', device: '7F3A-K2',
      source: mode === 'viewer' || (mode === 'maker' && q.get('open')) ? { path: '二期交付-华东项目.exe', packageId: 'demo', needsPassword: q.get('pw') === '1' } : null,
    }
  },
  async unlock(password?: string): Promise<PackageView> {
    if (q.get('pw') === '1' && password !== '123456') throw new Error('密码不正确')
    const entries = DEMO.map(([path, size]) => ({ path, dir: size === 0, size, mtime: 1796884320, exportOnly: path.endsWith('.dwg') }))
    return {
      packageId: '80ab16bd55164e7170e37d35fca5b5be', device: '7F3A-K2', exportUnlocked: false, title: '二期交付-华东项目', recipient: '华东设计院 · 王工',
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
