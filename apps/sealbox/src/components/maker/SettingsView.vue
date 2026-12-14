<script setup lang="ts">
import UpdateStatus from '../UpdateStatus.vue'
import { onMounted, ref } from 'vue'
import { api, type Settings } from '../../lib/api'
import { t, tErr } from '../../lib/i18n'

const DEFAULT_EXCLUDES = ['.git', '.svn', '.hg', 'node_modules', '.DS_Store', 'Thumbs.db', 'desktop.ini', '__MACOSX']
const s = ref<Settings | null>(null)
const excludes = ref('')
const msg = ref('')
const error = ref('')

onMounted(async () => {
  s.value = await api.settings()
  excludes.value = s.value.excludes.join('\n')
})

async function save() {
  if (!s.value) return
  error.value = msg.value = ''
  try {
    s.value = await api.saveSettings({ ...s.value, excludes: excludes.value.split('\n') })
    excludes.value = s.value.excludes.join('\n')
    msg.value = t('已保存')
  } catch (e) {
    error.value = tErr(e)
  }
}
async function generate() {
  error.value = msg.value = ''
  try {
    const r = await api.generateIssuer()
    if (r) {
      s.value = r
      msg.value = t('已生成授权密钥：私钥已保存到你选择的位置，公钥已填入。')
    }
  } catch (e) {
    error.value = tErr(e)
  }
}
</script>

<template>
  <h1>{{ t('设置') }}</h1>
  <p class="muted lead">{{ t('设置保存在本机，对之后生成的交付包生效。') }}</p>
  <div v-if="s" class="grid">
    <section class="card form">
      <h3>{{ t('授权工具公钥') }}</h3>
      <p class="muted small">{{ t('交付包用它加密「仅导出」文件，之后由持有对应私钥的授权工具签发导出授权。制作端不保存任何私钥。') }}</p>
      <textarea v-model="s.issuerPub" class="input code" rows="2" spellcheck="false" :placeholder="t('从授权工具复制 64 位公钥粘贴到这里')" />
      <div class="row">
        <button class="btn sm" @click="generate">{{ t('生成新的授权密钥…') }}</button>
        <span class="muted small">{{ t('私钥另存为文件，请离线备份并导入授权工具；丢失后已发出的交付包将无法再签发导出授权。') }}</span>
      </div>
    </section>
    <section class="card form">
      <h3>{{ t('默认水印') }}</h3>
      <input v-model="s.watermark" class="input" />
      <small class="muted">{{ t('可用 {recipient} 接收方、{device} 设备码、{time} 打开时间') }}</small>
    </section>
    <section class="card form">
      <h3>{{ t('排除的文件和目录') }}</h3>
      <p class="muted small">{{ t('按名称匹配，不区分大小写，每行一个。') }}</p>
      <textarea v-model="excludes" class="input code" rows="6" spellcheck="false" />
      <div><button class="btn sm ghost" @click="excludes = DEFAULT_EXCLUDES.join('\n')">{{ t('恢复默认') }}</button></div>
    </section>
    <section class="card form">
      <h3>{{ t('版本与更新') }}</h3>
      <UpdateStatus />
    </section>
    <div class="row">
      <button class="btn primary" @click="save">{{ t('保存设置') }}</button>
      <span v-if="msg" class="ok">✓ {{ msg }}</span>
      <span v-if="error" class="err">⚠ {{ error }}</span>
    </div>
  </div>
</template>

<style scoped>
h1 { font-size: 24px; }
.lead { margin: 4px 0 20px; }
.grid { display: grid; gap: 16px; max-width: 760px; }
.form { display: grid; gap: 10px; }
h3 { font-size: 15px; }
.small { font-size: 12px; margin: 0; }
.code { font-family: ui-monospace, Consolas, monospace; font-size: 13px; resize: vertical; }
.ok { color: var(--ok); }
.err { color: var(--danger); }
</style>
