import { DayLayer, DayNotice, type Notice, useDayMotion } from './DayLayer'
import React, { useState, useEffect, useRef, useLayoutEffect } from 'react'
import { Mark } from './Marks'
import logo from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import word from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-wordmark.svg'
import { useAgenda, encode, type Sheet, type Row, type Group } from './useAgenda'
import { request, Calendar, formatTime } from './Calendar'
import { Hours, AddDaily } from './Today'
import { Preferences } from './Preferences'
import { Approval } from './Approval'
import './DailyOutline.css'

import { I, Btn, Box, Ring, Landscape } from './DayVisuals'
import { flat, inline, live, item, spanOf, uid, parse, pasteRows, type IndexedRow } from './DayText'
import { DayCalendar, local, palette, pad, week, date, month, plus, short, type DayProject } from './DayCalendar'

type DayProps = {
  initial: Sheet
  open: (id: string) => void
  home: () => void
  goProject: (id: string) => void
  startMonth: boolean
  project?: string
}
type Panel = 'calendar' | 'existing' | 'settings' | 'add' | 'help' | 'search' | 'options'
type FormRow = IndexedRow & { projectId: string; day: string }
type Popup =
  | { type: Panel; r?: never; s?: never }
  | { type: 'row'; r: FormRow; x: number; y: number; s?: never }
  | { type: 'transfer' | 'time' | 'hours'; r: FormRow; s?: never }
  | { type: 'more'; s: string; r?: never }
