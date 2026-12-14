<script setup lang="ts">
import { computed, ref } from 'vue'
import { fileUrl } from '../lib/api'
import { t } from '../lib/i18n'

const props = defineProps<{ idx: number; name: string; video: boolean }>()
const src = computed(() => fileUrl(props.idx))
const failed = ref(false)
</script>

<template>
  <div class="tb"><span class="t">{{ name }}</span></div>
  <div class="pv media">
    <div v-if="failed" class="note warn">{{ t('⚠ 当前系统无法播放这个格式。常见的 MP4（H.264/AAC）、WebM、MP3 可以直接播放。') }}</div>
    <video
      v-else-if="video"
      :src="src"
      controls
      controlslist="nodownload noremoteplayback"
      disablepictureinpicture
      disableremoteplayback
      preload="metadata"
      @error="failed = true"
    />
    <audio v-else :src="src" controls controlslist="nodownload" preload="metadata" @error="failed = true" />
  </div>
</template>

<style scoped>
.media { display: grid; place-items: center; padding: 24px; background: #111; }
video { max-width: 100%; max-height: 100%; }
audio { width: min(520px, 100%); }
</style>
