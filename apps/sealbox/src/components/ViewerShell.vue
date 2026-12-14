<script setup lang="ts">
import LangSwitch from './LangSwitch.vue'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { AppInfo, PackageView } from '../lib/api'
import { buildTree, type Node } from '../lib/tree'
import { fmtTime, humanSize, kindOf, KIND_LABEL } from '../lib/format'
import { theme, toggleTheme } from '../lib/theme'
import Brand from './Brand.vue'
import FileTree from './FileTree.vue'
import Watermark from './Watermark.vue'
import PreviewHost from '../previews/PreviewHost.vue'
import ExportDialog from './ExportDialog.vue'
import { t } from '../lib/i18n'

const props = defineProps<{ pkg: PackageView; info: AppInfo; canClose: boolean }>()
const emit = defineEmits<{ close: [] }>()

const tree = computed(() => buildTree(props.pkg.entries))
const open = ref(new Set<string>(tree.value.children.filter((c) => c.dir).slice(0, 1).map((c) => c.path)))
const selected = ref(-1)
const query = ref('')
const showSide = ref(true)
const showExport = ref(!!new URLSearchParams(location.search).get('export'))
const now = ref(new Date())
let timer = 0

const entry = computed(() => (selected.value >= 0 ? props.pkg.entries[selected.value] : null))

function firstFile(n: Node): Node | null {
  for (const c of n.children) {
    if (!c.dir && !c.entry?.exportOnly) return c
    if (c.dir) {
      const f = firstFile(c)
      if (f) return f
    }
  }
  return null
}

onMounted(() => {
  const f = firstFile(tree.value)
  if (f) select(f)
  timer = window.setInterval(() => (now.value = new Date()), 60_000)
})
onUnmounted(() => clearInterval(timer))

function select(n: Node) {
  selected.value = n.idx
  const parts = n.path.split('/')
  for (let i = 1; i < parts.length; i++) open.value.add(parts.slice(0, i).join('/'))
  if (matchMedia('(max-width: 760px)').matches) showSide.value = false
}
function toggle(p: string) {
  const s = new Set(open.value)
  s.has(p) ? s.delete(p) : s.add(p)
  open.value = s
}

const results = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return []
  return props.pkg.entries
    .map((e, idx) => ({ e, idx }))
    .filter(({ e }) => !e.dir && e.path.toLowerCase().includes(q))
    .slice(0, 200)
})

