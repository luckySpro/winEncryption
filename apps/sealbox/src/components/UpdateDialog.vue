<script setup lang="ts">
// 升级窗口。强制升级时没有关闭按钮，Escape、点击背景、快捷键都无法关闭，只能升级或前往下载页。
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { api, type InstallProgress } from '../lib/api'
import { dismissOptional, showOptional, startUpdateChecks, update } from '../lib/update'
import { humanSize } from '../lib/format'
import { t, tErr } from '../lib/i18n'

const required = computed(() => update.value?.status === 'required')
const open = computed(() => required.value || (showOptional.value && update.value?.status === 'optional'))
const installing = ref(false)
const progress = ref<InstallProgress | null>(null)
const error = ref('')
const pct = computed(() => (progress.value?.total ? Math.min(100, Math.round((progress.value.done / progress.value.total) * 100)) : null))

async function install() {
  error.value = ''
  installing.value = true
  try {
    await api.updateInstall((p) => (progress.value = p))
  } catch (e) {
    error.value = tErr(e)
    installing.value = false
  }
}

// 强制升级时拦截所有键盘操作（输入框之外），防止通过快捷键绕过。
const block = (e: KeyboardEvent) => {
  if (!required.value) {
    if (e.key === 'Escape' && open.value && !installing.value) dismissOptional()
    return
  }
  e.preventDefault()
  e.stopPropagation()
}
onMounted(() => {
  window.addEventListener('keydown', block, { capture: true })
  startUpdateChecks()
})
onBeforeUnmount(() => window.removeEventListener('keydown', block, { capture: true }))
</script>

<template>
  <div v-if="open && update" class="up-bg" @drop.prevent @dragover.prevent>
    <div class="up" role="alertdialog" aria-modal="true" aria-labelledby="up-title">
      <h2 id="up-title">{{ required ? t('需要升级后才能继续使用') : t('有新版本可用') }}</h2>
      <p class="muted">
        {{ required ? t('当前版本 {cur} 已停止支持，请升级到 {latest}。', { cur: update.current, latest: update.latest ?? '' }) : t('新版本 {latest} 已发布（当前 {cur}）。', { cur: update.current, latest: update.latest ?? '' }) }}
      </p>
      <div v-if="update.notes" class="notes">{{ update.notes }}</div>
      <div v-if="installing" class="prog">
        <div class="bar"><i :style="{ width: (pct ?? 30) + '%' }" :class="{ indet: pct === null }" /></div>
        <span class="muted small">{{ progress ? humanSize(progress.done) + (progress.total ? ' / ' + humanSize(progress.total) : '') : t('正在连接…') }}</span>
        <span class="muted small">{{ t('下载完成后会校验签名、安装并自动重启。') }}</span>
      </div>
      <div v-if="error" class="note danger">{{ error }}</div>
      <div class="row end">
        <button class="btn" @click="api.updateOpenPage()">{{ t('前往下载页面') }}</button>
        <button v-if="!required" class="btn" :disabled="installing" @click="dismissOptional">{{ t('稍后') }}</button>
        <button class="btn primary" :disabled="installing" @click="install">{{ installing ? t('正在升级…') : t('立即升级') }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.up-bg { position: fixed; inset: 0; background: rgba(26, 26, 26, .55); display: grid; place-items: center; padding: 16px; z-index: 1000; }
.up { width: min(520px, 100%); max-height: 100%; overflow: auto; background: var(--surface); border: 1px solid var(--line); border-radius: 16px; padding: 24px; box-shadow: 0 16px 48px rgba(0, 0, 0, .3); display: grid; gap: 12px; }
h2 { margin: 0; font-size: 19px; }
p { margin: 0; }
.notes { background: var(--inset); border-radius: 10px; padding: 12px 14px; font-size: 13px; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 200px; overflow: auto; }
.prog { display: grid; gap: 6px; }
.bar { height: 6px; border-radius: 3px; background: var(--inset); overflow: hidden; }
.bar i { display: block; height: 100%; background: var(--accent); transition: width .2s; }
.bar i.indet { animation: slide 1.2s ease-in-out infinite; }
@keyframes slide { 0% { margin-left: -30%; } 100% { margin-left: 100%; } }
.row.end { display: flex; gap: 8px; justify-content: flex-end; flex-wrap: wrap; }
.small { font-size: 12px; }
</style>
