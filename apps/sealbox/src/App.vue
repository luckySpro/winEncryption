<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, inTauri, type AppInfo, type PackageView } from './lib/api'
import ViewerShell from './components/ViewerShell.vue'
import Maker from './components/Maker.vue'
import IssuerApp from './components/issuer/IssuerApp.vue'
import PasswordGate from './components/PasswordGate.vue'
import UpdateDialog from './components/UpdateDialog.vue'
import { t, tErr } from './lib/i18n'

const info = ref<AppInfo | null>(null)
const pkg = ref<PackageView | null>(null)
const error = ref('')
const busy = ref(false)

async function unlock(password?: string) {
  busy.value = true
  error.value = ''
  try {
    pkg.value = await api.unlock(password)
  } catch (e) {
    error.value = tErr(e)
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
    error.value = tErr(e)
  }
}

async function closePackage() {
  await api.closePackage()
  await refresh()
}

onMounted(async () => {
  await refresh()
  // 制作端已打开时再双击交付包：由已运行的制作端打开它。
  if (inTauri) {
    const { listen } = await import('@tauri-apps/api/event')
    await listen<string>('open-package', (e) => void openPackage(e.payload))
  }
})
</script>

<template>
  <div v-if="!info" class="center muted">{{ t('正在启动…') }}</div>
  <div v-else-if="info.mode === 'broken'" class="center">
    <div class="card" style="max-width: 440px">
      <h2>{{ t('交付包不完整') }}</h2>
      <p class="muted">{{ t('这个文件没有找到加密数据，可能在传输中被截断或改动。请向交付方重新获取。') }}</p>
    </div>
  </div>
  <IssuerApp v-else-if="info.mode === 'issuer'" :info="info" />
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
  <Maker v-else :info="info" :error="error" @open-package="openPackage" />
  <!-- 升级检查只在安装版（制作端、授权工具）；交付出去的「仅查看」程序不检查升级 -->
  <UpdateDialog v-if="info && (info.mode === 'maker' || info.mode === 'issuer')" />
</template>
