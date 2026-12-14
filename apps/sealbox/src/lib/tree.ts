import type { EntryView } from './api'

export interface Node {
  name: string
  path: string
  idx: number
  dir: boolean
  entry: EntryView | null
  children: Node[]
}

/** 由扁平路径列表构造目录树：目录在前，按名称自然排序。 */
export function buildTree(entries: EntryView[]): Node {
  const root: Node = { name: '', path: '', idx: -1, dir: true, entry: null, children: [] }
  const byPath = new Map<string, Node>([['', root]])
  const ensureDir = (path: string): Node => {
    const hit = byPath.get(path)
    if (hit) return hit
    const i = path.lastIndexOf('/')
    const parent = ensureDir(i < 0 ? '' : path.slice(0, i))
    const n: Node = { name: path.slice(i + 1), path, idx: -1, dir: true, entry: null, children: [] }
    parent.children.push(n)
    byPath.set(path, n)
    return n
  }
  entries.forEach((e, idx) => {
    if (e.dir) {
      const n = ensureDir(e.path)
      n.idx = idx
      n.entry = e
      return
    }
    const i = e.path.lastIndexOf('/')
    const parent = ensureDir(i < 0 ? '' : e.path.slice(0, i))
    const n: Node = { name: e.path.slice(i + 1), path: e.path, idx, dir: false, entry: e, children: [] }
    parent.children.push(n)
    byPath.set(e.path, n)
  })
  const coll = new Intl.Collator('zh-CN', { numeric: true })
  const sort = (n: Node) => {
    n.children.sort((a, b) => Number(b.dir) - Number(a.dir) || coll.compare(a.name, b.name))
    n.children.forEach(sort)
  }
  sort(root)
  return root
}
