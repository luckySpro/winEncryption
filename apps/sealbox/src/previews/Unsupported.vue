<script setup lang="ts">
import type { Kind } from '../lib/format'
import { humanSize } from '../lib/format'
import { t } from '../lib/i18n'
defineProps<{ name: string; kind: Kind; size: number }>()
</script>

<template>
  <div class="tb"><span class="t">{{ name }}</span></div>
  <div class="pv center">
    <div class="card box">
      <div class="big">{{ kind === 'none' ? '🔒' : '📎' }}</div>
      <h3>{{ kind === 'none' ? t('此文件只能在授权导出后使用') : t('无法预览此文件') }}</h3>
      <p class="muted">
        <template v-if="kind === 'none'">{{ t('这类文件（如 CAD 图纸、设计源文件、压缩包）无法在应用内预览，并且只用导出密钥加密。取得交付方的导出授权后即可导出使用。') }}</template>
        <template v-else>{{ t('该格式暂不支持应用内预览。') }}</template>
      </p>
      <p class="muted">{{ humanSize(size) }}</p>
    </div>
  </div>
</template>

<style scoped>
.box { max-width: 420px; padding: 28px; }
.big { font-size: 40px; }
h3 { font-size: 17px; margin: 8px 0; }
p { margin: 6px 0 0; font-size: 13px; }
</style>
