<script setup lang="ts">
// Excel 工作簿：ExcelJS 解析（仅读取，不执行宏/外部链接），以只读网格呈现。
import { onMounted, ref, shallowRef } from 'vue'
import SheetGrid, { type GridCell, type GridSheet } from './SheetGrid.vue'
import { loadWhole } from '../../lib/text'
import { t, tErr } from '../../lib/i18n'

const MAX_ROWS = 5000
const MAX_COLS = 200
const props = defineProps<{ idx: number; name: string; size: number }>()
const sheets = shallowRef<GridSheet[]>([])
const notes = ref<string[]>([])
const active = ref(0)
const error = ref('')

// Office 默认主题色（tint 忽略）。
const THEME = ['FFFFFF', '000000', 'E7E6E6', '44546A', '4472C4', 'ED7D31', 'A5A5A5', 'FFC000', '5B9BD5', '70AD47']
// eslint-disable-next-line @typescript-eslint/no-explicit-any
function color(c: any): string | undefined {
  if (!c) return undefined
  if (typeof c.argb === 'string' && c.argb.length >= 6) return '#' + c.argb.slice(-6)
  if (typeof c.theme === 'number' && THEME[c.theme]) return '#' + THEME[c.theme]
  return undefined
}

const pad = (n: number) => String(n).padStart(2, '0')
function fmtDate(d: Date): string {
  const s = `${d.getUTCFullYear()}-${pad(d.getUTCMonth() + 1)}-${pad(d.getUTCDate())}`
  return d.getUTCHours() || d.getUTCMinutes() ? `${s} ${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}` : s
}
function fmtNum(n: number, f?: string): string {
  if (!f || f === 'General') return Number.isInteger(n) ? String(n) : String(+n.toPrecision(12))
  const dec = (/0\.(0+)/.exec(f)?.[1].length) ?? 0
  if (f.includes('%')) return (n * 100).toFixed(dec) + '%'
  const s = n.toFixed(dec)
  if (!f.includes(',')) return s
  const [i, d] = s.split('.')
  return i.replace(/\B(?=(\d{3})+(?!\d))/g, ',') + (d ? '.' + d : '')
}
// eslint-disable-next-line @typescript-eslint/no-explicit-any
function text(v: any, numFmt?: string): { v: string; num: boolean } {
  if (v == null) return { v: '', num: false }
  if (typeof v === 'number') return { v: fmtNum(v, numFmt), num: true }
  if (v instanceof Date) return { v: fmtDate(v), num: true }
  if (typeof v === 'boolean') return { v: v ? 'TRUE' : 'FALSE', num: false }
  if (typeof v === 'object') {
    if ('result' in v || 'formula' in v || 'sharedFormula' in v) {
      if (v.result !== undefined && v.result !== null && typeof v.result !== 'object') return text(v.result, numFmt)
      if (v.result?.error) return { v: String(v.result.error), num: false }
      return { v: '=' + (v.formula ?? v.sharedFormula ?? ''), num: false }
    }
    if (Array.isArray(v.richText)) return { v: v.richText.map((r: { text: string }) => r.text).join(''), num: false }
    if ('text' in v) return text(v.text, numFmt)
    if (v.error) return { v: String(v.error), num: false }
  }
  return { v: String(v), num: false }
}

function addr(a: string): [number, number] {
  const m = /^([A-Z]+)(\d+)$/.exec(a)!
  let c = 0
  for (const ch of m[1]) c = c * 26 + ch.charCodeAt(0) - 64
  return [+m[2] - 1, c - 1]
}

