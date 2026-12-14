<script setup lang="ts">
import { computed } from 'vue'
import type { Node } from '../lib/tree'
import { iconOf } from '../lib/format'

const props = defineProps<{ node: Node; depth: number; selected: number; open: Set<string> }>()
const emit = defineEmits<{ select: [n: Node]; toggle: [path: string] }>()
const isOpen = computed(() => props.open.has(props.node.path))
</script>

<template>
  <div
    class="it"
    :class="{ sel: !node.dir && node.idx === selected, dim: node.entry?.exportOnly }"
    :style="{ paddingLeft: 8 + depth * 16 + 'px' }"
    role="treeitem"
    :aria-expanded="node.dir ? isOpen : undefined"
    :aria-selected="!node.dir && node.idx === selected"
    tabindex="0"
    :title="node.path"
    @click="node.dir ? emit('toggle', node.path) : emit('select', node)"
    @keydown.enter="node.dir ? emit('toggle', node.path) : emit('select', node)"
  >
    <span class="caret">{{ node.dir ? (isOpen ? '▾' : '▸') : '' }}</span>
    <span class="ic">{{ iconOf(node.path, node.dir, !!node.entry?.exportOnly) }}</span>
    <span class="n">{{ node.name }}</span>
  </div>
  <template v-if="node.dir && isOpen">
    <FileTree
      v-for="c in node.children"
      :key="c.path"
      :node="c"
      :depth="depth + 1"
      :selected="selected"
      :open="open"
      @select="(n: Node) => emit('select', n)"
      @toggle="(p: string) => emit('toggle', p)"
    />
  </template>
</template>

<style scoped>
.it { display: grid; grid-template-columns: 14px 20px minmax(0, 1fr); gap: 4px; align-items: center; padding: 4px 8px; border-radius: 6px; cursor: pointer; font-size: 13px; }
.it:hover { background: var(--surface); }
.it:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
.it.sel { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
.it.dim .n { color: var(--text-3); }
.caret { color: var(--text-3); font-size: 11px; }
.n { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
