<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { api, inTauri, type BuildProgress, type HistoryItem, type ScanView, type Settings, type Target } from '../../lib/api'
import { buildTree } from '../../lib/tree'
import { humanSize } from '../../lib/format'
import FileTree from '../FileTree.vue'

const emit = defineEmits<{ goSettings: []; built: [item: HistoryItem] }>()

type Source = Extract<ScanView, { kind: 'source' }>
const src = ref<Source | null>(null)
const settings = ref<Settings | null>(null)
const targets = ref<Target[]>([])
const scanning = ref(false)
const error = ref('')
const open = ref(new Set<string>())

const title = ref('')
const recipient = ref('')
const watermark = ref('')
const usePassword = ref(false)
const password = ref('')
const useExpiry = ref(false)
const expiry = ref('')
const target = ref('windows')

const progress = ref<BuildProgress | null>(null)
const building = ref(false)
const done = ref<HistoryItem | null>(null)
const started = ref(0)

const q = new URLSearchParams(location.search)

onMounted(async () => {
  settings.value = await api.settings()
  watermark.value = settings.value.watermark
  targets.value = await api.targets()
  const native = navigator.userAgent.includes('Windows') ? 'windows' : navigator.userAgent.includes('Mac') ? 'macos' : 'linux'
  const avail = targets.value.filter((t) => t.available)
  target.value = (avail.find((t) => t.id === native) ?? avail[0] ?? targets.value[0])?.id ?? 'windows'
  if (!inTauri && q.get('stage')) {
    await load('demo')
    recipient.value = '华东设计院 · 王工'
    if (q.get('stage') === 'progress') build()
  }
})

async function load(path: string) {
  error.value = ''
  done.value = null
  scanning.value = true
  try {
    const s = await api.scan(path)
    if (s.kind === 'package') {
      error.value = '这是一个交付包。要查看它，请使用左侧「打开交付包」。'
      return
    }
    src.value = s
    title.value = s.name
    open.value = new Set(s.entries.filter((e) => e.dir && !e.path.includes('/')).slice(0, 1).map((e) => e.path))
  } catch (e) {
    error.value = String(e).replace(/^Error: /, '')
  } finally {
    scanning.value = false
  }
}
defineExpose({ load })

async function pick() {
  const p = await api.pickSource(true)
  if (p) await load(p)
}

const tree = computed(() => (src.value ? buildTree(src.value.entries.map((e) => ({ ...e, mtime: 0 }))) : null))
function toggle(p: string) {
  const s = new Set(open.value)
  s.has(p) ? s.delete(p) : s.add(p)
  open.value = s
}

const pct = computed(() => (progress.value && progress.value.total ? Math.min(100, (progress.value.done / progress.value.total) * 100) : 0))
const eta = computed(() => {
  const p = progress.value
  if (!p || !p.done || !started.value) return ''
  const el = (Date.now() - started.value) / 1000
  const left = (el / p.done) * (p.total - p.done)
  return left > 1 ? `剩余约 ${left < 60 ? Math.ceil(left) + ' 秒' : Math.ceil(left / 60) + ' 分钟'}` : ''
})
const canBuild = computed(() => !!src.value && !!settings.value?.issuerPub && !building.value && (!usePassword.value || password.value.length >= 4) && (!useExpiry.value || !!expiry.value) && !!targets.value.find((t) => t.id === target.value)?.available)

async function build() {
  if (!src.value) return
  building.value = true
  error.value = ''
  done.value = null
  progress.value = { stage: 'scan', done: 0, total: src.value.total, current: '' }
  started.value = Date.now()
  try {
    const r = await api.build(
      {
        source: src.value.path,
        title: title.value,
        recipient: recipient.value,
        watermark: watermark.value,
        password: usePassword.value ? password.value : null,
        viewUntil: useExpiry.value && expiry.value ? Math.floor(new Date(expiry.value + 'T23:59:59').getTime() / 1000) : null,
        target: target.value,
      },
      (p) => (progress.value = p),
    )
    if (r) done.value = r
  } catch (e) {
    const msg = String(e).replace(/^Error: /, '')
    error.value = msg === '已取消' ? '' : msg
  } finally {
    building.value = false
    progress.value = null
  }
}
</script>

