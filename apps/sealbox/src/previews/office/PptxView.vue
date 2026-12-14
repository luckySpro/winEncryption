<script setup lang="ts">
// 演示文稿：@aiden0z/pptx-renderer 渲染为 HTML/SVG，限制压缩包大小，屏蔽外部媒体。
import { onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import type { PptxViewer } from '@aiden0z/pptx-renderer'
import { loadWhole } from '../../lib/text'
import { t, tErr } from '../../lib/i18n'

const props = defineProps<{ idx: number; name: string; size: number }>()
const host = ref<HTMLElement | null>(null)
const viewer = shallowRef<PptxViewer | null>(null)
const error = ref('')
const loading = ref(true)
const count = ref(0)
const zoom = ref(100)
let ac: AbortController | null = new AbortController()

onMounted(async () => {
  try {
    const buf = await loadWhole(props.idx, props.size)
    const { PptxViewer, RECOMMENDED_ZIP_LIMITS } = await import('@aiden0z/pptx-renderer')
    if (!ac) return
    const v = await PptxViewer.open(buf, host.value!, {
      zipLimits: RECOMMENDED_ZIP_LIMITS,
      externalMedia: 'block',
      fitMode: 'contain',
      listOptions: { windowed: true },
      signal: ac.signal,
    })
    viewer.value = v
    count.value = v.slideCount
  } catch (e) {
    if (ac) error.value = t('无法解析此演示文稿：') + tErr(e)
  } finally {
    loading.value = false
  }
})
onBeforeUnmount(() => {
  ac?.abort()
  ac = null
  viewer.value?.destroy()
})
const step = async (d: number) => {
  zoom.value = Math.min(200, Math.max(50, zoom.value + d))
  await viewer.value?.setZoom(zoom.value)
}
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <span v-if="count" class="muted">{{ t('{n} 页', { n: count }) }}</span>
    <button class="btn sm ghost" :aria-label="t('缩小')" :disabled="!viewer" @click="step(-10)">−</button>
    <span class="muted">{{ zoom }}%</span>
    <button class="btn sm ghost" :aria-label="t('放大')" :disabled="!viewer" @click="step(10)">{{ t('＋') }}</button>
  </div>
  <div class="pv pptx">
    <div v-if="error" class="center muted">{{ error }}</div>
    <div v-else-if="loading" class="center muted">{{ t('正在解析演示文稿…') }}</div>
    <div class="pad"><div ref="host" class="slides" /></div>
  </div>
</template>

<style scoped>
.pptx { overflow: auto; background: var(--inset); }
.pad { padding: 16px; }
.slides { width: 100%; }
.slides :deep(a) { pointer-events: none; }
</style>
