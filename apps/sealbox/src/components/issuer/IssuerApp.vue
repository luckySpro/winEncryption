<script setup lang="ts">
import UpdateStatus from '../UpdateStatus.vue'
import LangSwitch from '../LangSwitch.vue'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { api, inTauri, type AppInfo, type Issued, type IssuedItem, type IssuerStatus, type RequestInfo } from '../../lib/api'
import { fmtTime } from '../../lib/format'
import { theme, toggleTheme } from '../../lib/theme'
import { t, tErr } from '../../lib/i18n'

defineProps<{ info: AppInfo }>()

type Tab = 'issue' | 'log' | 'key'
const q = new URLSearchParams(location.search)
const tab = ref<Tab>((!inTauri && (q.get('tab') as Tab)) || 'issue')
const st = ref<IssuerStatus | null>(null)
const error = ref('')
const busy = ref(false)

// 设置 / 解锁
const pass = ref('')
const pass2 = ref('')

// 签发
const code = ref('')
const reqInfo = ref<RequestInfo | null>(null)
const reqError = ref('')
const days = ref(7)
const note = ref('')
const issued = ref<Issued | null>(null)
const copied = ref(false)

const log = ref<IssuedItem[]>([])
const msg = ref('')
let timer = 0

async function refresh() {
  st.value = await api.issuer.status()
  // 「签发授权」页也显示最近签发，所以始终读取记录。
  log.value = await api.issuer.log().catch(() => [])
}
onMounted(async () => {
  await refresh()
  timer = window.setInterval(async () => (st.value = await api.issuer.status()), 30_000)
  if (!inTauri && q.get('filled')) {
    code.value = 'SBX1-NVTQK-2QM9W-XDH4T-ZPL8C-JN2RV-E6YB3-KAQ7M-F0TUS-AVR3Q-LMZ4D-HXW2P-C7NKE-B5YTG-QJ3MS-RV6LZ-UA2XP-F9KDT-W4NHE-C8QJM-ZR5VB-LT3YA-PX6KG'
    await parse()
    note.value = '二期验收后正式移交'
    await doIssue()
  }
})
onUnmounted(() => clearInterval(timer))

async function run(fn: () => Promise<void>) {
  busy.value = true
  error.value = ''
  try {
    await fn()
  } catch (e) {
    error.value = tErr(e)
  } finally {
    busy.value = false
  }
}

const setup = (imp: boolean) =>
  run(async () => {
    if (pass.value.length < 8) throw new Error(t('保护口令至少 8 位'))
    if (pass.value !== pass2.value) throw new Error(t('两次输入的口令不一致'))
    const r = await api.issuer.setup(pass.value, imp)
    if (r) {
      st.value = r
      pass.value = pass2.value = ''
    }
  })
const unlock = () =>
  run(async () => {
    st.value = await api.issuer.unlock(pass.value)
    log.value = await api.issuer.log().catch(() => log.value)
    pass.value = ''
  })
const lock = () => run(async () => void (st.value = await api.issuer.lock()))

async function parse() {
  reqError.value = ''
  reqInfo.value = null
  issued.value = null
  if (!code.value.trim()) return
  try {
    reqInfo.value = await api.issuer.parseRequest(code.value)
  } catch (e) {
    reqError.value = tErr(e)
  }
}
const doIssue = () =>
  run(async () => {
    issued.value = await api.issuer.issue(code.value, days.value, note.value)
    st.value = await api.issuer.status()
    log.value = await api.issuer.log().catch(() => log.value)
  })
async function copy(s: string) {
  await navigator.clipboard.writeText(s)
  copied.value = true
  setTimeout(() => (copied.value = false), 2000)
}
async function goLog() {
  tab.value = 'log'
  log.value = await api.issuer.log()
}
const lockMin = computed(() => Math.ceil((st.value?.lockIn ?? 0) / 60))
const DAYS = [
  [1, '1 天'],
  [7, '7 天'],
  [30, '30 天'],
  [0, '不过期'],
] as const
</script>

