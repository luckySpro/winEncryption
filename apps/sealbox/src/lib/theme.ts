import { ref } from 'vue'

export type Theme = 'light' | 'dark'
const KEY = 'sealbox.theme'
export const theme = ref<Theme>('light')

function apply(t: Theme) {
  theme.value = t
  document.documentElement.dataset.theme = t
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