<template>
<div>
  <div v-if="settings && !settings.issuerPub" class="note warn" style="margin-bottom: 16px">
    ⚠ 还没有配置授权工具公钥，生成的交付包需要它才能在之后签发导出授权。
    <a class="link" @click="emit('goSettings')">去设置</a>
  </div>

  <template v-if="!src">
    <h1>制作交付包</h1>
    <p class="muted lead">把整个交付目录拖进来，生成一个只读、带水印、需要授权才能导出的可执行文件。</p>
    <div class="drop" role="button" tabindex="0" @click="pick" @keydown.enter="pick">
      <div>
        <div class="big">⇩</div>
        <h2>{{ scanning ? '正在扫描…' : '把交付目录拖到这里' }}</h2>
        <p class="muted">也可以 <a class="link">选择文件夹…</a></p>
        <div class="row tags"><span class="pill">PDF</span><span class="pill">Word</span><span class="pill">Excel</span><span class="pill">PPT</span><span class="pill">图片</span><span class="pill">音视频</span><span class="pill">代码</span></div>
      </div>
    </div>
    <div v-if="error" class="note danger" style="margin-top: 12px">⚠ {{ error }}</div>
    <div class="cards">
      <div class="card"><h3>只读查看</h3><div class="muted">接收方双击就能浏览全部目录和文件，不需要授权码。</div></div>
      <div class="card"><h3>全程水印</h3><div class="muted">每一页都叠加接收方名称、设备码和打开时间。</div></div>
      <div class="card"><h3>导出需授权</h3><div class="muted">完整导出必须取得针对这台设备签发的授权码。</div></div>
    </div>
  </template>

  <template v-else>
    <div class="row head">
      <div class="grow">
        <h1 class="title">{{ src.name }}</h1>
        <div class="muted path" :title="src.path">{{ src.path }} · {{ src.files }} 个文件 · {{ humanSize(src.total) }}</div>
      </div>
      <button class="btn" :disabled="building" @click="src = null; done = null">重新选择</button>
      <button class="btn primary" :disabled="!canBuild" @click="build">生成交付包</button>
    </div>

    <div v-if="done" class="note ok-note" style="margin-bottom: 16px">
      ✓ 已生成「{{ done.title }}」· {{ humanSize(done.outputBytes) }}
      <span class="sp" />
      <a class="link" @click="api.reveal(done.output)">在文件夹中显示</a>
    </div>
    <div v-if="error" class="note danger" style="margin-bottom: 16px">⚠ {{ error }}</div>

    <div v-if="progress" class="card prog-card">
      <div class="row"><b>正在生成 · {{ targets.find((t) => t.id === target)?.label }}</b><span class="sp" /><span class="muted">{{ humanSize(progress.done) }} / {{ humanSize(progress.total) }} {{ eta && '· ' + eta }}</span></div>
      <div class="prog"><i :style="{ width: pct + '%' }" /></div>
      <div class="row">
        <span class="muted cur">{{ progress.stage === 'finish' ? '正在写入目录清单…' : progress.current }}</span>
        <span class="sp" />
        <button class="btn sm" @click="api.cancelBuild()">取消</button>
      </div>
    </div>

    <div class="split">
      <div class="card">
        <div class="row" style="margin-bottom: 8px"><h3>内容</h3><span class="sp" /><span class="muted small">{{ src.dirs }} 个目录</span></div>
        <div class="tree" role="tree">
          <FileTree v-for="c in tree!.children" :key="c.path" :node="c" :depth="0" :selected="-1" :open="open" @select="() => {}" @toggle="toggle" />
        </div>
        <div v-if="src.exportOnly" class="note info" style="margin-top: 12px">ⓘ {{ src.exportOnly }} 个文件无法在应用内预览（如 dwg、psd、zip），它们只能在授权导出后使用。</div>
        <div v-if="src.excluded.length" class="note warn" style="margin-top: 8px" :title="src.excluded.join('\n')">已排除 {{ src.excluded.length }} 项：{{ src.excluded.slice(0, 4).join('、') }}{{ src.excluded.length > 4 ? ' 等' : '' }}（可在设置中修改）</div>
        <div v-if="src.skipped.length" class="note warn" style="margin-top: 8px" :title="src.skipped.join('\n')">已跳过 {{ src.skipped.length }} 个快捷方式或文件名不安全的条目。</div>
      </div>

      <div class="card form">
        <h3>设置</h3>
        <label class="f"><span>交付包名称</span><input v-model="title" class="input" maxlength="80" /></label>
        <label class="f"><span>接收方</span><input v-model="recipient" class="input" placeholder="例如：华东设计院 · 王工" maxlength="80" /></label>
        <label class="f"><span>水印文字</span><input v-model="watermark" class="input" /><small class="muted">可用 {recipient} 接收方、{device} 设备码、{time} 打开时间</small></label>
        <div class="f">
          <span>目标平台</span>
          <div class="seg">
            <button v-for="t in targets" :key="t.id" :class="{ on: target === t.id }" :disabled="!t.available" :title="t.available ? '' : '缺少该平台的查看器模板'" @click="target = t.id">{{ t.label }}</button>
            <button disabled title="macOS 交付包将在下一阶段（M4）支持">macOS</button>
          </div>
        </div>
        <div class="toggle">
          <div><b>查看密码</b><div class="muted small">打开交付包前需输入密码（至少 4 位）</div></div>
          <button class="sw" :class="{ on: usePassword }" role="switch" :aria-checked="usePassword" @click="usePassword = !usePassword" />
        </div>
        <input v-if="usePassword" v-model="password" class="input" type="password" autocomplete="new-password" placeholder="查看密码" />
        <div class="toggle">
          <div><b>查看有效期</b><div class="muted small">到期后无法打开</div></div>
          <button class="sw" :class="{ on: useExpiry }" role="switch" :aria-checked="useExpiry" @click="useExpiry = !useExpiry" />
        </div>
        <input v-if="useExpiry" v-model="expiry" class="input" type="date" />
        <div class="note warn">⚠ 未配置代码签名。接收方首次打开需点「更多信息 → 仍要运行」。</div>
      </div>
    </div>
  </template>
