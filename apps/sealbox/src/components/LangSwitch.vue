<script setup lang="ts">
import { LOCALES, locale, setLocale, t, type Locale } from '../lib/i18n'
const pick = (e: Event) => setLocale((e.target as HTMLSelectElement).value as Locale | 'system')
</script>

<template>
  <select class="lang" :value="locale" :aria-label="t('界面语言')" :title="t('界面语言')" @change="pick">
    <option v-for="l in LOCALES" :key="l.id" :value="l.id">{{ l.label }}</option>
    <option value="system">{{ t('跟随系统') }}</option>
  </select>
</template>

<style scoped>
.lang { border: 1px solid transparent; background: transparent; color: var(--text-2); font-size: 13px; padding: 4px 6px; border-radius: 8px; cursor: pointer; max-width: 110px; }
.lang:hover, .lang:focus-visible { border-color: var(--line-strong); outline: none; }
@media (max-width: 760px) { .lang { max-width: 62px; } }
.lang option { color: var(--text); background: var(--surface); }
</style>
