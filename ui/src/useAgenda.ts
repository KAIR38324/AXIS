import { useEffect, useRef, useState } from 'react'
import { call, subscribe, type Data } from './bridge'
import { request, type DaySettings } from './Calendar'
import { iso, serial } from './axis'
import type { Project } from './TaskTree'

export const agendaFields = {
  project: '所属项目', stage: '所属阶段', baseline: '原始基线', range: '当前排期', delta: '结束日偏差',
  status: '状态', priority: '优先级', owner: '负责人', progress: '完成度',
}
export type AgendaField = keyof typeof agendaFields
export const fieldKeys = Object.keys(agendaFields) as AgendaField[]
export type CustomProperty = { name:string; type:string; value:unknown }
type TaskProperties = {
  stage?: { id:string; name:string; index:number } | null
  priority?: string | null
  custom?: Record<string,CustomProperty>
  start?: string
  end?: string
  baseline?: { start?: string; end?: string }
  delta?: number
  status?: string
  owner?: string
  progress?: number
}
export type Entry = {
  id: string
  project: string
  name: string
  min?: number | null
  minutes?: number
  slots?: [string, string][]
  remaining?: number
  priority?: string
  fields?: TaskProperties
  actual?: { entryId: string; minutes: number }[]
  checked?: boolean
  completed?: boolean
  locked?: boolean
}
type List = { date: string; items: Entry[]; total: number; balances: Entry[] }
type Timer = { state: 'idle' | 'pending' | 'running'; id: string; start: string }
type RawRow = {
  id: string
  kind: string
  text: string
  depth: number
  done?: boolean
  folded?: boolean
  min?: number | null
  actual?: number
  task?: string
}
export type Group = { date: string; project: string; rows: RawRow[] }
export type Row = Omit<RawRow, 'task'> & { link?: string; entry?: Entry }
export type AgendaData = { docs: Record<string, Row[][]>; showDone: boolean; showTime: boolean; fields: AgendaField[]; customFields:string[] }
export type Sheet = {
  data: AgendaData
  projects: Project[]
  settings: DaySettings
  timer: Timer
  revision: number
  balances: Entry[]
  selected: string
  month: string
  raw: Map<string, string>
}
export type Opening = { date: string; seq: number; sheet?: Sheet; error?: string }
const key = (date: string, project: string) => JSON.stringify([date, project])
const options = 'axis:daily:display'
function preferences() {
  let value
  try {
    value = JSON.parse(localStorage.getItem(options) || '{}')
  } catch {
    /* Default to all rows */
  }
  // Upgrade only the previous default. Keep explicit field combinations, including an empty list.
  const oldDefault = !value?.version && JSON.stringify(value?.fields)==='["project","baseline","delta"]'
  const fields: AgendaField[] = Array.isArray(value?.fields) && !oldDefault
    ? fieldKeys.filter(k=>value.fields.includes(k))
    : ['stage','baseline','delta']
  const customFields:string[] = Array.isArray(value?.customFields)
    ? value.customFields.filter((v:unknown)=>typeof v==='string') : []
  return { showDone: value?.showDone !== false, showTime: value?.showTime !== false, fields, customFields }
}
function persistView(data: AgendaData) {
  try {
    const {showDone,showTime,fields,customFields}=data
    localStorage.setItem(options, JSON.stringify({version:2,showDone,showTime,fields,customFields}))
  } catch {
    /* This is a view preference only */
  }
}

export function encode(rows: Row[]): RawRow[] {
  return rows.map((r) => {
    if (r.link) return { id: r.id, task: r.link, kind: 'todo', depth: 0, text: '', folded: !!r.folded }
    const { id, text, depth, kind, done, folded, min, actual } = r
    return {
      id,
      text,
      depth,
      kind,
      folded: !!folded,
      ...(kind === 'todo' ? { done: !!done, ...(min == null ? {} : { min }), actual: actual ?? 0 } : {}),
    }
  })
}
function materialize(entries: Entry[], rows: RawRow[]): Row[] {
  const items = new Map(entries.map((item) => [item.id, item]))
  const used = new Set(rows.map((r) => r.id))
  function linked(entry: Entry, id: string, folded = false): Row {
    return {
      id,
      depth: 0,
      kind: 'todo',
      link: entry.id,
      entry,
      folded,
      text: entry.name || entry.id,
      min: entry.min,
      done: !!entry.checked,
      actual: (entry.actual ?? []).reduce((t, e) => t + e.minutes, 0),
    }
  }
  // If an anchor leaves this date, its handwritten children stay on this date.
  const result: Row[] = []
  let orphan = false
  for (const r of rows) {
    if (!r.depth) orphan = false
    if (r.task) {
      const entry = items.get(r.task)
      if (entry) {
        result.push(linked(entry, r.id, r.folded))
        items.delete(entry.id)
      } else orphan = true
    } else result.push({ ...r, depth: Math.max(0, r.depth - Number(orphan)) })
  }
  for (const entry of items.values()) {
    let id = 'task:' + entry.id
    while (used.has(id)) id = ':' + id
    used.add(id)
    result.push(linked(entry, id))
  }
  return result
}

