<script setup lang="ts">
import type { AppInfo } from '../lib/api'
import Brand from './Brand.vue'
import { toggleTheme, theme } from '../lib/theme'

defineProps<{ info: AppInfo; error: string }>()
const emit = defineEmits<{ open: [] }>()
</script>

<template>
  <div class="app">
    <header class="top">
      <Brand />
      <span class="sp" />
      <span class="pill">制作模式</span>
      <button class="btn sm ghost" :title="theme === 'dark' ? '浅色' : '深色'" @click="toggleTheme">{{ theme === 'dark' ? '☀' : '☾' }}</button>
    </header>
    <main class="main">
      <h1>云图SealBox</h1>
      <p class="muted lead">把整个交付目录封装成一个只读、带水印、需要授权才能导出的可执行文件。</p>
      <div class="drop" role="button" tabindex="0" @click="emit('open')" @keydown.enter="emit('open')">
        <div>
          <div class="big">⇩</div>
          <h2>把交付包拖到这里打开</h2>
          <p class="muted">或 <a class="link">选择交付包文件…</a></p>
        </div>
      </div>
      <div v-if="error" class="note danger" style="margin-top: 12px">⚠ {{ error }}</div>
      <div class="note info" style="margin-top: 16px">ⓘ 拖入目录制作交付包的功能将在下一阶段（M3）接入。</div>
      <p class="muted foot">v{{ info.version }} · M&amp;J Group</p>
    </main>
  </div>
</template>

<style scoped>
.app { display: grid; grid-template-rows: 48px 1fr; height: 100vh; }
.top { display: flex; align-items: center; gap: 12px; padding: 0 16px; background: var(--surface); border-bottom: 1px solid var(--line); }
.main { padding: 32px; overflow: auto; max-width: 960px; width: 100%; margin: 0 auto; }
h1 { font-size: 26px; }
.lead { margin: 4px 0 20px; }
.drop { border: 2px dashed var(--line-strong); border-radius: 16px; background: var(--surface); min-height: 300px; display: grid; place-items: center; text-align: center; padding: 32px; cursor: pointer; }
.drop:hover, .drop:focus-visible { border-color: var(--accent); outline: none; }
.big { font-size: 48px; line-height: 1; color: var(--accent); }
.drop h2 { font-size: 22px; margin: 16px 0 6px; }
.link { color: var(--accent); font-weight: 600; }
.foot { margin-top: 24px; font-size: 12px; }
</style>