<template>
  <div class="app">
    <header class="top">
      <div class="brand"><img src="/logo.png" alt="" class="logo" />{{ t('云图SealBox 授权工具') }}</div>
      <span class="sp" />
      <template v-if="st?.unlocked">
        <span class="pill warn">{{ t('签发密钥已解锁 · {n} 分钟后自动锁定', { n: lockMin }) }}</span>
        <button class="btn sm" @click="lock">{{ t('立即锁定') }}</button>
      </template>
      <span v-else-if="st?.configured" class="pill">{{ t('已锁定') }}</span>
      <LangSwitch />
      <button class="btn sm ghost" @click="toggleTheme">{{ theme === 'dark' ? '☀' : '☾' }}</button>
    </header>

    <div v-if="st && !st.configured" class="center">
      <div class="card gate">
        <h2>{{ t('设置授权密钥') }}</h2>
        <p class="muted">{{ t('授权密钥用来为接收方签发导出授权。制作端里填写的「授权工具公钥」必须与这里一致。私钥会用你设置的口令加密保存在本机。') }}</p>
        <input v-model="pass" class="input" type="password" :placeholder="t('保护口令（至少 8 位）')" autocomplete="new-password" />
        <input v-model="pass2" class="input" type="password" :placeholder="t('再次输入口令')" autocomplete="new-password" @keydown.enter="setup(false)" />
        <div v-if="error" class="note danger">⚠ {{ error }}</div>
        <div class="row end">
          <button class="btn" :disabled="busy" @click="setup(true)">{{ t('导入私钥文件…') }}</button>
          <button class="btn primary" :disabled="busy" @click="setup(false)">{{ t('新建授权密钥') }}</button>
        </div>
        <p class="muted small">{{ t('如果之前在制作端点过「生成新的授权密钥」，请选择「导入私钥文件」，导入后可删除那个文件。') }}</p>
      </div>
    </div>

    <div v-else-if="st && !st.unlocked" class="center">
      <form class="card gate" @submit.prevent="unlock">
        <h2>{{ t('解锁授权密钥') }}</h2>
        <p class="muted">{{ t('输入保护口令。解锁后 15 分钟无操作会自动锁定。') }}</p>
        <input v-model="pass" class="input" type="password" :placeholder="t('保护口令')" autocomplete="current-password" />
        <div v-if="error" class="note danger">⚠ {{ error }}</div>
        <div class="row end"><button class="btn primary" :disabled="busy || !pass">{{ busy ? t('正在解锁…') : t('解锁') }}</button></div>
      </form>
    </div>

    <div v-else-if="st" class="body">
      <nav class="nav">
        <a :class="{ on: tab === 'issue' }" @click="tab = 'issue'">{{ t('✎ 签发授权') }}</a>
        <a :class="{ on: tab === 'log' }" @click="goLog">{{ t('☰ 签发记录') }}</a>
        <a :class="{ on: tab === 'key' }" @click="tab = 'key'">{{ t('🔑 密钥与备份') }}</a>
        <div class="foot">v{{ info.version }} · M&amp;J Group</div>
      </nav>
      <main class="main">
        <template v-if="tab === 'issue'">
          <h1>{{ t('签发导出授权') }}</h1>
          <div class="split">
            <div class="card form">
              <label class="f"><span>{{ t('接收方的申请码') }}</span><textarea v-model="code" class="input code" rows="4" spellcheck="false" placeholder="SBX1-…" @input="parse" /></label>
              <div v-if="reqError" class="note danger">⚠ {{ reqError }}</div>
              <div v-else-if="reqInfo" class="note ok">{{ t('✓ 申请码有效 · 交付包 {pkg} · 设备 {dev} · {time} 申请', { pkg: reqInfo.packageId.slice(0, 8), dev: reqInfo.device, time: fmtTime(reqInfo.time) }) }}</div>
              <div class="f">
                <span>{{ t('有效期') }}</span>
                <div class="seg"><button v-for="[d, l] in DAYS" :key="d" :class="{ on: days === d }" @click="days = d">{{ t(l) }}</button></div>
              </div>
              <label class="f"><span>{{ t('备注') }}</span><input v-model="note" class="input" :placeholder="t('例如：二期验收后正式移交')" maxlength="120" /></label>
              <div v-if="error" class="note danger">⚠ {{ error }}</div>
              <div class="row end"><button class="btn primary" :disabled="!reqInfo || busy" @click="doIssue">{{ t('生成授权码') }}</button></div>
            </div>
            <div class="card">
              <h3>{{ t('授权码') }}</h3>
              <template v-if="issued">
                <p class="muted small">{{ issued.expires ? t('只能在设备 {dev} 上使用，{time} 过期。', { dev: issued.device, time: fmtTime(issued.expires) }) : t('只能在设备 {dev} 上使用，不过期。', { dev: issued.device }) }}</p>
                <div class="code-box">{{ issued.license }}</div>
                <div class="row" style="margin-top: 10px"><button class="btn sm" @click="copy(issued.license)">{{ copied ? t('✓ 已复制') : t('复制授权码') }}</button></div>
              </template>
              <p v-else class="muted small">{{ t('粘贴申请码并生成后，授权码显示在这里，复制发给接收方即可。') }}</p>
              <div class="sect">{{ t('最近签发') }}</div>
              <div class="tbl">
                <table>
                  <tr><th>{{ t('时间') }}</th><th>{{ t('设备') }}</th><th>{{ t('有效期') }}</th><th>{{ t('备注') }}</th></tr>
                  <tr v-for="i in log.slice(0, 5)" :key="i.time + i.device"><td>{{ fmtTime(i.time) }}</td><td>{{ i.device }}</td><td>{{ i.expires ? fmtTime(i.expires) : t('不过期') }}</td><td class="nt">{{ i.note }}</td></tr>
                </table>
              </div>
            </div>
          </div>
        </template>

        <template v-else-if="tab === 'log'">
          <div class="row"><h1>{{ t('签发记录') }}</h1><span class="sp" /><button class="btn sm" @click="api.issuer.exportLog()">{{ t('导出 CSV…') }}</button></div>
          <div v-if="!log.length" class="card muted">{{ t('还没有签发记录。') }}</div>
          <div v-else class="card tbl">
            <table>
              <tr><th>{{ t('时间') }}</th><th>{{ t('交付包') }}</th><th>{{ t('设备') }}</th><th>{{ t('过期') }}</th><th>{{ t('备注') }}</th><th /></tr>
              <tr v-for="i in log" :key="i.time + i.device">
                <td>{{ fmtTime(i.time) }}</td><td><code>{{ i.packageId.slice(0, 8) }}</code></td><td>{{ i.device }}</td>
                <td>{{ i.expires ? fmtTime(i.expires) : t('不过期') }}</td><td class="nt">{{ i.note }}</td>
                <td><a v-if="i.license" class="link" @click="copy(i.license)">{{ t('复制授权码') }}</a></td>
              </tr>
            </table>
          </div>
        </template>

        <template v-else>
          <h1>{{ t('密钥与备份') }}</h1>
          <div class="grid">
            <section class="card form">
              <h3>{{ t('授权工具公钥') }}</h3>
              <p class="muted small">{{ t('复制到制作端「设置 → 授权工具公钥」。用这把公钥制作的交付包，才能由本工具签发导出授权。') }}</p>
              <div class="code-box">{{ st.publicKey }}</div>
              <div><button class="btn sm" @click="copy(st.publicKey)">{{ copied ? t('✓ 已复制') : t('复制公钥') }}</button></div>
            </section>
            <section class="card form">
              <h3>{{ t('备份') }}</h3>
              <p class="muted small">{{ t('备份文件仍由口令加密。请离线保存一份：电脑损坏或重装后，没有备份就无法再为已发出的交付包签发授权。') }}</p>
              <div class="row"><button class="btn sm" @click="run(async () => { const p = await api.issuer.backup(); msg = p ? t('已备份到 ') + p : '' })">{{ t('备份授权密钥…') }}</button><span v-if="msg" class="muted small">{{ msg }}</span></div>
              <p class="muted small">{{ t('创建于 {time}', { time: fmtTime(st.created) }) }}</p>
            </section>
            <section class="card form">
              <h3>{{ t('版本与更新') }}</h3>
              <UpdateStatus />
            </section>
          </div>
        </template>
      </main>
    </div>
