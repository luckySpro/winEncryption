<script setup lang="ts">
import { computed, defineAsyncComponent } from 'vue'
import type { EntryView } from '../lib/api'
import { kindOf } from '../lib/format'
import ImageView from './ImageView.vue'
import MediaView from './MediaView.vue'
import Unsupported from './Unsupported.vue'

// 体积较大的渲染器按需加载。
const PdfView = defineAsyncComponent(() => import('./PdfView.vue'))
const TextView = defineAsyncComponent(() => import('./TextView.vue'))
const MarkdownView = defineAsyncComponent(() => import('./MarkdownView.vue'))
const SvgView = defineAsyncComponent(() => import('./SvgView.vue'))

const props = defineProps<{ idx: number; entry: EntryView }>()
const kind = computed(() => kindOf(props.entry.path, props.entry.exportOnly))
const name = computed(() => props.entry.path.split('/').pop() ?? '')
</script>

<template>
  <PdfView v-if="kind === 'pdf'" :idx="idx" :name="name" />
  <ImageView v-else-if="kind === 'image'" :idx="idx" :name="name" />
  <SvgView v-else-if="kind === 'svg'" :idx="idx" :name="name" />
  <MediaView v-else-if="kind === 'video' || kind === 'audio'" :idx="idx" :name="name" :video="kind === 'video'" />
  <MarkdownView v-else-if="kind === 'markdown'" :idx="idx" :name="name" :size="entry.size" />
  <TextView v-else-if="kind === 'text'" :idx="idx" :name="name" :size="entry.size" />
  <Unsupported v-else :name="name" :kind="kind" :size="entry.size" />
</template>
