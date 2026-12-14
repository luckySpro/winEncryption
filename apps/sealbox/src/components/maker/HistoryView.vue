<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, type HistoryItem } from '../../lib/api'
import { fmtTime, humanSize } from '../../lib/format'

const items = ref<HistoryItem[] | null>(null)
const error = ref('')
onMounted(async () => {
  try {
    items.value = await api.history()
  } catch (e) {
    error.value = String(e)
  }
})
const copy = (s: string) => navigator.clipboard.writeText(s)
</script>

<template>
  <h1>历史记录</h1>
  <p class="muted lead">已生成的交付包。签发导出授权时需要核对包 ID。</p>
  <div v-if="error" class="note danger">⚠ {{ error }}</div>
  <div v-else-if="items && !items.length" class="card muted">还没有生成过交付包。</div>
  <div v-else-if="items" class="card wrap">
    <table>
      <thead><tr><th>时间</th><th>交付包</th><th>接收方</th><th>内容</th><th>包 ID</th><th /></tr></thead>
      <tbody>
        <tr v-for="h in items" :key="h.packageId + h.time">
          <td>{{ fmtTime(h.time) }}</td>
          <td class="name" :title="h.output">{{ h.title }} <span v-if="h.password" class="pill">密码</span></td>
          <td>{{ h.recipient || '—' }}</td>
          <td>{{ h.files }} 个文件 · {{ humanSize(h.outputBytes) }}</td>
          <td><code :title="h.packageId">{{ h.packageId.slice(0, 8) }}…</code> <a class="link" @click="copy(h.packageId)">复制</a></td>
          <td><a class="link" @click="api.reveal(h.output)">显示</a></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
h1 { font-size: 24px; }
.lead { margin: 4px 0 20px; }
.wrap { overflow: auto; padding: 8px; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; padding: 10px 8px; border-bottom: 1px solid var(--line); white-space: nowrap; }
th { color: var(--text-3); font-weight: 600; font-size: 12px; }
tr:last-child td { border-bottom: 0; }
.name { max-width: 260px; overflow: hidden; text-overflow: ellipsis; }
code { font-size: 12px; }
.link { color: var(--accent); cursor: pointer; font-weight: 600; }
</style>