</div>
</template>

<style scoped>
.app { display: grid; grid-template-rows: 48px minmax(0, 1fr); height: 100vh; }
.top { display: flex; align-items: center; gap: 10px; padding: 0 12px 0 16px; background: var(--surface); border-bottom: 1px solid var(--line); }
.brand { display: flex; align-items: center; gap: 8px; font-weight: 700; white-space: nowrap; }
.logo { width: 24px; height: 24px; }
.gate { width: min(460px, 100%); display: grid; gap: 12px; text-align: left; padding: 24px; }
.gate h2 { font-size: 20px; }
.gate p { margin: 0; }
.end { justify-content: flex-end; }
.small { font-size: 12px; }
.body { display: grid; grid-template-columns: 200px minmax(0, 1fr); min-height: 0; }
.nav { background: var(--inset); border-right: 1px solid var(--line); padding: 12px 8px; display: flex; flex-direction: column; gap: 2px; }
.nav a { padding: 8px 12px; border-radius: 8px; color: var(--text-2); cursor: pointer; }
.nav a:hover { background: var(--surface); }
.nav a.on { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.nav .foot { margin-top: auto; font-size: 12px; color: var(--text-3); padding: 8px 12px; }
.main { padding: 24px; overflow: auto; min-width: 0; }
h1 { font-size: 22px; margin-bottom: 16px; }
h3 { font-size: 15px; margin-bottom: 4px; }
.split { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; align-items: start; }
.grid { display: grid; gap: 16px; max-width: 760px; }
.form { display: grid; gap: 12px; }
.f { display: grid; gap: 4px; }
.f > span { font-size: 13px; color: var(--text-2); font-weight: 600; }
.code { font-family: ui-monospace, Consolas, monospace; font-size: 12.5px; resize: none; }
.code-box { font-family: ui-monospace, Consolas, monospace; font-size: 12.5px; background: var(--inset); border: 1px solid var(--line); border-radius: 8px; padding: 10px 12px; overflow-wrap: anywhere; line-height: 1.7; -webkit-user-select: all; user-select: all; }
.note.ok { background: var(--ok-bg); color: var(--ok); }
.seg { display: inline-flex; border: 1px solid var(--line-strong); border-radius: 8px; overflow: hidden; width: fit-content; }
.seg button { border: 0; background: transparent; padding: 6px 12px; font-size: 13px; cursor: pointer; }
.seg button.on { background: var(--accent); color: var(--on-accent); }
.sect { font-size: 12px; color: var(--text-3); font-weight: 600; margin: 18px 0 6px; }
.tbl { overflow: auto; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; padding: 8px; border-bottom: 1px solid var(--line); white-space: nowrap; }
th { color: var(--text-3); font-weight: 600; font-size: 12px; }
.nt { max-width: 220px; overflow: hidden; text-overflow: ellipsis; }
.link { color: var(--accent); cursor: pointer; font-weight: 600; }
@media (max-width: 900px) { .split { grid-template-columns: minmax(0, 1fr); } }
@media (max-width: 760px) { .body { grid-template-columns: minmax(0, 1fr); } .nav { display: none; } }
</style>
