<script setup lang="ts">
import { t } from '../lib/i18n'
</script>

<template>
  <div class="brand"><img src="/logo.png" :alt="t('云图SealBox')" class="logo" /><span class="name">{{ t('云图SealBox') }}</span></div>
</template>
<style scoped>
.brand { display: flex; align-items: center; gap: 8px; font-weight: 700; white-space: nowrap; }
.logo { width: 24px; height: 24px; }
@media (max-width: 520px) { .name { display: none; } }
</style>
