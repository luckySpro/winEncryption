<script setup lang="ts">
import { onMounted, ref } from 'vue'
import Brand from './Brand.vue'
import { t } from '../lib/i18n'

const props = defineProps<{ needsPassword: boolean; busy: boolean; error: string; canClose: boolean }>()
const emit = defineEmits<{ submit: [password?: string]; close: [] }>()
const pw = ref('')
const input = ref<HTMLInputElement | null>(null)
onMounted(() => input.value?.focus())
const submit = () => emit('submit', props.needsPassword ? pw.value : undefined)
</script>

<template>
  <div class="center">
    <form class="card gate" @submit.prevent="submit">
      <Brand />
      <template v-if="needsPassword">
        <h2>{{ t('请输入查看密码') }}</h2>
        <p class="muted">{{ t('交付方为这个交付包设置了查看密码。') }}</p>
        <input ref="input" v-model="pw" class="input" type="password" autocomplete="off" :placeholder="t('查看密码')" :disabled="busy" />
      </template>
      <template v-else>
        <h2>{{ busy ? t('正在打开交付包…') : t('无法打开交付包') }}</h2>
      </template>
      <div v-if="error" class="note danger">⚠ {{ error }}</div>
      <div class="row" style="justify-content: flex-end">
        <button v-if="canClose" type="button" class="btn" @click="emit('close')">{{ t('返回') }}</button>
        <button v-if="needsPassword || error" class="btn primary" :disabled="busy || (needsPassword && !pw)">
          {{ busy ? t('正在验证…') : needsPassword ? t('打开') : t('重试') }}
        </button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.gate { width: min(420px, 100%); display: grid; gap: 14px; text-align: left; padding: 24px; }
.gate h2 { font-size: 20px; }
.gate p { margin: -8px 0 0; }
</style>
