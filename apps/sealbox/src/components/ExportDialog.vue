<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { api, inTauri, type ExportProgress, type ExportResult, type LicenseView, type PackageView } from '../lib/api'
import { fmtTime, humanSize } from '../lib/format'

const props = defineProps<{ pkg: PackageView }>()
const emit = defineEmits<{ close: [] }>()

const request = ref('')
const reqError = ref('')
const copied = ref(false)
const code = ref('')
const verifying = ref(false)
const error = ref('')
const license = ref<LicenseView | null>(null)
const progress = ref<ExportProgress | null>(null)
const result = ref<ExportResult | null>(null)
const exporting = ref(false)

const q = new URLSearchParams(location.search)

onMounted(async () => {
  try {
    request.value = (await api.exportRequest()).code
  } catch (e) {
    reqError.value = String(e).replace(/^Error: /, '')
  }
  if (!inTauri && q.get('licensed')) {
    code.value = 'SBL1-…'
    await verify()
    if (q.get('exporting') || q.get('exported')) start()
  }
})

async function copy() {
  await navigator.clipboard.writeText(request.value)
  copied.value = true
  setTimeout(() => (copied.value = false), 2000)
}

async function verify() {
  verifying.value = true
  error.value = ''
  try {
    license.value = await api.exportUnlock(code.value)
  } catch (e) {
    error.value = String(e).replace(/^Error: /, '')
  } finally {
    verifying.value = false
  }
}

async function start() {
  exporting.value = true
  error.value = ''
  progress.value = { done: 0, total: props.pkg.totalSize, current: '' }
  try {
    const r = await api.exportAll((p) => (progress.value = p))
    if (r) result.value = r
  } catch (e) {
    const m = String(e).replace(/^Error: /, '')
    error.value = m === '已取消' ? '已取消导出，已导出的文件保留在目标文件夹中。' : m
  } finally {
    exporting.value = false
    progress.value = null
  }
}

const pct = computed(() => (progress.value && progress.value.total ? Math.min(100, (progress.value.done / progress.value.total) * 100) : 0))
const step = computed(() => (result.value ? 4 : license.value ? 3 : 2))
</script>

<template>
  <div class="modal-bg" @keydown.esc="!exporting && emit('close')">
    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="exp-title">
      <h2 id="exp-title">申请完整导出</h2>
      <p class="muted sub">完整导出需要交付方针对这台电脑签发的授权码。本机设备码 <b>{{ pkg.device }}</b>。</p>

      <div class="num">
        <div class="c">1</div>
        <div class="grow">
          <b>把申请码发给交付方</b>
          <div v-if="reqError" class="note danger">⚠ {{ reqError }}</div>
          <div v-else class="code-box" :class="{ loading: !request }">{{ request || '正在生成…' }}</div>
          <div class="row"><button class="btn sm" :disabled="!request" @click="copy">{{ copied ? '✓ 已复制' : '复制申请码' }}</button></div>
        </div>
      </div>

      <div class="num">
        <div class="c" :class="{ dim: step < 2 }">2</div>
        <div class="grow">
          <b>粘贴交付方回复的授权码</b>
          <template v-if="!license">
            <textarea v-model="code" class="input code" rows="3" spellcheck="false" placeholder="SBL1-…" />
            <div v-if="error" class="note danger">⚠ {{ error }}</div>
          </template>
          <div v-else class="note ok">✓ 授权有效 · {{ license.expires ? fmtTime(license.expires) + ' 前可导出' : '不过期' }}</div>
        </div>
      </div>

      <div class="num">
        <div class="c" :class="{ dim: step < 3 }">3</div>
        <div class="grow">
          <b>选择导出位置</b>
          <div class="muted small">按原目录结构导出全部 {{ pkg.fileCount }} 个文件（{{ humanSize(pkg.totalSize) }}），每个文件都会校验完整性。</div>
          <div v-if="progress" class="prog-wrap">
            <div class="prog"><i :style="{ width: pct + '%' }" /></div>
            <div class="row small muted"><span class="cur">{{ progress.current }}</span><span class="sp" />{{ humanSize(progress.done) }} / {{ humanSize(progress.total) }}</div>
          </div>
          <div v-if="result" class="note ok">✓ 已导出 {{ result.files }} 个文件（{{ humanSize(result.bytes) }}），全部通过校验。<a class="link" @click="api.revealDir(result.dir)">打开文件夹</a></div>
          <div v-if="license && error" class="note danger">⚠ {{ error }}</div>
        </div>
      </div>

      <div class="row actions">
        <button v-if="exporting" class="btn" @click="api.exportCancel()">取消导出</button>
        <button v-else class="btn" @click="emit('close')">{{ result ? '完成' : '关闭' }}</button>
        <button v-if="!license" class="btn primary" :disabled="!code.trim() || verifying" @click="verify">{{ verifying ? '正在验证…' : '验证授权码' }}</button>
        <button v-else-if="!result" class="btn primary" :disabled="exporting" @click="start">{{ exporting ? '正在导出…' : '选择位置并导出' }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-bg { position: fixed; inset: 0; background: rgba(26, 26, 26, .45); display: grid; place-items: center; padding: 16px; z-index: 100; }
.modal { width: min(580px, 100%); max-height: 100%; overflow: auto; background: var(--surface); border: 1px solid var(--line); border-radius: 16px; padding: 24px; box-shadow: 0 16px 48px rgba(0, 0, 0, .25); }
h2 { font-size: 20px; }
.sub { margin: 4px 0 0; }
.num { display: flex; gap: 12px; margin-top: 18px; }
.c { width: 24px; height: 24px; flex: none; border-radius: 50%; background: var(--accent); color: var(--on-accent); font-size: 12px; display: grid; place-items: center; font-weight: 700; }
.c.dim { background: var(--line-strong); }
.grow { flex: 1; min-width: 0; display: grid; gap: 8px; }
.code-box { font-family: ui-monospace, Consolas, monospace; font-size: 12.5px; background: var(--inset); border: 1px solid var(--line); border-radius: 8px; padding: 10px 12px; overflow-wrap: anywhere; line-height: 1.7; -webkit-user-select: all; user-select: all; }
.code-box.loading { color: var(--text-3); }
.code { font-family: ui-monospace, Consolas, monospace; font-size: 12.5px; resize: none; }
.note.ok { background: var(--ok-bg); color: var(--ok); }
.small { font-size: 12px; }
.prog-wrap { display: grid; gap: 6px; }
.prog { height: 8px; background: var(--inset); border-radius: 999px; overflow: hidden; }
.prog i { display: block; height: 100%; background: var(--accent); transition: width .2s; }
.cur { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; flex: 1; }
.link { color: var(--accent); font-weight: 600; cursor: pointer; margin-left: 6px; }
.actions { justify-content: flex-end; margin-top: 22px; }
</style>
