<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import * as pdfjs from 'pdfjs-dist'
import type { PDFDocumentProxy, PDFDocumentLoadingTask } from 'pdfjs-dist'
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url'
import { fileUrl } from '../lib/api'
import { t, tErr } from '../lib/i18n'

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl

const props = defineProps<{ idx: number; name: string }>()
const doc = shallowRef<PDFDocumentProxy | null>(null)
const pages = ref(0)
const current = ref(1)
const scale = ref(1)
const error = ref('')
const scroller = ref<HTMLElement | null>(null)
const sizes = ref<{ w: number; h: number }[]>([])
let task: PDFDocumentLoadingTask | null = null
let io: IntersectionObserver | null = null
const rendered = new Map<number, number>() // 页码 -> 已渲染的缩放

const base = `${location.origin}/pdfjs/`

onMounted(async () => {
  try {
    task = pdfjs.getDocument({
      url: fileUrl(props.idx),
      rangeChunkSize: 1 << 20,
      disableAutoFetch: true,
      cMapUrl: base + 'cmaps/',
      cMapPacked: true,
      standardFontDataUrl: base + 'standard_fonts/',
      wasmUrl: base + 'wasm/',
      iccUrl: base + 'iccs/',
      enableXfa: false,
    })
    const d = await task.promise
    doc.value = d
    pages.value = d.numPages
    const first = await d.getPage(1)
    const vp = first.getViewport({ scale: 1 })
    // 先按第一页尺寸占位，渲染时再修正。
    sizes.value = Array.from({ length: d.numPages }, () => ({ w: vp.width, h: vp.height }))
    const avail = (scroller.value?.clientWidth ?? 800) - 64
    scale.value = Math.min(1.5, Math.max(0.5, avail / vp.width))
    await nextTick()
    observe()
  } catch (e) {
    error.value = t('PDF 无法打开：{e}', { e: tErr(e) })
  }
})

function observe() {
  io?.disconnect()
  io = new IntersectionObserver(
    (items) => {
      for (const it of items) {
        const n = Number((it.target as HTMLElement).dataset.page)
        if (it.isIntersecting) {
          render(n)
          if (it.intersectionRatio > 0.3) current.value = n
        }
      }
    },
    { root: scroller.value, rootMargin: '600px 0px', threshold: [0, 0.3] },
  )
  scroller.value?.querySelectorAll('[data-page]').forEach((el) => io!.observe(el))
}

async function render(n: number) {
  const d = doc.value
  if (!d || rendered.get(n) === scale.value) return
  rendered.set(n, scale.value)
  const page = await d.getPage(n)
  const vp = page.getViewport({ scale: scale.value })
  sizes.value[n - 1] = { w: vp.width / scale.value, h: vp.height / scale.value }
  const canvas = scroller.value?.querySelector<HTMLCanvasElement>(`[data-page="${n}"] canvas`)
  if (!canvas) return
  const dpr = window.devicePixelRatio || 1
  canvas.width = Math.floor(vp.width * dpr)
  canvas.height = Math.floor(vp.height * dpr)
  await page.render({ canvas, viewport: vp, transform: dpr !== 1 ? [dpr, 0, 0, dpr, 0, 0] : undefined }).promise
}

async function zoom(f: number) {
  scale.value = Math.min(4, Math.max(0.25, Math.round(scale.value * f * 100) / 100))
  rendered.clear()
  await nextTick()
  observe()
}

onBeforeUnmount(() => {
  io?.disconnect()
  task?.destroy()
})
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <span v-if="pages" class="muted">{{ t('第 {cur} / {all} 页', { cur: current, all: pages }) }}</span>
    <button class="btn sm ghost" :aria-label="t('缩小')" @click="zoom(1 / 1.2)">−</button>
    <span class="z">{{ Math.round(scale * 100) }}%</span>
    <button class="btn sm ghost" :aria-label="t('放大')" @click="zoom(1.2)">{{ t('＋') }}</button>
  </div>
  <div ref="scroller" class="pv pdf">
    <div v-if="error" class="center"><div class="note warn">⚠ {{ error }}</div></div>
    <div v-else-if="!pages" class="center muted">{{ t('正在打开…') }}</div>
    <div
      v-for="(s, i) in sizes"
      :key="i"
      class="page"
      :data-page="i + 1"
      :style="{ width: s.w * scale + 'px', height: s.h * scale + 'px' }"
    >
      <canvas :style="{ width: s.w * scale + 'px', height: s.h * scale + 'px' }" />
    </div>
  </div>
</template>

<style scoped>
.pdf { padding: 24px 0; background: var(--bg); }
.page { margin: 0 auto 16px; background: #fff; box-shadow: 0 2px 12px rgba(0, 0, 0, .14); }
canvas { display: block; }
.z { width: 44px; text-align: center; font-variant-numeric: tabular-nums; }
</style>
