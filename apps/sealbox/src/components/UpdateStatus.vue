<script setup lang="ts">
// 设置页的「版本与更新」：显示当前版本与检查结果，可手动检查。
import { computed } from 'vue'
import { checkUpdate, checking, showOptional, update } from '../lib/update'
import { t } from '../lib/i18n'

const text = computed(() => {
  const u = update.value
  if (!u) return ''
  if (u.status === 'up_to_date') return t('已是最新版本')
  if (u.status === 'optional') return t('有新版本 {v}', { v: u.latest ?? '' })
  if (u.status === 'required') return t('需要升级到 {v}', { v: u.latest ?? '' })
  return t('暂时无法检查更新（离线或服务器不可用）')
})
async function run() {
  const u = await checkUpdate(true)
  if (u?.status === 'optional') showOptional.value = true
}
</script>

<template>
  <div class="us">
    <span>{{ t('当前版本 {v}', { v: update?.current ?? '—' }) }}</span>
    <span v-if="text" class="muted">· {{ text }}</span>
    <button class="btn sm" :disabled="checking" @click="run">{{ checking ? t('正在检查…') : t('检查更新') }}</button>
  </div>
</template>

<style scoped>
.us { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 13px; }
</style>
