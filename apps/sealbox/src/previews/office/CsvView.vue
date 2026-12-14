<script setup lang="ts">
import { onMounted, ref, shallowRef } from 'vue'
import SheetGrid, { type GridSheet } from './SheetGrid.vue'
import { loadText, parseDelimited } from '../../lib/text'
import { humanSize } from '../../lib/format'
import { t, tErr } from '../../lib/i18n'

const MAX_ROWS = 5000
const props = defineProps<{ idx: number; name: string; size: number; tsv: boolean }>()
const sheet = shallowRef<GridSheet | null>(null)
const info = ref('')
const error = ref('')
const NUM = /^-?\d[\d,]*(\.\d+)?%?$/

onMounted(async () => {
  try {
    const { text, truncated, encoding } = await loadText(props.idx, props.size, 8 * 1024 * 1024)
    const { rows, truncated: cut } = parseDelimited(text, props.tsv ? '\t' : ',', MAX_ROWS)
    if (truncated && rows.length > 1) rows.pop() // 截断处的最后一行可能不完整
    const cols = Math.min(200, rows.reduce((m, r) => Math.max(m, r.length), 0))
    sheet.value = { name: props.name, cols, rows: rows.map((r) => r.slice(0, cols).map((v) => ({ v, num: NUM.test(v.trim()) }))) }
    const parts = [encoding.toUpperCase(), t('{r} 行 × {c} 列', { r: rows.length, c: cols })]
    if (truncated || cut) parts.push(t('仅显示前 {r} 行（文件 {size}）', { r: rows.length, size: humanSize(props.size) }))
    info.value = parts.join(' · ')
  } catch (e) {
    error.value = tErr(e)
  }
})
</script>

<template>
  <div class="tb"><span class="t">{{ name }}</span><span class="sp" /><span class="muted">{{ info }}</span></div>
  <div class="pv">
    <div v-if="error" class="center muted">{{ error }}</div>
    <div v-else-if="!sheet" class="center muted">{{ t('正在读取…') }}</div>
    <SheetGrid v-else :sheet="sheet" />
  </div>
</template>
