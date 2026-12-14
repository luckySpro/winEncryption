<script setup lang="ts">
import { onMounted, ref } from 'vue'
import DOMPurify from 'dompurify'
import { fileUrl } from '../lib/api'
import { tErr } from '../lib/i18n'

const props = defineProps<{ idx: number; name: string }>()
const src = ref('')
const error = ref('')

// SVG 先清洗再以 <img> 显示：img 中的 SVG 不执行脚本，也不加载外部资源。
onMounted(async () => {
  try {
    const raw = await (await fetch(fileUrl(props.idx))).text()
    const clean = DOMPurify.sanitize(raw, { USE_PROFILES: { svg: true, svgFilters: true } })
    src.value = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(clean)
  } catch (e) {
    error.value = tErr(e)
  }
})
</script>

<template>
  <div class="tb"><span class="t">{{ name }}</span></div>
  <div class="pv wrap">
    <div v-if="error" class="note warn">⚠ {{ error }}</div>
    <img v-else-if="src" :src="src" :alt="name" draggable="false" />
  </div>
</template>

<style scoped>
.wrap { display: grid; place-items: center; padding: 24px; }
img { max-width: 100%; max-height: 100%; }
</style>
