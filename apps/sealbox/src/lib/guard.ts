// 只读防护：屏蔽右键菜单、另存/打印/查看源码/刷新/查找快捷键、拖出内容、复制。
// 刷新（F5、Ctrl+R）会让带密码的交付包退回锁屏；Ctrl+F 会唤出 WebView2 自带的查找条。
// 这些是界面层的「不提供入口」；真正的边界在 Rust 端（无导出命令、明文不落盘）。

const BLOCKED_KEYS = new Set(['s', 'p', 'o', 'u', 'j', 'i', 'r', 'f', 'g'])
const BLOCKED_FKEYS = new Set(['f3', 'f5', 'f7', 'f12'])

export function installGuards() {
  const isField = (t: EventTarget | null) => t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement

  window.addEventListener('contextmenu', (e) => {
    if (!isField(e.target)) e.preventDefault()
  })
  window.addEventListener(
    'keydown',
    (e) => {
      const k = e.key.toLowerCase()
      const mod = e.ctrlKey || e.metaKey
      if ((mod && BLOCKED_KEYS.has(k)) || BLOCKED_FKEYS.has(k) || (mod && e.shiftKey && (k === 'c' || k === 'i'))) {
        e.preventDefault()
        e.stopPropagation()
      }
    },
    { capture: true },
  )
  window.addEventListener('dragstart', (e) => e.preventDefault())
  for (const ev of ['copy', 'cut'] as const) {
    window.addEventListener(ev, (e) => {
      if (!isField(e.target)) e.preventDefault()
    })
  }
  // 拦截页面内链接跳转（Markdown 等内容中的链接不导航）。
  window.addEventListener(
    'click',
    (e) => {
      const a = (e.target as HTMLElement | null)?.closest?.('a')
      if (a && a.getAttribute('href')) e.preventDefault()
    },
    { capture: true },
  )
  window.addEventListener('beforeprint', () => document.body.classList.add('no-print'))
}
