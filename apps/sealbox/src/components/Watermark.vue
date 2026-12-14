<script setup lang="ts">
import { computed } from 'vue'
import { theme } from '../lib/theme'

const props = defineProps<{ text: string }>()

// 用 SVG 平铺生成水印背景；内容区之上、不拦截鼠标。
const bg = computed(() => {
  const color = theme.value === 'dark' ? '248,244,237' : '29,27,28'
  const alpha = theme.value === 'dark' ? 0.09 : 0.08
  const esc = props.text.replace(/[<>&"']/g, (c) => `&#${c.charCodeAt(0)};`)
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="420" height="220"><text x="20" y="130" transform="rotate(-22 210 110)" font-family="sans-serif" font-size="15" font-weight="600" fill="rgba(${color},${alpha})">${esc}</text></svg>`
  return `url("data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}")`
})
</script>

<template>
  <div class="wm" aria-hidden="true" :style="{ backgroundImage: bg }" />
</template>

<style scoped>
.wm { position: absolute; inset: 0; pointer-events: none; z-index: 20; background-repeat: repeat; }
</style>