type NoteClock = { id: string; date: string; project: string; start: number }
type Caret = { id: string; pos?: number; end?: number }
export function DailyOutline({ initial, open, home, goProject, startMonth, project }: DayProps) {
  const today = local(new Date())
  const [sel, setSel] = useState(initial.selected),
    [mon, setMon] = useState(initial.month),
    [view, setView] = useState(startMonth ? 'month' : 'day')
  const agenda = useAgenda(initial, sel, mon)
  const { sheet, data, update, flush, run, past, future, saving, loading, error, discard, refresh } = agenda
  const projects: DayProject[] = sheet.projects.map((p, i) => ({
    ...p,
    ...palette[i % 3],
    name: p.name || p.id,
    mark: p.icon || 'launch',
  }))
  const notes = projects.length
  projects.push({ ...palette[3], id: '', name: '随手记录', mark: 'pencil' })
  const ids = projects.map((_, i) => i),
    blank = () => ids.map(() => [])
  const [noteClock, setNoteClock] = useState<NoteClock | null>(null)
  const timer =
    noteClock ??
    (sheet.timer.state === 'running' ? { id: sheet.timer.id, start: Date.parse(sheet.timer.start) } : null)
  const [busy, wait] = useState(false)
  const [scopeId, selectScope] = useState<string | null>(project ?? null)
  const filter = projects.findIndex((p) => p.id === scopeId),
    scope = (p: number) => selectScope(projects[p]?.id ?? null)
  function identity(p: number, id: string, day = sel) {
    return JSON.stringify([day, projects[p].id, id])
  }
  const [fold, collapse] = useState<Record<number, boolean>>({}),
    [active, edit] = useState<string | null>(null),
    [pop, popup] = useState<Popup | null>(null),
    [q, query] = useState('')
  const [hidden, hide] = useState(false),
    [drawer, side] = useState(false),
    [focused, focus] = useState(false),
    [tip, tell] = useState<Notice | null>(null)
  const [now, setNow] = useState(Date.now()),
    [marked, setMarked] = useState(''),
    [spotlight, setSpotlight] = useState('')
  const caret = useRef<Caret | null>(null),
    msg = useRef<number | undefined>(undefined),
    drag = useRef<{ p: number; i: number; key: string } | null>(null)
  const groups = data.docs[sel] || blank(),
    todos = flat(groups, filter),
    done = todos.filter((r) => r.done).length
  const shown = ids.filter((i) => filter === -1 || i === filter),
    d = date(sel),
    mo = date(mon),
    isDay = view === 'day'
  const elapsed = timer ? Math.max(0, Math.floor((now - timer.start) / 1000)) : 0,
    mmss = pad(Math.floor(elapsed / 60)) + ':' + pad(elapsed % 60)
  const total = todos.reduce((s, r) => s + (r.min || 0), 0),
    actual =
      todos.reduce((s, r) => s + (r.actual || 0), 0) +
      (timer && todos.some(ticking) ? Math.floor(elapsed / 60) : 0)
  const { scroller, captureMove } = useDayMotion()
  const report = (text: string, warning = false) => {
    tell({ text, warning })
    clearTimeout(msg.current)
    msg.current = window.setTimeout(() => tell(null), 3650)
  }
  const tasksAt = (s: string) => flat(data.docs[s] || blank(), filter)

  const unapplied = (sheet.balances || []).filter((row) => filter < 0 || projects[filter].id === row.project)
  async function act(action: () => unknown) {
    if (busy) return
    wait(true)
    try {
      await flush()
      await action()
    } catch (e) {
      report(e instanceof Error ? e.message : '操作失败，请重试', true)
    } finally {
      wait(false)
    }
  }
  const leave = (fn: () => void) =>
    act(async () => {
      if (noteClock) await finishNote()
      popup(null)
      fn()
    })
  const undo = (redo = false) => act(() => agenda.undo(!!redo))
  const configure = (type: Panel) => act(() => popup({ type }))
  useEffect(() => () => clearTimeout(msg.current), [])
  useEffect(() => {
    if (!timer) return
    const id = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(id)
  }, [timer?.id])
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.isComposing || document.querySelector('dialog[open]')) return
      let mod = e.ctrlKey || e.metaKey,
        key = e.key.toLowerCase()
      if (e.key === 'Escape') {
        e.preventDefault()
        if (pop) popup(null)
        else if (active) {
          if (document.activeElement instanceof HTMLElement) document.activeElement.blur()
          edit(null)
        } else if (drawer) side(false)
        else if (focused) focus(false)
        else if (q) query('')
        return
      }
      if (mod && key === 'k') {
        e.preventDefault()
        popup({ type: 'search' })
        query('')
      }
      if (mod && (key === 'z' || key === 'y') && !pop) {
        e.preventDefault()
        undo(e.shiftKey || key === 'y')
      }
      if (mod && key === 'n' && !pop) {
        e.preventDefault()
        add(filter < 0 ? notes : filter, 'todo')
      }
    }
    window.addEventListener('keydown', handler)
    return () => window.removeEventListener('keydown', handler)
  })
  useLayoutEffect(() => {
    if (!caret.current) return
    const t = document.getElementById('input-' + caret.current.id)
    if (t instanceof HTMLTextAreaElement) {
      let { pos, end } = caret.current
      t.focus({ preventScroll: true })
      t.setSelectionRange(pos ?? t.value.length, end ?? pos ?? t.value.length)
      t.scrollIntoView({ block: 'nearest' })
      caret.current = null
    }
  })
  useLayoutEffect(() => {
    if (scroller.current) scroller.current.scrollTop = 0
  }, [sel, view, filter])
  function at(id: string, pos?: number, end?: number) {
    caret.current = { id, pos, end }
    edit(id)
    setMarked('')
  }
  async function reveal(s: string, find?: { id: string; p: number }) {
    if (!s || s.length !== 10 || !Number.isFinite(date(s).valueOf())) return
    if (agenda.hasPending()) {
      try {
        await flush()
      } catch {
        return
      }
    }
    setView('day')
    setSel(s)
    setMon(month(s))
    popup(null)
    side(false)
    edit(null)
    collapse({})
    const id = find ? identity(find.p, find.id, s) : ''
    setMarked(id)
    setSpotlight(id)
    if (find) {
      requestAnimationFrame(() =>
        document.getElementById('r-' + id)?.scrollIntoView({
          block: 'center',
          behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth',
        }),
      )
    }
  }
  function choose(p: number) {
    setSpotlight('')
    scope(p === filter ? -1 : p)
    side(false)
    popup(null)
    edit(null)
    collapse({})
  }
  function patch(p: number, i: number, props: Partial<Row>, key?: string) {
    if (props.folded !== undefined) setSpotlight('')
    update((g) => {
      const r = g[p][i]
      if (!r) return false
      Object.assign(r, props)
    }, key)
  }
  function add(p = notes, kind = 'note', idx = -1, nested = false) {
    if (!data.docs[sel]) {
      report('请等清单加载后再添加', true)
      return
    }
    const parent = groups[p][idx]
    const r = item('', kind, parent ? parent.depth + (nested ? 1 : 0) : 0)
    update((g) => {
      if (parent) {
        g[p][idx].folded = false
        g[p].splice(idx + (nested ? 1 : spanOf(g[p], idx)), 0, r)
      } else g[p].push(r)
    })
    if (filter >= 0 && filter !== p) scope(-1)
    setView('day')
    collapse({ ...fold, [p]: false })
    popup(null)
    side(false)
    at(identity(p, r.id), 0)
  }

  async function append(s: string, p: number, row: Row) {
    const project = projects[p].id
    const result = await request('outline.get', { date: s, project })
    if (result.revision !== agenda.currentRevision()) {
      await refresh()
      throw new Error('清单有更新，请再试一次')
    }
    const rows = (result.groups as Group[])[0]?.rows || []
    await run('outline.save', { date: s, project, rows: [...rows, ...encode([row])] })
  }
  function check(s: string, r: IndexedRow) {
    if (s === sel) {
      update((g) => {
        const row = g[r.p]?.find((a) => a.id === r.id)
        if (row) row.done = !row.done
      })
    } else if (r.link) {
      act(() => run('daily.check', { date: s, id: r.link, checked: !r.done }))
    } else {
      const rows = encode(data.docs[s][r.p].map((a) => (a.id === r.id ? { ...a, done: !a.done } : a)))
      act(() => run('outline.save', { date: s, project: projects[r.p].id, rows }))
    }
  }
  function remove(p: number, i: number) {
    const a = groups[p],
      t = a[i]
    if (!t) return
    if (noteClock && ticking({ ...t, p })) {
      report('请先停止计时，再移除待办', true)
      return false
    }
    if (t.link) {
      act(async () => {
        await run('lock', { date: sel, id: t.link, min: 0 })
        popup(null)
        report('已从当天移除，可按 Ctrl Z 撤销')
      })
      return
    }
    update((g) => {
      const count = spanOf(g[p], i)
      g[p].splice(i, 1)
      for (const child of g[p].slice(i, i + count - 1)) child.depth--
    })
    popup(null)
    edit(null)
  }
  function indent(p: number, i: number, dir: number) {
    let a = groups[p],
      r = a[i]
    if (!r || (r.link && dir > 0)) {
      report('项目任务保留在当前层级，可在下方添加子项', true)
      return
    }
    if (dir > 0 && (!i || a[i - 1].depth < r.depth)) {
      report('当前行前面需要一条同级内容', true)
      return
    }
    if (dir < 0 && r.depth === 0) return
    update((g) => {
      const ar = g[p],
        size = spanOf(ar, i),
        parent = ar
          .slice(0, i)
          .reverse()
          .find((x) => x.depth === r.depth)
      if (dir > 0 && parent) parent.folded = false
      for (const x of ar.slice(i, i + size)) x.depth += dir
    })
    popup(null)
  }
  function reorder(p: number, i: number, direction: number) {
    let list = groups[p],
      r = list[i],
      size = spanOf(list, i),
      j = direction < 0 ? i - 1 : i + size
    if (direction < 0) while (j >= 0 && list[j].depth > r.depth) j--
    if (list[j]?.depth !== r.depth) return
    captureMove(document.getElementById('r-' + identity(p, r.id)))
    update((g) => {
      const dest = direction < 0 ? j : i + spanOf(list, j)
      const moved = g[p].splice(i, size)
      g[p].splice(dest, 0, ...moved)
    })
  }
  function endDrag() {
    drag.current = null
    scroller.current?.querySelectorAll('.row.drop').forEach((el) => el.classList.remove('drop'))
  }
  function drop(e: React.DragEvent, p: number, i: number) {
    e.preventDefault()
    const a = drag.current
    endDrag()
    if (!a || a.p !== p || !groups[p][a.i] || identity(p, groups[p][a.i].id) !== a.key) return
    const list = groups[p],
      size = spanOf(list, a.i),
      cur = list[a.i]
    if ((i >= a.i && i < a.i + size) || (cur.link && list[i].depth > 0)) return
    captureMove(document.getElementById('r-' + a.key))
    update((g) => {
      const moved = g[p].splice(a.i, size)
      for (const x of moved) x.depth += list[i].depth - cur.depth
      g[p].splice(i > a.i ? i - size : i, 0, ...moved)
    })
  }
  function change(p: number, i: number, text: string, composing: boolean) {
    const r = groups[p][i]
    const val = composing || r.link ? { text } : parse(text, r.kind)
    if (val.text !== text) at(identity(p, r.id), Math.max(0, val.text.length))
    patch(p, i, val, 'type' + r.id)
  }
  function keys(e: React.KeyboardEvent<HTMLTextAreaElement>, p: number, i: number) {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return
    const a = groups[p],
      r = a[i],
      t = e.currentTarget,
      from = t.selectionStart,
      to = t.selectionEnd,
      mod = e.ctrlKey || e.metaKey
    const k = e.key
    if (mod && ['b', 'i', 'e'].includes(k.toLowerCase())) {
      e.preventDefault()
      const token = { b: '**', i: '*', e: String.fromCharCode(96) }[k.toLowerCase() as 'b' | 'i' | 'e']
      let inside = t.value.slice(from, to),
        b = t.value.slice(0, from),
        z = t.value.slice(to)
      const cancel = b.endsWith(token) && z.startsWith(token)
      patch(p, i, {
        text: cancel ? b.slice(0, -token.length) + inside + z.slice(token.length) : b + token + inside + token + z,
      })
      const delta = cancel ? -token.length : token.length
      at(identity(p, r.id), from + delta, to + delta)
      return
    }
    if (k === 'Tab') {
      e.preventDefault()
      indent(p, i, e.shiftKey ? -1 : 1)
      return
    }
    if (k === 'Enter' && mod) {
      e.preventDefault()
      r.kind === 'todo' ? check(sel, { ...r, p, i }) : patch(p, i, { kind: 'todo', done: false })
      return
    }
    if (k === 'Enter' && !e.shiftKey) {
      e.preventDefault()
      if (!r.text && !r.link) {
        if (r.depth) {
          indent(p, i, -1)
          return
        }
        if (r.kind !== 'note') {
          patch(p, i, { kind: 'note' })
          return
        }
      }
      const size = spanOf(a, i)
      const split = from < r.text.length && !r.link
      const next = item(
        split ? r.text.slice(to) : '',
        ['todo', 'bullet', 'number'].includes(r.kind) && !r.link ? r.kind : 'note',
        r.depth,
      )
      update((g) => {
        if (split) g[p][i].text = r.text.slice(0, from)
        g[p].splice(i + size, 0, next)
      })
      at(identity(p, next.id), 0)
      return
    }
    if (k === 'Backspace' && from === 0 && to === 0 && !r.link) {
      e.preventDefault()
      if (r.depth) {
        indent(p, i, -1)
        return
      }
      if (r.kind !== 'note') {
        patch(p, i, { kind: 'note' })
        return
      }
      if (!r.text) {
        remove(p, i)
        if (a[i - 1]) at(identity(p, a[i - 1].id))
        return
      }
      if (a[i - 1] && !a[i - 1].link) {
        let prev = a[i - 1]
        update((g) => {
          g[p][i - 1].text += r.text
          g[p].splice(i, 1)
        })
        at(identity(p, prev.id), prev.text.length)
      }
    }
    if ((k === 'ArrowUp' || k === 'ArrowDown') && !e.shiftKey) {
      const dir = k === 'ArrowUp' ? -1 : 1
      if (e.altKey) {
        e.preventDefault()
        reorder(p, i, dir)
        return
      }
      if ((dir < 0 && from === 0) || (dir > 0 && to === r.text.length)) {
        const lines = Array.from(document.querySelectorAll<HTMLTextAreaElement>('.dailyDemo .write:not([hidden])'))
        const line = lines[lines.indexOf(t) + dir]
        if (line) {
          e.preventDefault()
          at(line.dataset.id!, dir > 0 ? 0 : undefined)
        }
      }
    }
  }
  function paste(e: React.ClipboardEvent<HTMLTextAreaElement>, p: number, i: number) {
    const text = e.clipboardData?.getData('text/plain')?.replace(/\r\n?/g, '\n')
    if (!text?.includes('\n')) return
    e.preventDefault()
    const a = groups[p],
      r = a[i],
      t = e.currentTarget
    const { first, inserted, caret } = pasteRows(r, text, t.selectionStart, t.selectionEnd)
    update((g) => {
      const rows = g[p]
      const at = i + spanOf(rows, i)
      if (first) rows[i] = first
      rows.splice(at, 0, ...inserted)
    })
    at(identity(p, inserted[inserted.length - 1].id), caret)
  }

  function ticking(row: Row & { p: number }) {
    if (!timer) return false
    return noteClock
      ? noteClock.id === row.id && noteClock.date === sel && noteClock.project === projects[row.p].id
      : timer.id === row.link
  }
  // A handwritten todo does not create a project or a time log. Its timer
  // records actual minutes on the original row, even after a date change.
  async function finishNote() {
    if (!noteClock) return
    const { date, project, id, start } = noteClock
    const minutes = Math.max(0, Math.round((Date.now() - start) / 60000))
    const current = await request('outline.get', { date, project })
    if (current.revision !== agenda.currentRevision()) throw new Error('清单有更新，请再试一次')
    const rows = (current.groups as Group[])[0]?.rows || []
    const row = rows.find((r) => r.id === id && !r.task)
    if (!row || row.kind !== 'todo') {
      setNoteClock(null)
      throw new Error('原待办已变更，本次计时 ' + mmss + ' 未写入')
    }
    if (minutes) {
      row.actual = (row.actual || 0) + minutes
      await run('outline.save', { date, project, rows })
    }
    setNoteClock(null)
  }
  function clock(r?: IndexedRow) {
    act(async () => {
      if (timer) {
        const stop = !r || ticking(r)
        if (noteClock) await finishNote()
        else await run('timer.stop', { id: timer.id })
        if (stop) {
          report('计时已结束，实际投入按分钟记录')
          return
        }
      }
      if (!r) return
      if (r.link) await run('timer.start', { id: r.link })
      else setNoteClock({ id: r.id, date: sel, project: projects[r.p].id, start: Date.now() })
      setNow(Date.now())
    })
  }
  function snapshotRow(row: IndexedRow): FormRow {
    return { ...row, day: sel, projectId: projects[row.p].id }
  }
  function editTime(row: IndexedRow) {
    const r = snapshotRow(row)
    if (r.link) act(() => popup({ type: 'hours', r }))
    else popup({ type: 'time', r })
  }
  function moveTo(p: number, i: number, to: number) {
    const r = groups[p][i]
    act(async () => {
      if (noteClock) await finishNote()
      await run('outline.promote', { date: sel, project: projects[p].id, rowId: r.id, target: projects[to].id })
      scope(-1)
      collapse({})
      reveal(sel, { id: r.id, p: to })
      report('已转为「' + projects[to].name + '」的项目任务')
    })
  }
  function nextDay(r: IndexedRow) {
    act(async () => {
      const date = plus(sel, 1)
      if (r.link) {
        const next = await request('daily', { date, id: r.link })
        if (next.min === 0) throw new Error('次日已设为零分钟或任务已结束，请在任务详情中调整')
        if (!next.checked) await run('daily.check', { id: r.link, date, checked: false })
      } else await append(date, r.p, { ...r, id: uid(), depth: 0, done: false, actual: 0 })
      popup(null)
      report('次日清单已包含这项待办', true)
    })
  }
  function showRowMenu(e: React.MouseEvent, r: IndexedRow) {
    const b = e.currentTarget.getBoundingClientRect()
    popup({
      type: 'row',
      r: snapshotRow(r),
      x: Math.max(10, Math.min(innerWidth - 222, b.right - 190)),
      y: Math.max(10, Math.min(innerHeight - 369, b.bottom + 4)),
    })
  }
  function rowView(r: Row, p: number, i: number, a: Row[]) {
    const domId = identity(p, r.id),
      isEdit = domId === active,
      has = a[i + 1]?.depth > r.depth,
      entry = { ...r, p, i }
    const checked = r.kind === 'todo' && r.done,
      run = ticking(entry)
    const label = r.text || '空白行',
      hint = r.kind === 'todo' ? '输入待办内容…' : '写点什么，或输入 - [ ] 新建待办…'
    return (
      <div
        key={r.id}
        id={'r-' + domId}
        className={[
          'row',
          r.kind,
          isEdit ? 'editing' : '',
          r.link ? 'daily-row linked' : 'local',
          checked ? 'checked' : '',
          marked === domId ? 'found' : '',
        ].join(' ')}
        style={{ '--depth': r.depth } as React.CSSProperties}
        onDragOver={(e) => {
          if (drag.current?.p === p) {
            e.preventDefault()
            e.currentTarget.classList.add('drop')
          }
        }}
        onDragLeave={(e) => {
          if (!(e.relatedTarget instanceof Node && e.currentTarget.contains(e.relatedTarget)))
            e.currentTarget.classList.remove('drop')
        }}
        onDrop={(e) => drop(e, p, i)}
      >
        <div className="guide" aria-hidden="true" />
        <button
          className="handle"
          title="拖动排序，点击打开选项"
          aria-label={'行选项 ' + label}
          draggable
          onDragStart={(e) => {
            drag.current = { p, i, key: domId }
            e.dataTransfer.setData('text/plain', label)
            e.dataTransfer.effectAllowed = 'move'
          }}
          onDragEnd={endDrag}
          onClick={(e) => showRowMenu(e, entry)}
        >
          <I n="dots" s={15} />
        </button>
        {has ? (
          <Btn
            cn={'twist ' + (r.folded ? 'closed' : '')}
            n="down"
            t={(r.folded ? '展开 ' : '折叠 ') + label}
            s={14}
            onClick={() => patch(p, i, { folded: !r.folded })}
          />
        ) : (
          <span className="gap" />
        )}
        {r.kind === 'todo' ? (
          <span className="checkGroup">
            <Box r={entry} on={() => check(sel, entry)} />
            {r.link && (
              <Btn
                n="arrow"
                s={14}
                t={'打开详情 ' + label}
                cn="detailsLink"
                onClick={() => leave(() => open(r.link!))}
              />
            )}
          </span>
        ) : r.kind === 'bullet' ? (
          <span className="bulletMark" />
        ) : r.kind === 'number' ? (
          <span className="numberMark">
            {a.slice(0, i + 1).filter((x) => x.depth === r.depth && x.kind === 'number').length}.
          </span>
        ) : null}
        <div className="writing">
          <div className="display" aria-hidden="true">
            {r.text ? isEdit ? live(r.text) : inline(r.text) : <span className="placeholder">{hint}</span>}
            {r.text.endsWith('\n') ? ' ' : ''}
          </div>
          <textarea
            id={'input-' + domId}
            className="write"
            spellCheck={false}
            value={r.text}
            data-id={domId}
            aria-label={r.link ? '项目任务 ' + label : '大纲行 ' + label}
            onCompositionStart={() => agenda.composition(true)}
            onCompositionEnd={() => agenda.composition(false)}
            onChange={(e) => change(p, i, e.target.value, (e.nativeEvent as InputEvent).isComposing)}
            onKeyDown={(e) => keys(e, p, i)}
            onPaste={(e) => paste(e, p, i)}
            onFocus={() => {
              edit(domId)
              setMarked('')
            }}
            onBlur={() => {
              agenda.composition(false)
              edit((v) => (v === domId ? null : v))
            }}
          />
        </div>
        {has && r.folded && (
          <button className="foldnum" onClick={() => patch(p, i, { folded: false })}>
            {spanOf(a, i) - 1} 项
          </button>
        )}

        {!!r.entry?.slots?.length && (
          <button className="scheduled" onClick={() => editTime(entry)}>
            {r.entry.slots.map(([a, b]) => a + '–' + b).join(' · ')}
            {!!r.entry.remaining && ' · 未指定时段 ' + formatTime(r.entry.remaining)}
          </button>
        )}
        <div className="actions">
          <Btn cn="extra" n="add" t={'添加子项 ' + label} s={16} onClick={() => add(p, 'note', i, true)} />
          {r.kind === 'todo' && (r.link || r.min != null || run || !!r.actual) && data.showTime && (
            <>
              <button
                data-testid={r.link ? 'hours-' + r.link : undefined}
                className={'estimate ' + (r.min == null ? 'none' : '')}
                title={'编辑工时 · ' + label}
                onClick={() => editTime(entry)}
              >
                {r.min != null && <I n="clock" s={14} />}
                {short(r.min)}
              </button>
              {(r.actual ?? 0) > 0 && (
                <button
                  data-testid={r.link ? 'actual-' + r.link : undefined}
                  className="actual"
                  title="实际投入"
                  onClick={() => editTime(entry)}
                >
                  <I n="timer" s={13} />
                  {short(r.actual)}
                </button>
              )}
              <Btn
                aria-pressed={!!run}
                disabled={busy || sheet.timer.state === 'pending'}
                data-testid={r.link ? 'timer-' + r.link : undefined}
                n={run ? 'stop' : 'play'}
                t={(run ? '停止计时 ' : '开始计时 ') + label}
                cn={'runbtn ' + (run ? 'running' : '')}
                s={15}
                onClick={() => clock(entry)}
              >
                {run ? mmss : null}
              </Btn>
            </>
          )}
          <Btn cn="more" n="more" s={16} t={'更多 ' + label} onClick={(e) => showRowMenu(e, entry)} />
        </div>
      </div>
    )
  }

  function section(p: number) {
    const project = projects[p],
      a = groups[p]
    if (!a?.length && p !== notes && filter !== p) return null
    const list = a.filter((r) => r.kind === 'todo' && r.text.trim())
    // Reveal only the path to the match. Searching must not persist a fold change.
    const path = new Set<number>()
    if (spotlight) {
      const match = a.findIndex((r) => identity(p, r.id) === spotlight)
      if (match >= 0) {
        path.add(match)
        let depth = a[match].depth
        for (let i = match - 1; i >= 0 && depth > 0; i--) {
          if (a[i].depth < depth) {
            path.add(i)
            depth = a[i].depth
          }
        }
      }
    }
    let skip = -1
    return (
      <section
        key={project.id}
        className={'group ' + (p === notes ? 'jot' : '')}
        style={{ '--accent': project.color, '--tone': project.dark, '--tint': project.bg } as React.CSSProperties}
      >
        <div className="groupHead">
          <button
            className="groupToggle"
            aria-expanded={!fold[p]}
            onClick={() => collapse({ ...fold, [p]: !fold[p] })}
          >
            <span className={'caret ' + (fold[p] ? 'closed' : '')}>
              <I n="down" s={15} />
            </span>
            {p === notes ? (
              <span className="noteIcon">
                <I n="writing" s={18} />
              </span>
            ) : (
              <Mark id={project.mark} size={24} />
            )}
            <h2>{project.name}</h2>
            {!!list.length && (
              <span className="counts">
                {list.filter((r) => r.done).length} / {list.length}
              </span>
            )}
          </button>
          <span className="rule" />
          <Btn
            n="add"
            t={'在' + project.name + '中添加一行'}
            onClick={() => add(p, p === notes ? 'note' : 'todo')}
          />
        </div>
        {!fold[p] && (
          <div className="rows">
            {a.map((r, i) => {
              if (i < skip) return null
              if (path.has(i)) return rowView(r.folded ? { ...r, folded: false } : r, p, i, a)
              if (r.folded) skip = i + spanOf(a, i)
              if (
                !data.showDone &&
                r.kind === 'todo' &&
                r.done &&
                !a.slice(i + 1, i + spanOf(a, i)).some((t) => !t.done)
              )
                return null
              return rowView(r, p, i, a)
            })}
            {(p === notes || !a.length || filter === p) && (
              <button className="blank" onClick={() => add(p)}>
                <I n="add" s={15} />
                {p === notes ? '写下想法或待办…' : '添加一行…'}
              </button>
            )}
          </div>
        )}
      </section>
    )
  }
  function cycle(n: number) {
    if (isDay) reveal(plus(sel, n))
    else setMon(month(mon, n))
  }
  function calendar(small = false) {
    return (
      <DayCalendar
        {...{ small, mon, sel, today, filter, notes, projects, data, check, reveal }}
        more={(s) => popup({ type: 'more', s })}
      />
    )
  }
  function headings() {
    const matches = Object.keys(data.docs)
      .sort(
        (a, b) =>
          Math.abs(date(a).getTime() - date(today).getTime()) -
          Math.abs(date(b).getTime() - date(today).getTime()),
      )
      .flatMap((s) => data.docs[s].flatMap((a, p) => a.map((r) => ({ ...r, p, s }))))
      .filter((r) => r.text && r.text.toLowerCase().includes(q.trim().toLowerCase()))
      .slice(0, 45)
    return (
      <>
        <input
          className="find"
          placeholder="搜索任务和笔记"
          aria-label="搜索任务和笔记"
          data-initial-focus=""
          value={q}
          onChange={(e) => query(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && matches.length && !e.nativeEvent.isComposing) {
              e.preventDefault()
              scope(-1)
              reveal(matches[0].s, matches[0])
            }
          }}
        />
        <div className="matches">
          {matches.length === 0 ? (
            <p>没有匹配的内容</p>
          ) : (
            matches.map((r) => (
              <button
                key={r.s + '-' + r.p + '-' + r.id}
                onClick={() => {
                  scope(-1)
                  reveal(r.s, r)
                }}
              >
                {r.p === notes ? <I n="writing" s={20} /> : <Mark id={projects[r.p].mark} size={23} />}
                <span>{inline(r.text)}</span>
                <small>{r.s === today ? '今天' : r.s.slice(5).replace('-', '/')}</small>
              </button>
            ))
          )}
        </div>
      </>
    )
  }
  function modal() {
    if (!pop) return
    // An external edit may insert a sibling, remove a project, or change the
    // target while a form has focus. Never apply an old list index to new rows.
    const saved = pop.r
    const p = saved ? projects.findIndex((project) => project.id === saved.projectId) : -1
    const i = saved ? (groups[p]?.findIndex((row) => row.id === saved.id) ?? -1) : -1
    const current = groups[p]?.[i]
    const stale =
      saved &&
      (!current ||
        saved.day !== sel ||
        current.text !== saved.text ||
        current.link !== saved.link ||
        current.kind !== saved.kind ||
        current.min !== saved.min ||
        current.actual !== saved.actual ||
        !!current.done !== !!saved.done)
    const resolved = pop.r ? { ...pop, r: { ...pop.r, p, i } } : pop
    const { type, r, s } = resolved,
      close = () => popup(null)

    const closed = () => {
      close()
      void refresh()
    }
    const conflict = '这条记录已经修改或移除。请保留你的输入并重新打开。'
    if (stale && type !== 'time')
      return (
        <DayLayer key="stale" title="记录已变更" close={close}>
          <section className="dialog" data-motion-panel="">
            <p role="alert">{conflict}</p>
            <button onClick={close}>关闭</button>
          </section>
        </DayLayer>
      )
    if (type === 'hours')
      return r.entry ? <Hours row={r.entry} date={sel} revision={sheet.revision} close={closed} /> : null
    if (type === 'calendar') return <Calendar date={sel} settings={sheet.settings} close={closed} />
    if (type === 'existing')
      return <AddDaily date={sel} project={projects[filter]?.id || ''} revision={sheet.revision} close={closed} />
    const heading = {
      row: '行选项',
      help: '大纲快捷键',
      time: '当天工时',
      settings: '显示与偏好',
      transfer: '转为项目任务',
      search: '搜索',
      more: s && date(s).getMonth() + 1 + ' 月 ' + date(s).getDate() + ' 日',
      options: '大纲选项',
      add: '添加待办',
    }[type]
    return (
      <DayLayer key={type} title={heading || '每日大纲'} menu={type === 'row' || type === 'options'} close={close}>
        {type === 'row' ? (
          <div className="popover" role="menu" data-motion-panel="" style={{ top: resolved.y, left: resolved.x }}>
            {r.link && (
              <button onClick={() => leave(() => open(r.link!))}>
                <I n="arrow" />
                打开任务详情
              </button>
            )}
            <button onClick={() => add(r.p, 'note', r.i, true)}>
              <I n="child" />
              添加子项
            </button>
            <button onClick={() => add(r.p, 'todo', r.i)}>
              <I n="square" />
              在下方添加待办
            </button>
            {!r.link && (
              <button
                onClick={() => {
                  patch(r.p, r.i, { kind: r.kind === 'todo' ? 'note' : 'todo', done: false })
                  close()
                }}
              >
                <I n="writing" />
                {r.kind === 'todo' ? '转为普通笔记' : '转为待办'}
              </button>
            )}
            {!r.link && (
              <button disabled={!r.text.trim() || !notes} onClick={() => popup({ type: 'transfer', r })}>
                <I n="layers" />
                转为项目任务
              </button>
            )}
            {!r.link && (
              <div className="duo">
                <button
                  disabled={!r.i || groups[r.p][r.i - 1]?.depth < r.depth}
                  onClick={() => indent(r.p, r.i, 1)}
                >
                  <I n="indent" />
                  缩进
                </button>
                <button disabled={!r.depth} onClick={() => indent(r.p, r.i, -1)}>
                  <I n="outdent" />
                  提级
                </button>
              </div>
            )}
            {r.kind === 'todo' && (
              <>
                <button onClick={() => editTime(r)}>
                  <I n="clock" />
                  编辑当天工时
                </button>
                <button
                  disabled={busy || sheet.timer.state === 'pending'}
                  onClick={() => {
                    clock(r)
                    close()
                  }}
                >
                  <I n="timer" />
                  {ticking(r) ? '停止计时' : '开始计时'}
                </button>
                <button onClick={() => nextDay(r)}>
                  <I n="calendar" />
                  也安排到次日
                </button>
              </>
            )}
            <hr />
            <button
              className="danger"
              onClick={() => {
                if (remove(r.p, r.i) === false) return
                if (!r.link) report('已从当天移除，可按 Ctrl Z 撤销')
              }}
            >
              <I n="trash" />
              从当天移除
            </button>
          </div>
        ) : type === 'options' ? (
          <div className="popover options" role="menu" data-motion-panel="">
            <button
              onClick={() => {
                setView('day')
                collapse(shown.every((p) => fold[p]) ? {} : Object.fromEntries(ids.map((i) => [i, true])))
                close()
              }}
            >
              <I n="fold" />
              {shown.every((p) => fold[p]) ? '全部展开' : '全部折叠'}
            </button>
            <button onClick={() => configure('existing')}>
              <I n="add" />
              加入已有任务
            </button>
            <button onClick={() => configure('calendar')}>
              <I n="calendar" />
              工作日历
            </button>
            <button
              onClick={() => {
                update((_, x) => {
                  x.showDone = !x.showDone
                })
                close()
              }}
            >
              <I n="eye" />
              {data.showDone ? '隐藏已完成' : '显示已完成'}
            </button>
            <button
              onClick={() => {
                popup({ type: 'settings' })
              }}
            >
              <I n="sliders" />
              显示与偏好
            </button>
            <button
              onClick={() => {
                focus(!focused)
                close()
              }}
            >
              <I n="focus" />
              {focused ? '退出专注' : '专注模式'}
            </button>
            <hr />
            <button onClick={() => popup({ type: 'help' })}>
              <I n="keyboard" />
              大纲快捷键
            </button>
          </div>
        ) : (
          <section className={'dialog ' + type} data-motion-panel="">
            <header>
              <h2>{heading}</h2>
              <Btn n="close" t="关闭" onClick={close} />
            </header>
            {type === 'search' && headings()}
            {type === 'help' && (
              <>
                <div className="keys">
                  {[
                    ['新增同级行', 'Enter'],
                    ['缩进 / 提一级', 'Tab', 'Shift Tab'],
                    ['行内换行', 'Shift Enter'],
                    ['上移 / 下移整组', 'Alt ↑', 'Alt ↓'],
                    ['勾选或转为待办', 'Ctrl Enter'],
                    ['加粗 / 斜体 / 行内代码', 'Ctrl B', 'Ctrl I', 'Ctrl E'],
                    ['查找任务与笔记', 'Ctrl K'],
                    ['撤销 / 重做', 'Ctrl Z', 'Ctrl Y'],
                  ].map(([label, ...t]) => (
                    <div key={label}>
                      <span>{label}</span>
                      {t.map((k) => (
                        <kbd key={k}>{k}</kbd>
                      ))}
                    </div>
                  ))}
                </div>
                <p>输入下列标记后按空格即可转换。点击文字编辑，点击其他位置查看排版。</p>
                <div className="tokens">
                  {[
                    ['#', '标题'],
                    ['-', '列表'],
                    ['- [ ]', '待办'],
                    ['>', '引用'],
                    ['1.', '编号'],
                    ['**文字**', '加粗'],
                    ['==文字==', '高亮'],
                    ['~~文字~~', '删除线'],
                  ].map(([k, label]) => (
                    <span key={k}>
                      <code>{k}</code>
                      {label}
                    </span>
                  ))}
                </div>
              </>
            )}
            {type === 'time' && (
              <form
                onSubmit={(e) => {
                  e.preventDefault()
                  const f = new FormData(e.currentTarget)
                  if (stale) return
                  if (f.get('min') !== '' && Number(f.get('min')) === 0) {
                    if (remove(r.p, r.i) === false) return
                    report('已从当天清单移除，可用 Ctrl Z 撤销')
                  } else {
                    patch(r.p, r.i, {
                      min: f.get('min') === '' ? null : Number(f.get('min')),
                      actual: Number(f.get('actual')),
                    })
                    close()
                    report('当天工时已更新')
                  }
                }}
              >
                <p>{r.text}</p>
                {stale && <p role="alert">{conflict}</p>}
                <div className="fields">
                  <label>
                    预计投入（分钟）
                    <input
                      type="number"
                      name="min"
                      data-initial-focus=""
                      min="0"
                      placeholder="未估时"
                      defaultValue={r.min ?? ''}
                    />
                  </label>
                  <label>
                    实际投入（分钟）
                    <input type="number" name="actual" min="0" placeholder="0" defaultValue={r.actual ?? ''} />
                  </label>
                </div>
                <p>留空表示未估时，待办仍会显示。设置为 0 分钟会从当天清单移除，可用撤销还原。</p>
                <footer>
                  <button type="button" onClick={close}>
                    取消
                  </button>
                  <button className="primary">保存</button>
                </footer>
              </form>
            )}
            {type === 'settings' && (
              <form
                onSubmit={(e) => {
                  e.preventDefault()
                  let f = new FormData(e.currentTarget)
                  update((_, v) => {
                    v.showDone = f.has('done')
                    v.showTime = f.has('hours')
                  })
                  close()
                  report('显示偏好已更新')
                }}
              >
                <label>
                  显示已完成的待办
                  <input type="checkbox" name="done" defaultChecked={data.showDone} />
                </label>
                <label>
                  显示清单工时和计时按钮
                  <input type="checkbox" name="hours" defaultChecked={data.showTime} />
                </label>
                <footer>
                  <button type="button" onClick={() => configure('calendar')}>
                    工作日历
                  </button>
                  <button className="primary">保存</button>
                </footer>
              </form>
            )}
            {type === 'transfer' && (
              <>
                <p>选择所属项目，保留该条目的子项和笔记。</p>
                <div className="matches">
                  {projects.slice(0, notes).map((x, p) => (
                    <button key={p} onClick={() => moveTo(r.p, r.i, p)}>
                      <Mark id={x.mark} size={27} />
                      {x.name}
                      <I n="right" />
                    </button>
                  ))}
                </div>
              </>
            )}
            {type === 'more' && (
              <>
                <div className="matches">
                  {tasksAt(s)
                    .filter((t) => data.showDone || !t.done)
                    .map((row) => (
                      <div className="eventRow" key={row.p + '-' + row.id}>
                        <Box r={row} on={() => check(s, row)} />
                        <button onClick={() => reveal(s, row)}>{row.text}</button>
                        <small>{short(row.min)}</small>
                      </div>
                    ))}
                </div>
                <footer>
                  <button className="primary" onClick={() => reveal(s)}>
                    打开每日大纲
                    <I n="arrow" />
                  </button>
                </footer>
              </>
            )}
            {type === 'add' && (
              <form
                onSubmit={(e) => {
                  e.preventDefault()
                  let f = new FormData(e.currentTarget),
                    s = String(f.get('day')),
                    p = projects.findIndex((x) => x.id === f.get('project')),
                    str = String(f.get('text')).trim()
                  if (!str) return
                  if (p < 0) {
                    report('原项目已移除，请选择其他项目', true)
                    return
                  }
                  const min = f.get('min') === '' ? null : Number(f.get('min'))

                  act(async () => {
                    if (p === notes) {
                      const row = item(str, 'todo', 0, { min })
                      if (s === sel && data.docs[sel]) {
                        update((g) => {
                          g[p].push(row)
                        })
                        await flush()
                      } else await append(s, p, row)
                    } else {
                      const task = await run('task.create', {
                        name: str,
                        project: projects[p].id,
                        start: s,
                        end: s,
                      })
                      if (min != null) {
                        try {
                          await run('lock', { date: s, id: task.id, min })
                        } catch {
                          close()
                          throw new Error('已添加任务，工时未保存。请点击任务右侧的工时重新分配。')
                        }
                      }
                    }
                    if (p !== filter) scope(-1)
                    if (isDay) reveal(s)
                    else {
                      setMon(month(s))
                      setSel(s)
                      close()
                    }
                    report('已添加待办')
                  })
                }}
              >
                <input
                  name="text"
                  className="find"
                  data-axis-draft=""
                  aria-label="待办名称"
                  placeholder="需要做什么？"
                  required
                  pattern=".*\S.*"
                  data-initial-focus=""
                />
                <label>
                  所属项目
                  <select name="project" defaultValue={projects[filter]?.id ?? ''}>
                    {[notes, ...ids.slice(0, notes)].map((p) => (
                      <option key={projects[p].id} value={projects[p].id}>
                        {p === notes ? '仅当天 · 随手记录' : projects[p].name}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  日期
                  <input name="day" required type="date" defaultValue={isDay || month(sel) === mon ? sel : mon} />
                </label>
                <label>
                  预计投入（分钟）
                  <input name="min" aria-label="预计投入" type="number" min="1" placeholder="未估时" />
                </label>
                <footer>
                  <button type="button" onClick={close}>
                    取消
                  </button>
                  <button className="primary">
                    <I n="add" />
                    添加待办
                  </button>
                </footer>
              </form>
            )}
          </section>
        )}
        {tip && <DayNotice key={tip.text} notice={tip} />}
      </DayLayer>
    )
  }

  useLayoutEffect(() => {
    const viewport = scroller.current
    if (!viewport) return
    if (isDay) {
      viewport.scrollLeft = 0
      return
    }
    function align() {
      const col = viewport?.querySelector<HTMLElement>('.cell.selected')
      if (!viewport || !col || viewport.scrollWidth <= viewport.clientWidth) return
      const bounds = col.getBoundingClientRect(),
        frame = viewport.getBoundingClientRect()
      if (bounds.left < frame.left || bounds.right > frame.right)
        viewport.scrollLeft += bounds.left - frame.left + (bounds.width - viewport.clientWidth) / 2
    }
    align()
    const observer = new ResizeObserver(align)
    observer.observe(viewport)
    return () => observer.disconnect()
  }, [view, mon, sel])
  const labelMonth = mo.getFullYear() + ' 年 ' + (mo.getMonth() + 1) + ' 月'
  const showSearch = () => {
    query('')
    popup({ type: 'search' })
  }
  const tweak = () => popup({ type: 'settings' })
  function all() {
    choose(-1)
    reveal(today)
  }
  function toggle() {
    if (matchMedia('(max-width:860px)').matches) side(!drawer)
    else hide(!hidden)
  }
  const groupsForDate = flat(groups)
  return (
    <div
      data-axis-ready="true"
      className={
        'axis-shell dailyDemo ' +
        (hidden ? 'hiddenSidebar ' : '') +
        (drawer ? 'drawer ' : '') +
        (focused ? 'focused' : '')
      }
    >
      {(saving || busy || noteClock) && <input type="hidden" data-axis-draft="" value="saving" readOnly />}
      {drawer && <div className="backdrop" onClick={() => side(false)} />}
      <div className="axis-nav">
        <nav className="axis-rail" aria-label="项目范围">
          <button className="axis-brand" title="返回开始页" aria-label="开始" onClick={() => leave(home)}>
            <img width="34" src={logo} alt="AXIS" />
          </button>
          {projects.slice(0, notes).map((p, i) => (
            <button
              key={i}
              title={p.name}
              aria-label={p.name}
              className="axis-space"
              aria-pressed={filter === i}
              onClick={() => choose(i)}
            >
              <Mark id={p.mark} size={43} />
            </button>
          ))}
          <button
            className="axis-space overview"
            title="查看全部项目"
            aria-pressed={filter === -1}
            onClick={() => choose(-1)}
          >
            <I n="layers" s={20} />
          </button>
          <button
            className="axis-space backChart"
            title="甘特图"
            aria-label="甘特图"
            onClick={() => leave(() => goProject(projects[filter]?.id || ''))}
          >
            <I n="chart" s={20} />
          </button>
          <div className="rail-bottom">
            <Btn n="keyboard" t="大纲快捷键" s={19} onClick={() => popup({ type: 'help' })} />
            <div className="axis-gear" title="设置">
              <I n="settings" s={19} />
              <Preferences />
            </div>
          </div>
        </nav>
        <aside>
          <div className="axis-logo">
            <img width="61" src={word} alt="AXIS" />
            <Btn n="panel" t="收起侧栏" onClick={toggle} />
          </div>
          <div className="side-body">
            <button className="axis-search" aria-label="搜索任务" onClick={showSearch}>
              <I n="search" s={16} />
              <span>搜索任务</span>
              <kbd>Ctrl K</kbd>
            </button>
            <button className="daySide" aria-label="我的一天" onClick={all}>
              <I n="sun" s={18} />
              我的一天<span>{tasksAt(today).filter((x) => !x.done).length}</span>
            </button>
            <div className="minihead">
              <button title="打开月历" onClick={() => setView('month')}>
                {labelMonth}
              </button>
              <Btn t="上个月" n="left" s={15} onClick={() => setMon(month(mon, -1))} />
              <Btn t="下个月" n="right" s={15} onClick={() => setMon(month(mon, 1))} />
            </div>
            {calendar(true)}
            <div className="projectHead">
              项目筛选{filter !== -1 && <button onClick={() => choose(-1)}>全部</button>}
            </div>
            {projects.map((p, i) => (
              <button className="projectSide" key={i} aria-pressed={filter === i} onClick={() => choose(i)}>
                <i style={{ background: p.color }} />
                {p.name}
                <span>{groupsForDate.filter((t) => t.p === i && !t.done).length || ''}</span>
              </button>
            ))}
          </div>
          <div className="axis-profile">
            <div className="avatar">
              K<i />
            </div>
            <div>
              KAIR<small>个人工作区</small>
            </div>
            <Btn t="显示与偏好" n="sliders" onClick={tweak} />
          </div>
        </aside>
      </div>
      <main className="axis-work">
        <header className="axis-top">
          <Btn
            n={focused ? 'focus' : 'panel'}
            cn="toggle"
            t={focused ? '退出专注' : '展开侧栏'}
            onClick={() => (focused ? focus(false) : toggle())}
          />
          <div className="title">
            <span>
              <I n="sun" s={19} />
            </span>
            <h1>我的一天</h1>
          </div>
          <div className="switch" aria-label="切换视图" data-month={!isDay}>
            <button
              aria-pressed={isDay}
              onClick={() => {
                setView('day')
                setMon(month(sel))
                setMarked('')
              }}
            >
              <I n="list" s={16} />
              每日大纲
            </button>
            <button
              aria-pressed={!isDay}
              onClick={() => {
                setView('month')
                setMon(month(sel))
              }}
            >
              <I n="calendar" s={16} />
              月历
            </button>
          </div>
          <div className="topBtns">
            <Approval />
            <Btn n="search" cn="mobileSearch" t="搜索任务和笔记" onClick={showSearch} />
            <button className="primary addmain" onClick={() => popup({ type: 'add' })} aria-label="添加待办">
              <I n="add" s={18} />
              <span>添加待办</span>
            </button>
            <Btn t="更多选项" n="more" s={18} onClick={() => popup({ type: 'options' })} />
          </div>
        </header>
        <div className={'personal day-scroll viewport ' + (!isDay ? 'monthly' : '')} ref={scroller}>
          {isDay ? (
            <div className="paper" key="day">
              <div className="banner">
                <Landscape />
                <div className="dayline" key={sel}>
                  <h2 className="pickDate">
                    <input
                      aria-label="清单日期"
                      type="date"
                      value={sel}
                      onChange={(e) => {
                        if (e.target.value) reveal(e.target.value)
                      }}
                    />
                    {d.getMonth() + 1} 月 {d.getDate()} 日
                  </h2>
                  <strong>星期{week[(d.getDay() + 6) % 7]}</strong>
                  <button
                    className={'todayBtn ' + (sel === today ? 'here' : '')}
                    onClick={() => reveal(today)}
                    title="回到今天"
                  >
                    {sel === today ? '今天' : '回到今天'}
                  </button>
                  <div className="arrows">
                    <Btn t="前一天" n="left" s={16} onClick={() => cycle(-1)} />
                    <Btn t="后一天" n="right" s={16} onClick={() => cycle(1)} />
                  </div>
                </div>
                <div className="metrics">
                  <span>
                    <Ring done={done} total={todos.length} />
                    已完成{' '}
                    <b>
                      {done}/{todos.length}
                    </b>
                  </span>
                  <span title="未估时待办不计入预计投入">
                    <I n="clock" s={16} />
                    预计 <b data-testid="planned">{short(total)}</b>
                  </span>
                  <button
                    aria-label="工作日历"
                    disabled={sheet.selected !== sel}
                    onClick={() => configure('calendar')}
                  >
                    <I n="calendar" s={16} />
                    可用 <b data-testid="available">{formatTime(sheet.settings.available)}</b>
                  </button>
                  <span>
                    <I n="timer" s={16} />
                    实际 <b>{short(actual)}</b>
                  </span>
                </div>
              </div>
              <div className="pageBody" key={sel + '-' + filter}>
                {sheet.timer.state === 'pending' && (
                  <form
                    className="timer-resume"
                    onSubmit={(e) => {
                      e.preventDefault()
                      const date = new Date(String(new FormData(e.currentTarget).get('at')))
                      void act(() =>
                        run('timer.stop', { confirm: true, id: sheet.timer.id, at: date.toISOString() }),
                      )
                    }}
                  >
                    上次计时尚未结束，请核对结束时间。
                    <input name="at" type="datetime-local" aria-label="实际结束时间" required />
                    <button disabled={busy}>确认结束</button>
                  </form>
                )}
                {filter !== -1 && (
                  <button className="filterTag" onClick={() => scope(-1)}>
                    {projects[filter].name}
                    <I n="close" s={14} />
                  </button>
                )}
                {data.docs[sel] && !groups.slice(0, notes).some((x) => x.length) && filter === -1 && (
                  <div className="emptyDay empty">
                    <Mark id="coffee" size={38} />
                    <span>当天没有安排</span>
                    <button onClick={() => popup({ type: 'add' })}>
                      <I n="add" />
                      添加待办
                    </button>
                  </div>
                )}
                {!data.docs[sel] ? <p role="status">正在读取当天清单…</p> : shown.map(section)}
                {!!unapplied.length && (
                  <section className="balances">
                    <h3>未分配 · {formatTime(unapplied.reduce((a, r) => a + Number(r.minutes), 0))}</h3>
                    {unapplied.map((r) => (
                      <button key={r.id} onClick={() => leave(() => open(r.id))}>
                        {r.name} · {formatTime(r.minutes)}
                      </button>
                    ))}
                  </section>
                )}
              </div>
            </div>
          ) : (
            <div className="monthPage" key="month">
              <div className="monthtop">
                <h2>{labelMonth}</h2>
                <Btn n="left" t="上月" onClick={() => cycle(-1)} />
                <Btn n="right" t="下月" onClick={() => cycle(1)} />
                <button
                  className="todayBtn"
                  onClick={() => {
                    setSel(today)
                    setMon(month(today))
                  }}
                >
                  今天
                </button>
                <div className="legend">
                  {shown.map((p) => (
                    <button key={p} onClick={() => choose(p)}>
                      <i style={{ background: projects[p].color }} />
                      {projects[p].name}
                    </button>
                  ))}
                </div>
                {filter >= 0 && (
                  <button className="filterTag" onClick={() => scope(-1)}>
                    清除筛选
                    <I n="close" s={14} />
                  </button>
                )}
              </div>
              {calendar()}
            </div>
          )}
        </div>
        <footer className="bottom">
          {error ? (
            <div className="saveError" role="alert">
              {error}
              <button onClick={() => act(refresh)}>重试</button>
              {saving && <button onClick={discard}>放弃本地修改</button>}
            </div>
          ) : (
            <span>
              <I n="cloud" s={16} />
              {saving ? '正在保存…' : loading ? '正在同步…' : '已保存到本地'}
            </span>
          )}
          {timer && (
            <button className="ongoing" onClick={() => clock()}>
              <I n="stop" s={13} />
              {mmss} · 停止计时
            </button>
          )}
          <div className="end">
            <Btn n="undo" t="撤销 Ctrl Z" s={16} disabled={!past.current.length} onClick={() => undo()} />
            <Btn n="redo" t="重做 Ctrl Y" s={16} disabled={!future.current.length} onClick={() => undo(true)} />
            <i />
            <button
              className="hotkeys"
              aria-label="快捷键"
              title="大纲快捷键"
              onClick={() => popup({ type: 'help' })}
            >
              <I n="keyboard" s={17} />
              <span>快捷键</span>
            </button>
            <Btn n="focus" t={focused ? '退出专注模式' : '专注模式'} s={17} onClick={() => focus(!focused)} />
          </div>
        </footer>
      </main>
      {modal()}
      {tip && !pop && <DayNotice key={tip.text} notice={tip} />}
    </div>
  )
}
