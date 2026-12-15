<script setup lang="ts">
import LangSwitch from './LangSwitch.vue'
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { api, inTauri, type AppInfo } from '../lib/api'
import { theme, toggleTheme } from '../lib/theme'
import Brand from './Brand.vue'
import MakeView from './maker/MakeView.vue'
import HistoryView from './maker/HistoryView.vue'
import SettingsView from './maker/SettingsView.vue'
import { t } from '../lib/i18n'

defineProps<{ info: AppInfo; error: string }>()
const emit = defineEmits<{ openPackage: [path?: string] }>()

type Tab = 'make' | 'history' | 'settings'
const q = new URLSearchParams(location.search)
const tab = ref<Tab>((!inTauri && (q.get('tab') as Tab)) || 'make')
const make = ref<InstanceType<typeof MakeView> | null>(null)
let unlisten: (() => void) | null = null
watch(tab, (v) => { if (v === 'make') void make.value?.refreshSettings() })

onMounted(async () => {
  unlisten = await api.onFileDrop(async (paths) => {
    if (!paths[0]) return
    const s = await api.scan(paths[0]).catch(() => null)
    if (s?.kind === 'package') return emit('openPackage', paths[0])
    tab.value = 'make'
    make.value?.load(paths[0])
  })
})
onUnmounted(() => unlisten?.())
</script>

<template>
  <div class="app">
    <header class="top">
      <Brand />
      <span class="sp" />
      <span class="pill">{{ t('制作模式') }}</span>
      <LangSwitch />
      <button class="btn sm ghost" :title="theme === 'dark' ? t('浅色') : t('深色')" @click="toggleTheme">{{ theme === 'dark' ? '☀' : '☾' }}</button>
    </header>
    <div class="body">
      <nav class="nav">
        <a :class="{ on: tab === 'make' }" @click="tab = 'make'">{{ t('◧ 制作交付包') }}</a>
        <a @click="emit('openPackage')">{{ t('▤ 打开交付包') }}</a>
        <a :class="{ on: tab === 'history' }" @click="tab = 'history'">{{ t('◷ 历史记录') }}</a>
        <a :class="{ on: tab === 'settings' }" @click="tab = 'settings'">{{ t('⚙ 设置') }}</a>
        <div class="foot">v{{ info.version }} · M&amp;J Group</div>
      </nav>
      <main class="main">
        <div v-if="error" class="note danger" style="margin-bottom: 12px">⚠ {{ error }}</div>
        <MakeView v-show="tab === 'make'" ref="make" @go-settings="tab = 'settings'" @built="tab = 'history'" />
        <HistoryView v-if="tab === 'history'" />
        <SettingsView v-if="tab === 'settings'" />
      </main>
    </div>
</div>
</template>

<style scoped>
.app { display: grid; grid-template-rows: 48px minmax(0, 1fr); height: 100vh; }
.top { display: flex; align-items: center; gap: 12px; padding: 0 12px 0 16px; background: var(--surface); border-bottom: 1px solid var(--line); }
.body { display: grid; grid-template-columns: 200px minmax(0, 1fr); min-height: 0; }
.nav { background: var(--inset); border-right: 1px solid var(--line); padding: 12px 8px; display: flex; flex-direction: column; gap: 2px; }
.nav a { padding: 8px 12px; border-radius: 8px; color: var(--text-2); cursor: pointer; display: flex; gap: 10px; align-items: center; }
.nav a:hover { background: var(--surface); }
.nav a.on { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.nav .foot { margin-top: auto; font-size: 12px; color: var(--text-3); padding: 8px 12px; }
.main { padding: 24px; overflow: auto; min-width: 0; }
@media (max-width: 760px) {
  .body { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
  .nav { flex-direction: row; overflow-x: auto; border-right: 0; border-bottom: 1px solid var(--line); padding: 6px; }
  .nav a { white-space: nowrap; padding: 6px 10px; }
  .nav .foot { display: none; }
  .main { padding: 16px; }
}
</style>
