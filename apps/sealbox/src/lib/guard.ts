// 只读防护：屏蔽右键菜单、另存/打印/查看源码快捷键、拖出内容、复制。
// 这些是界面层的「不提供入口」；真正的边界在 Rust 端（无导出命令、明文不落盘）。

const BLOCKED_KEYS = new Set(['s', 'p', 'o', 'u', 'j', 'i'])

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
      if ((mod && BLOCKED_KEYS.has(k)) || k === 'f12' || (mod && e.shiftKey && (k === 'c' || k === 'i'))) {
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