export function startOfMonth(day: string) {
  return day.slice(0, 7) + '-01'
}
export async function readAgenda(selected: string, month = startOfMonth(selected), tries = 2): Promise<Sheet> {
  const display=preferences()
  const date = iso(serial(month) - ((new Date(month + 'T12:00:00Z').getUTCDay() + 6) % 7))
  const ranges = [{ date, count: 42 }]
  if (selected < date || serial(selected) >= serial(date) + 42) ranges.push({ date: selected, count: 2 })
  const [catalog, settings, timer, ...both] = await Promise.all([
    request('tree.list', { catalog: true }),
    request('day', { date: selected, settings: true }),
    request('timer.resumeCheck'),
    ...ranges.flatMap((a) => [request('agenda', { ...a, properties:true, customFields:display.customFields }), request('outline.get', a)]),
  ])
  const revision = Number(catalog.revision)
  if ([settings, ...both].some((v) => v.revision !== revision)) {
    if (tries) return readAgenda(selected, month, tries - 1)
    throw new Error('工作区正在变化，请稍后重新读取。')
  }
  const projects = catalog.projects as Project[]
  const raw = new Map<string, string>()
  const byDate = new Map<string, RawRow[]>()
  const docs: AgendaData['docs'] = {}
  const keys = [...projects.map((p) => p.id), '']
  let balances: Entry[] = []
  for (let j = 0; j < both.length; j += 2) {
    for (const g of both[j + 1].groups as Group[]) {
      const k = key(g.date, g.project)
      raw.set(k, canonical(g.rows))
      byDate.set(k, g.rows)
    }
    const properties = both[j].properties as Record<string,TaskProperties> | undefined
    for (const day of both[j].days as List[]) {
      if (day.date === selected) balances = day.balances ?? []
      const grouped = new Map<string, Entry[]>()
      for (const row of day.items) {
        const a = grouped.get(row.project) ?? []
        a.push({ ...row, fields:properties?.[row.id] })
        grouped.set(row.project, a)
      }
      docs[day.date] = keys.map((p) => materialize(grouped.get(p) ?? [], byDate.get(key(day.date, p)) ?? []))
    }
  }
  return {
    selected,
    month,
    raw,
    projects,
    revision,
    settings: settings as DaySettings,
    timer: timer as Timer,
    balances,
    data: { docs, ...display },
  }
}
function canonical(rows: RawRow[]) {
  return JSON.stringify(
    rows.map(({ id, kind, text, depth, done, folded, task, min, actual }) => [
      id,
      kind,
      text,
      depth,
      !!done,
      !!folded,
      task,
      min,
      actual ?? 0,
    ]),
  )
}
export function useOpeningDay(active: boolean, date: string, seq: number) {
  const [opening, setOpening] = useState<Opening>()
  useEffect(() => {
    if (!active) {
      setOpening(undefined)
      return
    }
    let live = true
    void readAgenda(date).then(
      (sheet) => {
        if (live) setOpening({ date, seq, sheet })
      },
      (e) => {
        if (live) setOpening({ date, seq, error: (e as Error).message })
      },
    )
    return () => {
      live = false
    }
  }, [active, date, seq])
  return opening?.date === date && opening.seq === seq ? opening : undefined
}

