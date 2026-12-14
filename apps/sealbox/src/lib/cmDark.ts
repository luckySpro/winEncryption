import { HighlightStyle } from '@codemirror/language'
import { tags as t } from '@lezer/highlight'

/** 深色主题下的代码高亮（取鉴色深色系）。 */
export const oneDarkHighlight = HighlightStyle.define([
  { tag: t.keyword, color: '#EF82A0' },
  { tag: [t.string, t.special(t.string)], color: '#7BC092' },
  { tag: [t.number, t.bool, t.null], color: '#F8C471' },
  { tag: t.comment, color: '#A49C93', fontStyle: 'italic' },
  { tag: [t.function(t.variableName), t.function(t.propertyName)], color: '#8ABCD1' },
  { tag: [t.typeName, t.className], color: '#C3B787' },
  { tag: t.propertyName, color: '#C3D7DF' },
  { tag: [t.operator, t.punctuation], color: '#E4DFD7' },
  { tag: t.heading, color: '#7BC092', fontWeight: 'bold' },
  { tag: t.link, color: '#8ABCD1', textDecoration: 'underline' },
])
