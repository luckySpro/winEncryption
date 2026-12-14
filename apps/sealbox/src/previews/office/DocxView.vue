<script setup lang="ts">
// Word 文档：docx-preview 在页面内按分页样式渲染（不执行宏、不加载外部资源）。
import { onMounted, ref } from 'vue'
import { loadWhole } from '../../lib/text'
import { t, tErr } from '../../lib/i18n'

const props = defineProps<{ idx: number; name: string; size: number }>()
const host = ref<HTMLElement | null>(null)
const styles = ref<HTMLElement | null>(null)
const error = ref('')
const loading = ref(true)
const zoom = ref(1)
const SYMBOLS: Record<string, string> = { '\uF0B7': '•', '\uF0A7': '▪', '\uF06E': '■', '\uF0D8': '➢', '\uF0FC': '✓', '\uF076': '❖', '\uF0A8': '□', '\uF071': '❑' }

onMounted(async () => {
  try {
    const buf = await loadWhole(props.idx, props.size)
    const { renderAsync } = await import('docx-preview')
    await renderAsync(buf, host.value!, styles.value!, {
      inWrapper: true,
      breakPages: true,
      ignoreLastRenderedPageBreak: true,
      renderHeaders: true,
      renderFooters: true,
      renderFootnotes: true,
      renderEndnotes: true,
      renderComments: false,
      useBase64URL: false,
      experimental: false,
    })
    // Word 项目符号常用 Symbol/Wingdings 字体的私用区字符，系统里没有这些字体时显示为空白，换成通用字符。
    for (const st of styles.value!.querySelectorAll('style')) st.textContent = (st.textContent ?? '').replace(/[\uF000-\uF0FF]/g, (c) => SYMBOLS[c] ?? '•')
  } catch (e) {
    error.value = t('无法解析此文档：') + tErr(e)
  } finally {
    loading.value = false
  }
})
const step = (d: number) => (zoom.value = Math.min(2, Math.max(0.5, +(zoom.value + d).toFixed(2))))
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <button class="btn sm ghost" :aria-label="t('缩小')" @click="step(-0.1)">−</button>
    <span class="muted">{{ Math.round(zoom * 100) }}%</span>
    <button class="btn sm ghost" :aria-label="t('放大')" @click="step(0.1)">{{ t('＋') }}</button>
  </div>
  <div class="pv docx">
    <div v-if="error" class="center muted">{{ error }}</div>
    <div v-else-if="loading" class="center muted">{{ t('正在解析文档…') }}</div>
    <div ref="styles" hidden />
    <div ref="host" class="pages" :style="{ zoom }" />
  </div>
</template>

<style scoped>
.docx { overflow: auto; background: var(--inset); }
.pages :deep(.docx-wrapper) { background: transparent; padding: 24px 16px; }
.pages :deep(.docx-wrapper > section.docx) { box-shadow: 0 2px 12px rgba(0, 0, 0, .15); margin-bottom: 24px; color: #1d1b1c; }
.pages :deep(a) { pointer-events: none; }
</style>
