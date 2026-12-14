<script setup lang="ts">
import { computed, ref } from 'vue'
import { fileUrl } from '../lib/api'
import { t } from '../lib/i18n'

const props = defineProps<{ idx: number; name: string }>()
const fit = ref(true)
const failed = ref(false)
const src = computed(() => fileUrl(props.idx))
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <button class="btn sm ghost" @click="fit = !fit">{{ fit ? t('原始大小') : t('适合窗口') }}</button>
  </div>
  <div class="pv img-wrap" :class="{ fit }">
    <div v-if="failed" class="center muted">{{ t('图片无法显示（格式不受支持或数据损坏）') }}</div>
    <img v-else :src="src" :alt="name" draggable="false" @error="failed = true" />
  </div>
</template>

<style scoped>
.img-wrap { display: grid; place-items: center; padding: 24px; background: repeating-conic-gradient(var(--inset) 0 25%, transparent 0 50%) 0 0 / 20px 20px; }
.img-wrap.fit img { max-width: 100%; max-height: 100%; object-fit: contain; }
img { box-shadow: 0 2px 12px rgba(0, 0, 0, .15); }
</style>
