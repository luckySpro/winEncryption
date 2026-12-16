import { ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { inTauri } from './api'

export type Theme = 'light' | 'dark'
const KEY = 'sealbox.theme'
export const theme = ref<Theme>('light')

function apply(t: Theme) {
  theme.value = t
  document.documentElement.dataset.theme = t
  // 同步系统标题栏（Windows 11 / macOS），否则深色模式下标题栏仍是白色。
  if (inTauri) getCurrentWindow().setTheme(t).catch(() => {})
}

export function initTheme() {
  const q = new URLSearchParams(location.search).get('theme') as Theme | null
  const saved = localStorage.getItem(KEY) as Theme | null
  const sys: Theme = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
  apply(q ?? saved ?? sys)
}

export function toggleTheme() {
  const t: Theme = theme.value === 'dark' ? 'light' : 'dark'
  localStorage.setItem(KEY, t)
  apply(t)
}
