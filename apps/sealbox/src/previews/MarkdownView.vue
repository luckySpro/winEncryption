<script setup lang="ts">
import { onMounted, ref } from 'vue'
import MarkdownIt from 'markdown-it'
import DOMPurify from 'dompurify'
import { loadText } from '../lib/text'
import { t, tErr } from '../lib/i18n'

const props = defineProps<{ idx: number; name: string; size: number }>()
const html = ref('')
const raw = ref('')
const showRaw = ref(false)
const error = ref('')

// 不允许原始 HTML；渲染结果再经 DOMPurify 清洗，外部图片不加载。
const md = new MarkdownIt({ html: false, linkify: true, typographer: false })

onMounted(async () => {
  try {
    const { text } = await loadText(props.idx, props.size)
    raw.value = text
    html.value = DOMPurify.sanitize(md.render(text), { FORBID_TAGS: ['img', 'style', 'iframe', 'form'], FORBID_ATTR: ['style'] })
  } catch (e) {
    error.value = tErr(e)
  }
})
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <button class="btn sm ghost" @click="showRaw = !showRaw">{{ showRaw ? t('渲染视图') : t('原文') }}</button>
  </div>
  <div v-if="error" class="pv center"><div class="note warn">⚠ {{ error }}</div></div>
  <div v-else class="pv">
    <pre v-if="showRaw" class="raw">{{ raw }}</pre>
    <article v-else class="md" v-html="html" />
  </div>
</template>

<style scoped>
.md { max-width: 820px; margin: 0 auto; padding: 32px 40px 64px; line-height: 1.8; overflow-wrap: anywhere; }
.md :deep(h1), .md :deep(h2), .md :deep(h3) { font-family: "Noto Serif SC", "Songti SC", serif; margin: 1.4em 0 .6em; }
.md :deep(h1) { font-size: 26px; border-bottom: 1px solid var(--line); padding-bottom: .3em; }
.md :deep(h2) { font-size: 20px; }
.md :deep(code) { background: var(--inset); padding: 1px 5px; border-radius: 4px; font-size: .9em; }
.md :deep(pre) { background: var(--inset); padding: 12px 16px; border-radius: 8px; overflow: auto; }
.md :deep(pre code) { background: none; padding: 0; }
.md :deep(table) { border-collapse: collapse; margin: 12px 0; }
.md :deep(th), .md :deep(td) { border: 1px solid var(--line); padding: 6px 10px; }
.md :deep(th) { background: var(--inset); }
.md :deep(blockquote) { margin: 0; padding: 4px 16px; border-left: 4px solid var(--accent); color: var(--text-2); background: var(--accent-soft); }
.md :deep(a) { color: var(--accent); cursor: default; }
.raw { margin: 0; padding: 24px; font: 13px/1.6 ui-monospace, Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere; }
</style>
