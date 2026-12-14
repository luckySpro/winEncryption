// 升级检查：启动约 3 秒后检查一次，之后每 6 小时一次；设置页可手动检查。
// required 时弹出不可关闭的升级窗口；optional 每个版本只提示一次。
import { ref } from 'vue'
import { api, type UpdateView } from './api'

export const update = ref<UpdateView | null>(null)
export const checking = ref(false)
export const showOptional = ref(false)
const SEEN = 'sealbox.update.seen'

export async function checkUpdate(manual = false): Promise<UpdateView | null> {
  checking.value = true
  try {
    const u = await api.updateCheck()
    update.value = u
    if (u.status === 'optional' && u.latest && (manual || localStorage.getItem(SEEN) !== u.latest)) showOptional.value = true
    return u
  } catch {
    return null
  } finally {
    checking.value = false
  }
}

export function dismissOptional() {
  if (update.value?.latest) localStorage.setItem(SEEN, update.value.latest)
  showOptional.value = false
}

let timer: number | undefined
export function startUpdateChecks() {
  if (timer !== undefined) return
  window.setTimeout(() => void checkUpdate(), 3000)
  timer = window.setInterval(() => void checkUpdate(), 6 * 3600 * 1000)
}