const wmText = computed(() => {
  const p = (x: number) => String(x).padStart(2, '0')
  const d = now.value
  const time = `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
  return (props.pkg.watermark || '{recipient} · {device} · {time}')
    .replace('{recipient}', props.pkg.recipient || t('未署名接收方'))
    .replace('{device}', props.pkg.device || props.info.device)
    .replace('{time}', time)
})
const folder = computed(() => {
  const p = entry.value?.path ?? ''
  const i = p.lastIndexOf('/')
  return i < 0 ? t('根目录') : p.slice(0, i)
})
</script>

<template>
  <div class="shell">
    <header class="top">
      <button class="btn sm ghost narrow-only" :aria-label="t('目录')" @click="showSide = !showSide">☰</button>
      <Brand />
      <span class="pill hide-n" :title="pkg.title">{{ pkg.title }}</span>
      <span class="sp" />
      <span class="pill ok hide-n">{{ t('✓ 清单已校验') }}</span>
      <span class="pill info hide-n">{{ t('只读') }}</span>
      <LangSwitch />
      <button class="btn sm ghost" :title="theme === 'dark' ? t('浅色') : t('深色')" @click="toggleTheme">{{ theme === 'dark' ? '☀' : '☾' }}</button>
      <button v-if="canClose" class="btn sm ghost" @click="emit('close')">{{ t('关闭') }}</button>
      <button class="btn sm" :title="t('申请完整导出')" @click="showExport = true"><span class="hide-n">{{ t('申请完整导出') }}</span><span class="narrow-only">⇩ {{ t('导出') }}</span></button>
    </header>
    <div class="body" :class="{ 'side-open': showSide }">
      <aside class="side">
        <input v-model="query" class="input search" :placeholder="t('搜索 {n} 个文件', { n: pkg.fileCount })" />
        <div v-if="query" class="results">
          <div v-if="!results.length" class="muted empty">{{ t('没有匹配的文件') }}</div>
          <div
            v-for="r in results"
            :key="r.idx"
            class="res"
            :class="{ sel: r.idx === selected }"
            :title="r.e.path"
            @click="select({ name: '', path: r.e.path, idx: r.idx, dir: false, entry: r.e, children: [] })"
          >
            {{ r.e.path }}
          </div>
        </div>
        <div v-else role="tree">
          <FileTree v-for="c in tree.children" :key="c.path" :node="c" :depth="0" :selected="selected" :open="open" @select="select" @toggle="toggle" />
        </div>
      </aside>
      <section class="stage">
        <PreviewHost v-if="entry" :key="selected" :idx="selected" :entry="entry" />
        <div v-else class="center muted">{{ t('从左侧选择一个文件') }}</div>
        <Watermark :text="wmText" />
      </section>
      <aside class="details">
        <template v-if="entry">
          <div class="sect">{{ t('文件信息') }}</div>
          <dl class="kv">
            <dt>{{ t('名称') }}</dt><dd>{{ entry.path.split('/').pop() }}</dd>
            <dt>{{ t('类型') }}</dt><dd>{{ t(KIND_LABEL[kindOf(entry.path, entry.exportOnly)]) }}</dd>
            <dt>{{ t('大小') }}</dt><dd>{{ humanSize(entry.size) }}</dd>
            <dt>{{ t('修改') }}</dt><dd>{{ fmtTime(entry.mtime) }}</dd>
            <dt>{{ t('位置') }}</dt><dd>{{ folder }}</dd>
          </dl>
        </template>
        <div class="sect">{{ t('交付包') }}</div>
        <dl class="kv">
          <dt>{{ t('名称') }}</dt><dd>{{ pkg.title }}</dd>
          <dt>{{ t('接收方') }}</dt><dd>{{ pkg.recipient || '—' }}</dd>
          <dt>{{ t('内容') }}</dt><dd>{{ t('{n} 个文件', { n: pkg.fileCount }) }} · {{ humanSize(pkg.totalSize) }}</dd>
          <dt>{{ t('制作') }}</dt><dd>{{ fmtTime(pkg.created) }}</dd>
          <dt v-if="pkg.viewUntil">{{ t('有效期') }}</dt><dd v-if="pkg.viewUntil">{{ fmtTime(pkg.viewUntil) }}</dd>
          <dt>{{ t('本机') }}</dt><dd>{{ pkg.device || info.device }}</dd>
        </dl>
        <div class="note info" style="margin-top: 16px">{{ t('ⓘ 本交付包只读。如需完整导出，请点击「申请完整导出」并联系交付方。') }}</div>
      </aside>
    </div>
    <ExportDialog v-if="showExport" :pkg="pkg" @close="showExport = false" />
  </div>
</template>

<style scoped>
.shell { display: grid; grid-template-rows: 48px minmax(0, 1fr); height: 100vh; }
.top { display: flex; align-items: center; gap: 10px; padding: 0 12px 0 16px; background: var(--surface); border-bottom: 1px solid var(--line); min-width: 0; }
.body { display: grid; grid-template-columns: 260px minmax(0, 1fr) 240px; min-height: 0; }
.side, .details { background: var(--inset); padding: 12px; overflow: auto; min-width: 0; }
.side { border-right: 1px solid var(--line); }
.details { border-left: 1px solid var(--line); }
.search { padding: 6px 10px; margin-bottom: 8px; }
.res { padding: 5px 8px; border-radius: 6px; font-size: 13px; cursor: pointer; overflow-wrap: anywhere; }
.res:hover { background: var(--surface); }
.res.sel { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.empty { padding: 8px; font-size: 13px; }
.stage { position: relative; overflow: hidden; min-width: 0; display: flex; flex-direction: column; }
.sect { font-size: 12px; color: var(--text-3); font-weight: 600; margin: 4px 0 8px; letter-spacing: .5px; }
.sect + .kv + .sect, .kv + .sect { margin-top: 18px; }
.kv { display: grid; grid-template-columns: 56px minmax(0, 1fr); gap: 6px 8px; font-size: 13px; margin: 0; }
.kv dt { color: var(--text-3); }
.kv dd { margin: 0; overflow-wrap: anywhere; }
.narrow-only { display: none; }
@media (max-width: 1100px) { .body { grid-template-columns: 240px minmax(0, 1fr); } .details { display: none; } }
@media (max-width: 760px) {
  .narrow-only { display: inline-block; }
  .hide-n { display: none; }
  .body { grid-template-columns: minmax(0, 1fr); position: relative; }
  .side { display: none; }
  .side-open .side { display: block; position: absolute; inset: 0 20% 0 0; z-index: 30; box-shadow: 4px 0 24px rgba(0, 0, 0, .2); }
}
</style>
