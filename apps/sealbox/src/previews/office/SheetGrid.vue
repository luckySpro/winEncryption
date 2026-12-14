<script setup lang="ts">
// 只读表格网格：列字母、行号、合并单元格、基本样式。供 XLSX 与 CSV/TSV 共用。
import { computed } from 'vue'

export interface GridCell { v: string; rs?: number; cs?: number; style?: Record<string, string>; num?: boolean }
export interface GridSheet { name: string; rows: (GridCell | null | undefined)[][]; cols: number; widths?: number[]; heights?: number[]; hidden?: Set<string> }

const props = defineProps<{ sheet: GridSheet }>()
const letters = (n: number) => {
  let s = ''
  for (n++; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + ((n - 1) % 26)) + s
  return s
}
const cols = computed(() => Array.from({ length: props.sheet.cols }, (_, i) => i))
</script>

<template>
  <div class="grid-wrap">
    <table class="grid">
      <colgroup>
        <col style="width: 44px" />
        <col v-for="c in cols" :key="c" :style="{ width: (sheet.widths?.[c] ?? 96) + 'px' }" />
      </colgroup>
      <thead>
        <tr><th class="corner" /><th v-for="c in cols" :key="c">{{ letters(c) }}</th></tr>
      </thead>
      <tbody>
        <tr v-for="(r, ri) in sheet.rows" :key="ri" :style="sheet.heights?.[ri] ? { height: sheet.heights[ri] + 'px' } : undefined">
          <th>{{ ri + 1 }}</th>
          <template v-for="c in cols" :key="c">
            <td
              v-if="!sheet.hidden?.has(ri + ':' + c)"
              :rowspan="r[c]?.rs"
              :colspan="r[c]?.cs"
              :class="{ num: r[c]?.num }"
              :style="r[c]?.style"
            >{{ r[c]?.v }}</td>
          </template>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.grid-wrap { overflow: auto; height: 100%; background: var(--surface); }
.grid { border-collapse: collapse; table-layout: fixed; font-size: 13px; color: var(--text); }
.grid th, .grid td { border: 1px solid var(--line); padding: 3px 6px; height: 24px; white-space: pre-wrap; overflow: hidden; text-overflow: ellipsis; overflow-wrap: anywhere; vertical-align: bottom; }
.grid th { background: var(--inset); color: var(--text-3); font-weight: 500; font-size: 12px; position: sticky; z-index: 1; text-align: center; }
.grid thead th { top: 0; }
.grid tbody th { left: 0; }
.grid .corner { left: 0; z-index: 2; }
.grid td.num { text-align: right; font-variant-numeric: tabular-nums; }
</style>
