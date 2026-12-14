<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { api, type AppInfo, type PackageView } from './lib/api'
import ViewerShell from './components/ViewerShell.vue'
import MakerHome from './components/MakerHome.vue'
import PasswordGate from './components/PasswordGate.vue'

const info = ref<AppInfo | null>(null)
const pkg = ref<PackageView | null>(null)
const error = ref('')
const busy = ref(false)
let unlisten: (() => void) | null = null

async function unlock(password?: string) {
  busy.value = true
  error.value = ''
  try {
    pkg.value = await api.unlock(password)
  } catch (e) {
    error.value = String(e).replace(/^Error: /, '')
  } finally {
    busy.value = false
  }
}

async function refresh() {
  info.value = await api.appInfo()
  pkg.value = null
  if (info.value.source && !info.value.source.needsPassword) await unlock()
}

async function openPackage(path?: string) {
  error.value = ''
  try {
    const s = await api.openPackage(path)
    if (s) await refresh()
  } catch (e) {
    error.value = String(e).replace(/^Error: /, '')
  }
}

async function closePackage() {
  await api.closePackage()
  await refresh()
}

onMounted(async () => {
  await refresh()
  if (info.value?.mode === 'maker') {
    unlisten = await api.onFileDrop((paths) => {
      if (!pkg.value && paths[0]) openPackage(paths[0])
    })
  }
})
onUnmounted(() => unlisten?.())
</script>

<template>
  <div v-if="!info" class="center muted">正在启动…</div>
  <div v-else-if="info.mode === 'broken'" class="center">
    <div class="card" style="max-width: 440px">
      <h2>交付包不完整</h2>
      <p class="muted">这个文件没有找到加密数据，可能在传输中被截断或改动。请向交付方重新获取。</p>
    </div>
  </div>
  <ViewerShell
    v-else-if="pkg"
    :pkg="pkg"
    :info="info"
    :can-close="info.mode === 'maker'"
    @close="closePackage"
  />
  <PasswordGate
    v-else-if="info.source"
    :needs-password="info.source.needsPassword"
    :busy="busy"
    :error="error"
    :can-close="info.mode === 'maker'"
    @submit="unlock"
    @close="closePackage"
  />
  <MakerHome v-else :info="info" :error="error" @open="openPackage()" />
</template>
