<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { EditorView, lineNumbers } from '@codemirror/view'
import { EditorState, Compartment } from '@codemirror/state'
import { syntaxHighlighting, defaultHighlightStyle, LanguageDescription, foldGutter } from '@codemirror/language'
import { languages } from '@codemirror/language-data'
import { oneDarkHighlight } from '../lib/cmDark'
import { loadText } from '../lib/text'
import { humanSize } from '../lib/format'
import { theme } from '../lib/theme'
import { t, tErr } from '../lib/i18n'

const props = defineProps<{ idx: number; name: string; size: number }>()
const host = ref<HTMLElement | null>(null)
const error = ref('')
const info = ref('')
const wrap = ref(false)
let view: EditorView | null = null
const wrapC = new Compartment()
const themeC = new Compartment()

const hl = () => syntaxHighlighting(theme.value === 'dark' ? oneDarkHighlight : defaultHighlightStyle, { fallback: true })

onMounted(async () => {
  try {
    const { text, truncated, encoding } = await loadText(props.idx, props.size)
    info.value = `${encoding.toUpperCase()}${truncated ? ' · ' + t('仅显示前 {a}（共 {b}）', { a: humanSize(text.length), b: humanSize(props.size) }) : ''}`
    const desc = LanguageDescription.matchFilename(languages, props.name)
    const lang = desc ? await desc.load().catch(() => null) : null
    view = new EditorView({
      parent: host.value!,
      state: EditorState.create({
        doc: text,
        extensions: [
          EditorState.readOnly.of(true),
          EditorView.editable.of(false),
          lineNumbers(),
          foldGutter(),
          themeC.of(hl()),
          wrapC.of([]),
          lang ?? [],
          EditorView.theme({
            '&': { height: '100%', fontSize: '13px', backgroundColor: 'var(--surface)', color: 'var(--text)' },
            '.cm-scroller': { fontFamily: 'ui-monospace, "SF Mono", Consolas, "Cascadia Mono", monospace', lineHeight: '1.6' },
            '.cm-gutters': { backgroundColor: 'var(--inset)', color: 'var(--text-3)', borderRight: '1px solid var(--line)' },
          }),
        ],
      }),
    })
  } catch (e) {
    error.value = tErr(e)
  }
})
watch(wrap, (w) => view?.dispatch({ effects: wrapC.reconfigure(w ? EditorView.lineWrapping : []) }))
watch(theme, () => view?.dispatch({ effects: themeC.reconfigure(hl()) }))
onBeforeUnmount(() => view?.destroy())
</script>

<template>
  <div class="tb">
    <span class="t">{{ name }}</span><span class="sp" />
    <span class="muted">{{ info }}</span>
    <button class="btn sm ghost" @click="wrap = !wrap">{{ wrap ? t('不换行') : t('自动换行') }}</button>
  </div>
  <div v-if="error" class="pv center"><div class="note warn">⚠ {{ error }}</div></div>
  <div v-else ref="host" class="pv code" />
</template>

<style scoped>
.code :deep(.cm-editor) { height: 100%; }
.code :deep(.cm-editor.cm-focused) { outline: none; }
</style>
