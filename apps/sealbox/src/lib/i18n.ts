// 界面多语言：简体中文为源文本（也是键），其他语言按键查表，缺失时回退到简体中文。
// 文本中的 {name} 占位符由 t() 的第二个参数替换。
import { ref } from 'vue'
import zhTW from '../locales/zh-TW.json'
import en from '../locales/en.json'
import ja from '../locales/ja.json'

export type Locale = 'zh-CN' | 'zh-TW' | 'en' | 'ja'
export const LOCALES: { id: Locale; label: string }[] = [
  { id: 'zh-CN', label: '简体中文' },
  { id: 'zh-TW', label: '繁體中文' },
  { id: 'en', label: 'English' },
  { id: 'ja', label: '日本語' },
]
const TABLES: Record<Locale, Record<string, string>> = { 'zh-CN': {}, 'zh-TW': zhTW, en, ja }
const KEY = 'sealbox.locale'

export function systemLocale(langs: readonly string[] = typeof navigator !== 'undefined' ? navigator.languages : []): Locale {
  for (const l of langs.map((x) => x.toLowerCase())) {
    if (/^zh-(tw|hk|mo)|^zh-hant/.test(l)) return 'zh-TW'
    if (l.startsWith('zh')) return 'zh-CN'
    if (l.startsWith('ja')) return 'ja'
    if (l.startsWith('en')) return 'en'
  }
  return 'zh-CN'
}

function initial(): Locale {
  const q = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('lang') : null
  const saved = q ?? (typeof localStorage !== 'undefined' ? localStorage.getItem(KEY) : null)
  return LOCALES.some((l) => l.id === saved) ? (saved as Locale) : systemLocale()
}

export const locale = ref<Locale>(initial())

export function setLocale(l: Locale | 'system') {
  if (l === 'system') localStorage.removeItem(KEY)
  else localStorage.setItem(KEY, l)
  locale.value = l === 'system' ? systemLocale() : l
  document.documentElement.lang = locale.value
}

export function t(key: string, args?: Record<string, string | number>): string {
  const s = TABLES[locale.value][key] || key
  return args ? s.replace(/\{(\w+)\}/g, (m, k) => (k in args ? String(args[k]) : m)) : s
}

/** 翻译后端返回的错误：整句命中则翻译，否则原样显示。 */
export const tErr = (e: unknown) => t(String(e instanceof Error ? e.message : e).replace(/^Error: /, ''))