type Edit = { op: string; args: Data; slot: string; key: string; base?: string }
type Direction = 'undo' | 'redo'
export function useAgenda(initial: Sheet, selected: string, month: string) {
  const [sheet, display] = useState(initial)
  const visible = useRef(sheet)
  const [error, fail] = useState('')
  const [saving, setSaving] = useState(false)
  const [loading, setLoading] = useState(false)
  const [retry, readAgain] = useState(0)
  const past = useRef<string[]>([]),
    future = useRef<string[]>([])
  const queue = useRef(new Map<string, Edit>())
  const writing = useRef<Promise<void> | null>(null)
  const version = useRef(initial.revision),
    generation = useRef(0),
    alive = useRef(true)
  const composing = useRef(false)
  const dirty = useRef(false),
    delay = useRef<number | undefined>(undefined),
    remote = useRef(false)
  const route = useRef({ selected, month })
  route.current = { selected, month }
  function show(next: Sheet) {
    visible.current = next
    if (alive.current) display(next)
  }
  function pending(value: boolean) {
    if (dirty.current !== value) {
      dirty.current = value
      if (alive.current) setSaving(value)
      void call('ui.draft', { dirty: value }).catch(() => {})
    }
  }
  async function refresh() {
    if (queue.current.size || writing.current) {
      remote.current = true
      return
    }
    const token = ++generation.current
    const { selected: day, month: m } = route.current
    if (!visible.current.data.docs[day] || visible.current.month !== m) setLoading(true)
    try {
      const next = await readAgenda(day, m)
      if (
        !alive.current ||
        token !== generation.current ||
        day !== route.current.selected ||
        m !== route.current.month
      )
        return
      if (queue.current.size || writing.current) {
        remote.current = true
        return
      }
      if (next.revision < version.current) return
      version.current = next.revision
      show(next)
      fail('')
    } catch (e) {
      if (token === generation.current) fail((e as Error).message)
    } finally {
      if (token === generation.current) setLoading(false)
    }
  }
  function record(res: Data, aligned = true) {
    if (aligned && typeof res.revision === 'number') version.current = res.revision
    if (typeof res.opId === 'string') {
      past.current.push(res.opId)
      if (past.current.length > 64) past.current.shift()
      future.current = []
    }
  }
  function enqueue(slot: string, op: string, args: Data, base?: string) {
    const old = queue.current.get(slot)
    queue.current.set(slot, { op, args, slot, base: old?.base ?? base, key: crypto.randomUUID() })
    pending(true)
  }
  async function writeOne(edit: Edit) {
    const { slot, op, args, key: nonce } = edit
    const send = (revision: number) => call(op, { ...args, revision, key: nonce })
    let res = await send(version.current)
    let aligned = true
    if (res.code === 'CONFLICT' && op === 'outline.save') {
      // Never overwrite an outline edited by a second client. Only rebase a
      // write when the exact source group is unchanged.
      const latest = await request('outline.get', { date: args.date, project: args.project })
      const group = (latest.groups as Group[])[0]
      if (canonical(group?.rows ?? []) !== edit.base)
        throw new Error('这组笔记已被其他客户端修改。请先复制当前输入，再重新读取。')
      // This read validates only this group. The rest of the visible
      // document is still based on the earlier revision. Keep its fence
      // until a complete reread, including for edits queued during retry.
      aligned = false
      remote.current = true
      res = await send(Number(latest.revision))
    }
    if (res.code) throw new Error(String(res.message ?? '保存失败'))
    record(res, aligned)
    if (op === 'outline.save') {
      const base = canonical(args.rows as RawRow[])
      visible.current.raw.set(slot, base)
      const later = queue.current.get(slot)
      if (later) later.base = base
    }
    if (queue.current.get(slot) === edit) queue.current.delete(slot)
  }
  // An IME session may last many seconds. Leave the candidate visible in
  // React, never enqueue a disk write mid-composition or expose it to MCP.
  function composition(active: boolean) {
    if (active === composing.current) return
    composing.current = active
    window.clearTimeout(delay.current)
    if (!active && queue.current.size) delay.current = window.setTimeout(() => void flush().catch(() => {}), 230)
  }
  function flush(): Promise<void> {
    if (composing.current) return Promise.reject(new Error('请先完成输入法选词'))
    window.clearTimeout(delay.current)
    if (writing.current) return writing.current.then(() => (queue.current.size ? flush() : undefined))
    if (!queue.current.size) return Promise.resolve()
    const work = async () => {
      try {
        while (queue.current.size && !composing.current) await writeOne(queue.current.values().next().value!)
        if (queue.current.size) return
        pending(false)
        fail('')
      } catch (e) {
        fail((e as Error).message)
        throw e
      } finally {
        writing.current = null
        if (!queue.current.size && remote.current) {
          remote.current = false
          void refresh()
        }
      }
    }
    writing.current = work()
    return writing.current
  }
  function update(
    f: (rows: Row[][], data: AgendaData) => boolean | void,
    batch = '',
    date = route.current.selected,
  ) {
    const old = visible.current
    if (!old.data.docs[date]) return
    const rows = structuredClone(old.data.docs[date])
    const snapshot = { ...old.data, docs: { ...old.data.docs, [date]: rows } }
    if (f(rows, snapshot) !== false) publish(old, date, snapshot, batch)
  }
  // A normal keystroke copies one row, the enclosing array and the date
  // index. Keep unrelated rows stable so memoized editors can be reused.
  function patchRow(p: number, i: number, props: Partial<Row>, batch = '') {
    const old = visible.current,
      date = route.current.selected
    const previous = old.data.docs[date]
    if (!previous?.[p]?.[i]) return
    const rows = previous.slice()
    rows[p] = previous[p].slice()
    rows[p][i] = { ...rows[p][i], ...props }
    publish(old, date, { ...old.data, docs: { ...old.data.docs, [date]: rows } }, batch)
  }
  function publish(old: Sheet, date: string, snapshot: AgendaData, batch: string) {
    const rows = snapshot.docs[date]
    if (snapshot.showDone !== old.data.showDone || snapshot.showTime !== old.data.showTime ||
      snapshot.fields !== old.data.fields || snapshot.customFields !== old.data.customFields) persistView(snapshot)
    const ids = [...old.projects.map((p) => p.id), '']
    for (const [i, group] of rows.entries()) {
      const before = old.data.docs[date][i],
        project = ids[i]
      if (!project && i !== ids.length - 1) throw new Error('项目范围已变化')
      if (before === group) continue
      const sources = new Map(before.map((row) => [row.link, row]))
      for (const r of group) {
        if (!r.link) continue
        const was = sources.get(r.link)
        if (was && was.done !== r.done)
          enqueue('check:' + date + ':' + r.link, 'daily.check', { date, id: r.link, checked: r.done })
        if (was && was.text !== r.text) enqueue('title:' + r.link, 'rename', { id: r.link, name: r.text.trim() })
      }
      const next = encode(group)
      if (canonical(next) === canonical(encode(before))) continue
      const slot = key(date, project)
      enqueue(slot, 'outline.save', { date, project, rows: next }, old.raw.get(slot) ?? '[]')
    }
    show({ ...old, data: snapshot })
    if (!queue.current.size || composing.current) return
    window.clearTimeout(delay.current)
    delay.current = window.setTimeout(() => void flush().catch(() => {}), batch ? 230 : 0)
  }
  async function run(op: string, args: Data = {}, direction?: Direction) {
    await flush()
    const result = await request(op, { revision: version.current, ...args })
    if (direction) {
      version.current = Number(result.revision)
      const [from, to] = direction === 'undo' ? [past, future] : [future, past]
      from.current.pop()
      to.current.push(String(result.opId))
    } else record(result)
    await refresh()
    return result
  }
  async function undo(redo: boolean) {
    await flush()
    const id = (redo ? future : past).current.at(-1)
    if (id) await run(redo ? 'redo' : 'undo', { opId: id }, redo ? 'redo' : 'undo')
  }
  useEffect(() => {
    alive.current = true
    const off = subscribe((e) => {
      if (e.revision <= version.current) return
      if (queue.current.size || writing.current) {
        remote.current = true
        return
      }
      void refresh()
    })
    return () => {
      off()
      alive.current = false
      generation.current++
      void flush().catch(() => {})
    }
  }, [])
  useEffect(() => {
    if (retry || selected !== visible.current.selected || month !== visible.current.month) {
      void flush()
        .then(refresh)
        .catch(() => {})
    }
  }, [selected, month, retry])
  function discard() {
    if (writing.current) return
    queue.current.clear()
    pending(false)
    fail('')
    readAgain((n) => n + 1)
  }
  return {
    sheet,
    composition,
    currentRevision: () => version.current,
    hasPending: () => !!(queue.current.size || writing.current),
    data: sheet.data,
    update,
    patchRow,
    flush,
    run,
    undo,
    past,
    future,
    saving,
    loading,
    error,
    fail,
    discard,
    refresh,
  }
}
