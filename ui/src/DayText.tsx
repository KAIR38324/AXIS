import React from 'react'
import type { Row } from './useAgenda'

export type IndexedRow = Row & { p: number; i: number }
export const uid = () => crypto.randomUUID()
export function item(text: string = '', kind = 'note', depth = 0, extra: Partial<Row> = {}): Row {
  return { id: uid(), text, kind, depth, ...extra }
}
export function live(text: string) {
  return text.split(/(\*\*[^*\n]+\*\*|~~[^~\n]+~~|==[^=\n]+==|[*][^*\n]+[*]|\x60[^\x60\n]+\x60)/g).map((x, i) => {
    if (i % 2 === 0) return x
    const n = x[0] === x[1] ? 2 : 1,
      style = x.startsWith('**')
        ? 'bold'
        : x[0] === '~'
          ? 'strike'
          : x[0] === '='
            ? 'hilite'
            : x[0] === '*'
              ? 'ital'
              : 'mono'
    return (
      <React.Fragment key={i}>
        <span className="syntax">{x.slice(0, n)}</span>
        <span className={style}>{x.slice(n, -n)}</span>
        <span className="syntax">{x.slice(-n)}</span>
      </React.Fragment>
    )
  })
}
export function spanOf(rows: Row[], i: number) {
  let j = i + 1
  while (rows[j] && rows[j].depth > rows[i].depth) j++
  return j - i
}
export function flat(groups: Row[][], only = -1): IndexedRow[] {
  const result: IndexedRow[] = []
  groups.forEach((group, p) => {
    if (only >= 0 && p !== only) return
    group.forEach((r, i) => {
      if (r.kind === 'todo' && r.text.trim()) result.push({ ...r, p, i })
    })
  })
  return result
}
export function inline(str: string) {
  return str
    .split(
      /(\*\*[^*\n]+\*\*|~~[^~\n]+~~|==[^=\n]+==|[*][^*\n]+[*]|\x60[^\x60\n]+\x60|\[[^\]\n]+\]\(https?:\/\/[^)\s]+\))/g,
    )
    .map((x, i) => {
      if (i % 2 === 0) return x
      if (x[0] === '[')
        return (
          <a
            key={i}
            href={x.slice(x.indexOf('](') + 2, -1)}
            rel="noopener noreferrer"
            target="_blank"
            onClick={(e) => e.stopPropagation()}
          >
            {x.slice(1, x.indexOf(']('))}
          </a>
        )
      const tag = x.startsWith('**')
        ? 'strong'
        : x.startsWith('~~')
          ? 's'
          : x.startsWith('==')
            ? 'mark'
            : x.startsWith('*')
              ? 'em'
              : 'code'
      const n = ['em', 'code'].includes(tag) ? 1 : 2
      return React.createElement(tag, { key: i }, x.slice(n, -n))
    })
}
export function parse(text: string, kind = 'note') {
  const m = text.match(/^(#{1,3}|(?:[-*] )?\[[ xX]?\]|[-*]|>|\d+[.)])\s(.*)$/s)
  if (!m) return { text, kind }
  const t = m[1],
    k =
      t[0] === '#'
        ? 'h' + t.length
        : t.includes('[')
          ? 'todo'
          : t === '>'
            ? 'quote'
            : /^\d/.test(t)
              ? 'number'
              : 'bullet'
  return { kind: k, text: m[2], ...(k === 'todo' ? { done: /x/i.test(t) } : {}) }
}

// Preserve the current task and its metadata. Pasted sibling rows follow
// its complete subtree, so the existing children keep their parent.
export function pasteRows(row: Row, text: string, start: number, end: number) {
  const lines = text.split('\n')
  let first: Row | undefined
  const suffix = row.link ? '' : row.text.slice(end)
  if (!row.link) {
    const initial = lines.shift() ?? ''
    const value = !row.text && row.kind === 'note' ? parse(initial) : { text: row.text.slice(0, start) + initial }
    first = { ...row, ...value, folded: false }
  }
  let level = row.depth
  const inserted = lines.map((line, index) => {
    const indent = (line.match(/^\s*/)?.[0] ?? '').replace(/\t/g, '  ').length
    const canNest = first || index > 0
    level = Math.min(level + Number(!!canNest), row.depth + Math.floor(indent / 2))
    const parsed = parse(line.trimStart())
    return item(parsed.text, parsed.kind, level, parsed)
  })
  const last = inserted[inserted.length - 1]
  const caret = last.text.length
  last.text += suffix
  return { first, inserted, caret }
}