</div>
</template>

<style scoped>
h1 { font-size: 24px; }
.lead { margin: 4px 0 20px; }
.drop { border: 2px dashed var(--line-strong); border-radius: 16px; background: var(--surface); min-height: 320px; display: grid; place-items: center; text-align: center; padding: 32px; cursor: pointer; }
.drop:hover, .drop:focus-visible { border-color: var(--accent); outline: none; }
.big { font-size: 48px; line-height: 1; color: var(--accent); }
.drop h2 { font-size: 22px; margin: 16px 0 6px; }
.tags { justify-content: center; margin-top: 12px; }
.link { color: var(--accent); font-weight: 600; cursor: pointer; }
.cards { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; margin-top: 20px; }
.card h3 { font-size: 15px; margin-bottom: 4px; }
.head { margin-bottom: 16px; flex-wrap: nowrap; }
.grow { flex: 1; min-width: 0; }
.title { font-size: 22px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.split { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr); gap: 16px; align-items: start; }
.tree { max-height: 420px; overflow: auto; }
.small { font-size: 12px; }
.form { display: grid; gap: 12px; }
.f { display: grid; gap: 4px; }
.f > span { font-size: 13px; color: var(--text-2); font-weight: 600; }
.seg { display: inline-flex; border: 1px solid var(--line-strong); border-radius: 8px; overflow: hidden; width: fit-content; }
.seg button { border: 0; background: transparent; padding: 6px 12px; font-size: 13px; cursor: pointer; }
.seg button.on { background: var(--accent); color: var(--on-accent); }
.seg button:disabled { opacity: .45; cursor: not-allowed; }
.toggle { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
.sw { width: 36px; height: 20px; border-radius: 999px; background: var(--line-strong); position: relative; flex: none; border: 0; cursor: pointer; padding: 0; }
.sw::after { content: ""; position: absolute; top: 2px; left: 2px; width: 16px; height: 16px; border-radius: 50%; background: var(--surface); transition: left .15s; }
.sw.on { background: var(--accent); }
.sw.on::after { left: 18px; }
.prog-card { margin-bottom: 16px; display: grid; gap: 10px; }
.prog { height: 8px; background: var(--inset); border-radius: 999px; overflow: hidden; }
.prog i { display: block; height: 100%; background: var(--accent); transition: width .2s; }
.cur { font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; flex: 1; }
.ok-note { background: var(--ok-bg); color: var(--ok); align-items: center; }
@media (max-width: 900px) { .split, .cards { grid-template-columns: minmax(0, 1fr); } .head { flex-wrap: wrap; } }
</style>
