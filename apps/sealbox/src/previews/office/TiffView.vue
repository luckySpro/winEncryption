<script setup lang="ts">
// TIFF（含多页扫描件）：UTIF 解码到画布。
import { nextTick, onMounted, ref } from 'vue'
import { loadWhole } from '../../lib/text'
import { t, tErr } from '../../lib/i18n'

const MAX_PIXELS = 150_000_000
const props = defineProps<{ idx: number; name: string; size: number }>()
const pages = ref<{ w: number; h: number }[]>([])
const canvases = ref<HTMLCanvasElement[]>([])
const error = ref('')
const note = ref('')
const fit = ref(true)

onMounted(async () => {
  try {
    const buf = await loadWhole(props.idx, props.size)
    const UTIF = (await import('utif2')).default
    // 解码前宽高只在标签里：t256 = 宽，t257 = 高
    const dim = (d: Record<string, unknown>, t: string) => Number((d[t] as number[] | undefined)?.[0] ?? 0)
    const ifds = UTIF.decode(buf).filter((d) => dim(d, 't256') && dim(d, 't257'))
    if (!ifds.length) throw new Error(t('没有可显示的页面'))
    let total = 0
    const use = []
    for (const d of ifds) {
      const px = dim(d, 't256') * dim(d, 't257')
      if (total + px > MAX_PIXELS) {
        note.value = t('仅显示前 {a} 页（共 {b} 页）', { a: use.length, b: ifds.length })
        break
      }
      total += px
      use.push(d)
    }
    pages.value = use.map((d) => ({ w: dim(d, 't256'), h: dim(d, 't257') }))
    await nextTick()
    use.forEach((d, i) => {
      UTIF.decodeImage(buf, d)
      const rgba = UTIF.toRGBA8(d)
      const c = canvases.value[i]
      c.width = Number(d.width)
      c.height = Number(d.height)
      c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(rgba), c.width, c.height), 0, 0)
    })
  } catch (e) {
    error.value = t('无法解析此 TIFF：') + tErr(e)
  }
})
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <span class="muted">{{ note || (pages.length > 1 ? t('{n} 页', { n: pages.length }) : '') }}</span>
    <button class="btn sm ghost" @click="fit = !fit">{{ fit ? t('原始大小') : t('适合窗口') }}</button>
  </div>
  <div class="pv tif" :class="{ fit }">
    <div v-if="error" class="center muted">{{ error }}</div>
    <div v-else-if="!pages.length" class="center muted">{{ t('正在解码…') }}</div>
    <canvas v-for="(_, i) in pages" :key="i" :ref="(el) => { if (el) canvases[i] = el as HTMLCanvasElement }" />
  </div>
</template>

<style scoped>
.tif { overflow: auto; padding: 24px; display: flex; flex-direction: column; align-items: center; gap: 16px; background: var(--inset); }
.tif.fit canvas { max-width: 100%; height: auto; }
canvas { box-shadow: 0 2px 12px rgba(0, 0, 0, .15); background: #fff; flex: none; }
</style>