onMounted(async () => {
  try {
    const buf = await loadWhole(props.idx, props.size)
    const ExcelJS = (await import('exceljs')).default
    const wb = new ExcelJS.Workbook()
    await wb.xlsx.load(buf)
    const out: GridSheet[] = []
    const ns: string[] = []
    wb.eachSheet((ws) => {
      if (ws.state && ws.state !== 'visible') return
      const nr = Math.min(ws.rowCount, MAX_ROWS)
      const nc = Math.min(Math.max(ws.columnCount, 1), MAX_COLS)
      if (ws.rowCount > MAX_ROWS || ws.columnCount > MAX_COLS) ns.push(t('「{name}」仅显示前 {r} 行 × {c} 列', { name: ws.name, r: nr, c: nc }))
      const rows: (GridCell | null)[][] = []
      const heights: number[] = []
      for (let r = 1; r <= nr; r++) {
        const row = ws.getRow(r)
        if (row.height) heights[r - 1] = Math.round(row.height * 1.33)
        const cells: (GridCell | null)[] = []
        for (let c = 1; c <= nc; c++) {
          const cell = row.getCell(c)
          const t = text(cell.value, cell.numFmt)
          const st: Record<string, string> = {}
          const f = cell.font
          if (f?.bold) st.fontWeight = '700'
          if (f?.italic) st.fontStyle = 'italic'
          if (f?.underline) st.textDecoration = 'underline'
          if (f?.size && f.size !== 11) st.fontSize = Math.round(f.size * 1.2) + 'px'
          const fc = color(f?.color)
          if (fc && fc !== '#000000') st.color = fc
          const fill = cell.fill
          if (fill?.type === 'pattern' && fill.pattern === 'solid') {
            const bg = color(fill.fgColor)
            if (bg) {
              st.background = bg
              if (!st.color) st.color = '#1D1B1C'
            }
          }
          const al = cell.alignment
          if (al?.horizontal && ['left', 'center', 'right'].includes(al.horizontal)) st.textAlign = al.horizontal
          if (al?.vertical === 'middle') st.verticalAlign = 'middle'
          if (al?.vertical === 'top') st.verticalAlign = 'top'
          cells.push(t.v || Object.keys(st).length ? { v: t.v, num: t.num, style: st } : null)
        }
        rows.push(cells)
      }
      const hidden = new Set<string>()
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      for (const m of ((ws.model as any).merges ?? []) as string[]) {
        const [a, b] = m.split(':')
        if (!b) continue
        const [r0, c0] = addr(a)
        const [r1, c1] = addr(b)
        if (r0 >= nr || c0 >= nc) continue
        const top = rows[r0][c0] ?? (rows[r0][c0] = { v: '' })
        top.rs = Math.min(r1, nr - 1) - r0 + 1
        top.cs = Math.min(c1, nc - 1) - c0 + 1
        for (let r = r0; r <= Math.min(r1, nr - 1); r++) for (let c = c0; c <= Math.min(c1, nc - 1); c++) if (r !== r0 || c !== c0) hidden.add(`${r}:${c}`)
      }
      const widths = Array.from({ length: nc }, (_, i) => {
        const w = ws.getColumn(i + 1).width
        return w ? Math.round(w * 7 + 5) : 80
      })
      out.push({ name: ws.name, rows, cols: nc, widths, heights, hidden })
    })
    if (!out.length) throw new Error(t('工作簿中没有可显示的工作表'))
    sheets.value = out
    notes.value = ns
  } catch (e) {
    error.value = t('无法解析此工作簿：') + tErr(e)
  }
})
</script>

<template>
  <div class="tb"><span class="t">{{ name }}</span><span class="sp" /><span class="muted">{{ notes.join('；') }}</span></div>
  <div class="pv xl">
    <div v-if="error" class="center muted">{{ error }}</div>
    <div v-else-if="!sheets.length" class="center muted">{{ t('正在解析工作簿…') }}</div>
    <template v-else>
      <div class="body"><SheetGrid :key="active" :sheet="sheets[active]" /></div>
      <div class="tabs" role="tablist">
        <button v-for="(s, i) in sheets" :key="s.name" role="tab" :aria-selected="i === active" :class="{ on: i === active }" @click="active = i">{{ s.name }}</button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.xl { display: flex; flex-direction: column; }
.body { flex: 1; min-height: 0; }
.tabs { display: flex; gap: 2px; padding: 0 8px; border-top: 1px solid var(--line); background: var(--inset); overflow-x: auto; flex: none; }
.tabs button { border: 0; background: transparent; color: var(--text-2); padding: 7px 14px; font-size: 13px; cursor: pointer; border-bottom: 2px solid transparent; white-space: nowrap; }
.tabs button.on { color: var(--accent); border-bottom-color: var(--accent); background: var(--surface); font-weight: 600; }
</style>
