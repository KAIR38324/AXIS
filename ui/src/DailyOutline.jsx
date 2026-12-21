import React, { useState as state, useEffect as effect, useRef as ref, useLayoutEffect as layout } from 'react'
import { Icon, Mark } from './Marks'
import logo from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import word from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-wordmark.svg'
import { useAgenda, encode } from './useAgenda'
import { request, Calendar, formatTime } from './Calendar'
import { Hours, AddDaily } from './Today'
import { Preferences } from './Preferences'
import { Approval } from './Approval'
import './DailyOutline.css'

const paths = {
  book: 'M12 6C10 4 6 3.5 2 4v15c4-.5 8 0 10 2 2-2 6-2.5 10-2V4c-4-.5-8 0-10 2v15',
  list: 'M9 6h12M9 12h12M9 18h12 M3 5l1.3 1.3L6.5 4M3 11l1.3 1.3 2.2-2.3M3 17l1.3 1.3 2.2-2.3',
  sun: 'M12 2V4M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3.5 2',
  play: 'M8 5a1 1 0 0 0-1.5.9v12.2A1 1 0 0 0 8 19L19 12.9a1 1 0 0 0 0-1.8Z',
  stop: 'M7 6h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1Z',
  timer: 'M20.2 14a8.2 8.2 0 1 1-16.4 0 8.2 8.2 0 1 1 16.4 0M10 2h4M12 2v3m7.5 0L18 7M12 14l3-3',
  cloud: 'M7 18H6A4.5 4.5 0 0 1 5 9a7 7 0 0 1 13.7 1 4.15 4.15 0 0 1 .5 8H18m-9-2 2.3 2.3L16 13.6',
  writing: 'M4 5h9m-9 5h5m-5 5h2m3 4 1-4 9-9 3 3-9 9z',
  keyboard:
    'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M8 15.5h8',
  trash: 'M4 6h16M9 6V3h6v3m-9 0 1 14h10l1-14M10 10v6m4-6v6',
  fold: 'M5 4h14M5 20h14M9 8l3 3 3-3m-6 8 3-3 3 3',
  link: 'M9 15l6-6M11 6l2-2a5 5 0 1 1 7 7l-3 3m-6 4-1 1a5 5 0 1 1-7-7l3-3',
  dots: 'M9 5h.3M15 5h.3M9 12h.3M15 12h.3M9 19h.3M15 19h.3',
  indent: 'M4 5h16M4 19h16m-7-10h7m-7 6h7M4 9l3 3-3 3',
  outdent: 'M4 5h16M4 19h16m-7-10h7m-7 6h7M7 9l-3 3 3 3',
  square: 'M5 4h14q1 0 1 1v14q0 1-1 1H5q-1 0-1-1V5q0-1 1-1M8 12l3 3 5-6',
}
function I({ n, s = 17 }) {
  return paths[n] ? (
    <svg
      width={s}
      height={s}
      viewBox="0 0 24 24"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      strokeWidth={n === 'dots' ? 3 : 1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[n]} />
    </svg>
  ) : (
    <Icon id={n} size={s} />
  )
}
function Btn({ n, t, s, children, cn = '', ...rest }) {
  return (
    <button title={t} aria-label={t} className={'ico ' + cn} {...rest}>
      <I n={n} s={s} />
      {children}
    </button>
  )
}
function Landscape() {
  return (
    <svg className="land" preserveAspectRatio="none" viewBox="0 0 520 156" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="sky" x2=".4" y2="1">
          <stop stopColor="#e4edff" />
          <stop offset=".72" stopColor="#fff4e7" />
          <stop offset="1" stopColor="#f3edff" />
        </linearGradient>
        <linearGradient id="sun" x1=".5" x2=".5" y2="1">
          <stop stopColor="#ffd67b" />
          <stop offset="1" stopColor="#ffb583" />
        </linearGradient>
        <linearGradient id="fade">
          <stop stopColor="#fff" />
          <stop offset=".4" stopColor="#fff" stopOpacity=".85" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <path id="cloud" d="M0 0q3-10 16-10c4-19 31-24 39-4q14-4 17 8 11-3 17 6Z" fill="#fff" />
        <path id="pine" d="M0 0l-10 0 6-11h-4l6-12h-4l6-14 6 14H3l6 12H5l6 11Z" />
      </defs>
      <rect width="520" height="156" fill="url(#sky)" />
      <g className="rising">
        <circle cx="340" cy="70" r="48" fill="#fff" opacity=".32" />
        <circle cx="340" cy="70" r="39" fill="#fff" opacity=".6" />
        <circle cx="340" cy="70" r="34" fill="url(#sun)" />
      </g>
      <g className="clouds">
        <use href="#cloud" transform="translate(184 55) scale(.78)" opacity=".84" />
        <use href="#cloud" transform="translate(387 45) scale(.61)" opacity=".9" />
        <use href="#cloud" transform="translate(294 75) scale(.51)" opacity=".75" />
      </g>
      <path fill="#c8cdfb" d="M0 149 202 61q6-3 11 2l26 20 37-19q8-4 15 2l50 36 70-36 32 8 77-40v122H0" />
      <path fill="#e8e8ff" d="m253 76 23-12q8-4 15 2l49 36-47-19-11 4-11-13Z" />
      <path fill="#aab3f5" d="M10 156 172 82Q206 71 241 97l38 9 46-12q36-8 92 12l103-35v85Z" />
      <path fill="#e1e5ff" d="M134 113h386v43H134z" />
      <path
        d="M270 122h77m8 5h30m-86 5h43m-75 5h76m-11 8h16"
        stroke="#fff"
        strokeWidth="2"
        strokeLinecap="round"
        opacity=".87"
      />
      <path d="M520 61Q480 64 431 90T343 118H520" fill="#8b94e7" />
      <path d="M520 87Q456 94 429 114T338 143L304 156h216" fill="#7779da" />
      <path d="M0 84Q106 76 206 109T324 156H0Z" fill="#a89ff0" />
      <path d="M0 112Q178 103 266 156H0Z" fill="#8782e3" />
      <g fill="#6463c6">
        {[
          [469, 110, 0.83],
          [456, 112, 0.54],
          [440, 125, 0.84],
          [504, 109, 1.58],
          [487, 112, 1.13],
          [422, 135, 0.44],
          [246, 137, 0.55],
          [257, 142, 0.94],
          [269, 144, 0.6],
        ].map(([x, y, z]) => (
          <use key={x} href="#pine" transform={'translate(' + x + ' ' + y + ') scale(' + z + ')'} />
        ))}
      </g>
      <path d="M374 156Q470 116 520 109v47" fill="#575bbd" />
      <g fill="#575bbd">
        {[
          [462, 135, 1.3],
          [448, 142, 0.92],
          [474, 135, 0.84],
          [507, 122, 1.8],
          [493, 130, 1.18],
        ].map(([x, y, z]) => (
          <use key={x} href="#pine" transform={'translate(' + x + ' ' + y + ') scale(' + z + ')'} />
        ))}
      </g>
      <path
        d="M253 34q6-1 10 5 4-8 12-8m-5 15q4-1 7 3 2-5 8-5m-43 1q4 0 6 3 2-5 7-5"
        stroke="#7e83c5"
        strokeWidth="1.9"
        strokeLinecap="round"
      />
      <rect width="302" height="156" fill="url(#fade)" />
    </svg>
  )
}
const palette = [
  { color: '#7566ef', bg: '#f0eeff', dark: '#5747cb' },
  { color: '#16aa99', bg: '#e4f8f4', dark: '#077968' },
  { color: '#4787f2', bg: '#eaf2ff', dark: '#2362c1' },
  { color: '#e3a040', bg: '#fff3dd', dark: '#96631d' },
]
const week = '一二三四五六日'.split(''),
  pad = (n) => String(n).padStart(2, '0')
const local = (d) => d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate())
const today = local(new Date()),
  date = (s) => new Date(s + 'T12:00:00'),
  plus = (s, n) => {
    const d = date(s)
    d.setDate(d.getDate() + n)
    return local(d)
  }

const month = (s, n = 0) => {
  let d = date(s)
  d.setDate(1)
  d.setMonth(d.getMonth() + n)
  return local(d)
}
function grid(s) {
  let f = month(s),
    a = plus(f, -((date(f).getDay() + 6) % 7)),
    length = Math.ceil(Math.round((date(month(f, 1)) - date(a)) / 86400000) / 7) * 7
  return Array.from({ length }, (_, i) => plus(a, i))
}
const time = (m) =>
  m == null
    ? '未估时'
    : (m >= 60 ? Math.floor(m / 60) + ' 小时' : '') +
      (m % 60 || m === 0 ? (m >= 60 ? ' ' : '') + (m % 60) + ' 分钟' : '')
const short = (m) =>
  m == null
    ? '未估时'
    : m < 60
      ? m + ' 分钟'
      : Math.floor(m / 60) + ' 小时' + (m % 60 ? ' ' + (m % 60) + ' 分' : '')
const uid = () => crypto.randomUUID()
function item(text = '', kind = 'note', depth = 0, extra = {}) {
  return { id: uid(), text, kind, depth, ...extra }
}
function live(text) {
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
function spanOf(rows, i) {
  let j = i + 1
  while (rows[j] && rows[j].depth > rows[i].depth) j++
  return j - i
}
function flat(groups, only = -1) {
  return groups
    .flatMap((g, p) => (only >= 0 && p !== only ? [] : g.map((r, i) => ({ ...r, p, i }))))
    .filter((r) => r.kind === 'todo' && r.text.trim())
}
function Ring({ done, total }) {
  return (
    <svg width="18" height="18" viewBox="0 0 20 20" fill="none" strokeWidth="3" aria-hidden="true">
      <circle cx="10" cy="10" r="7.8" stroke="#e6e5fc" />
      <circle
        cx="10"
        cy="10"
        r="7.8"
        stroke="#6a60ea"
        strokeDasharray={(total ? (done * 49) / total : 0) + ' 50'}
        transform="rotate(-90 10 10)"
        strokeLinecap={done ? 'round' : 'butt'}
        style={{ transition: 'stroke-dasharray .23s' }}
      />
    </svg>
  )
}
function Box({ r, on }) {
  return (
    <button
      role="checkbox"
      data-testid={r.link ? 'daily-' + r.link : undefined}
      type="button"
      aria-checked={!!r.done}
      aria-label={'当日完成 ' + r.text}
      onClick={on}
      className={'box' + (r.done ? ' done' : '')}
    >
      {r.done && <I n="check" s={14} />}
    </button>
  )
}
function inline(str) {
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
function parse(text, kind = 'note') {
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

export function DailyOutline({ initial, open, home, goProject, startMonth }) {
  const [sel, setSel] = state(initial.selected),
    [mon, setMon] = state(initial.month),
    [view, setView] = state(startMonth ? 'month' : 'day')
  const agenda = useAgenda(initial, sel, mon)
  const { sheet, data, update, flush, run, past, future, saving, loading, error, discard, refresh } = agenda
  const projects = sheet.projects.map((p, i) => ({
    ...p,
    ...palette[i % 3],
    name: p.name || p.id,
    mark: p.icon || 'launch',
  }))
  const notes = projects.length
  projects.push({ ...palette[3], id: '', name: '随手记录', mark: 'pencil' })
  const ids = projects.map((_, i) => i),
    blank = () => ids.map(() => [])
  const [noteClock, setNoteClock] = state(null)
  const timer =
    noteClock ??
    (sheet.timer.state === 'running' ? { id: sheet.timer.id, start: Date.parse(sheet.timer.start) } : null)
  const [busy, wait] = state(false)
  const [scopeId, selectScope] = state(null)
  const filter = projects.findIndex((p) => p.id === scopeId),
    scope = (p) => selectScope(projects[p]?.id ?? null)
  const [fold, collapse] = state({}),
    [active, edit] = state(null),
    [pop, popup] = state(null),
    [q, query] = state('')
  const [hidden, hide] = state(false),
    [drawer, side] = state(false),
    [focused, focus] = state(false),
    [tip, tell] = state('')
  const [now, setNow] = state(Date.now()),
    [marked, setMarked] = state('')
  const caret = ref(null),
    msg = ref(),
    scroller = ref(),
    search = ref(),
    drag = ref()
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
  const report = (t) => {
    tell(t)
    clearTimeout(msg.current)
    msg.current = setTimeout(() => tell(''), 2100)
  }
  const tasksAt = (s) => flat(data.docs[s] || blank(), filter)

  const unapplied = (sheet.balances || []).filter((row) => filter < 0 || projects[filter].id === row.project)
  async function act(action) {
    if (busy) return
    wait(true)
    try {
      await flush()
      await action()
    } catch (e) {
      report(e.message || '操作失败，请重试')
    } finally {
      wait(false)
    }
  }
  const leave = (fn) =>
    act(async () => {
      if (noteClock) await finishNote()
      popup(null)
      fn()
    })
  const undo = (redo) => act(() => agenda.undo(!!redo))
  const configure = (type) => act(() => popup({ type }))
  layout(() => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
    scroller.current?.animate(
      [
        { opacity: 0.84, transform: 'translateY(5px)' },
        { opacity: 1, transform: 'none' },
      ],
      { duration: 210, easing: 'cubic-bezier(.2,.78,.22,1)' },
    )
  }, [])
  effect(() => () => clearTimeout(msg.current), [])
  effect(() => {
    if (!timer) return
    const id = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(id)
  }, [timer?.id])
  effect(() => {
    const handler = (e) => {
      if (e.isComposing || document.querySelector('dialog[open]')) return
      let mod = e.ctrlKey || e.metaKey,
        key = e.key.toLowerCase()
      if (e.key === 'Escape') {
        e.preventDefault()
        if (pop) popup(null)
        else if (active) {
          document.activeElement?.blur()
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
  layout(() => {
    if (!caret.current) return
    const t = document.getElementById('input-' + caret.current.id)
    if (t) {
      let { pos, end } = caret.current
      t.focus({ preventScroll: true })
      t.setSelectionRange(pos ?? t.value.length, end ?? pos ?? t.value.length)
      t.scrollIntoView({ block: 'nearest' })
      caret.current = null
    }
  })
  layout(() => {
    if (scroller.current) scroller.current.scrollTop = 0
  }, [sel, view, filter])
  function at(id, pos, end) {
    caret.current = { id, pos, end }
    edit(id)
    setMarked('')
  }
  function reveal(s, find) {
    if (!s || s.length !== 10 || !Number.isFinite(date(s).valueOf())) return
    setView('day')
    setSel(s)
    setMon(month(s))
    popup(null)
    side(false)
    edit(null)
    collapse({})
    setMarked(find || '')
    if (find) {
      requestAnimationFrame(() =>
        document.getElementById('r-' + find)?.scrollIntoView({ block: 'center', behavior: 'smooth' }),
      )
    }
  }
  function choose(p) {
    scope(p === filter ? -1 : p)
    side(false)
    popup(null)
    edit(null)
    collapse({})
  }
  function patch(p, i, props, key) {
    update((g) => {
      const r = g[p][i]
      if (!r) return false
      Object.assign(r, props)
    }, key)
  }
  function add(p = notes, kind = 'note', idx = -1, nested = false) {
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
    at(r.id, 0)
  }

  async function append(s, p, row) {
    const project = projects[p].id
    const result = await request('outline.get', { date: s, project })
    if (result.revision !== agenda.currentRevision()) {
      await refresh()
      throw new Error('清单有更新，请再试一次')
    }
    const rows = result.groups[0]?.rows || []
    await run('outline.save', { date: s, project, rows: [...rows, ...encode([row])] })
  }
  function check(s, r) {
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
  function remove(p, i) {
    const a = groups[p],
      t = a[i]
    if (!t) return
    if (noteClock && ticking({ ...t, p })) setNoteClock(null)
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
  function indent(p, i, dir) {
    let a = groups[p],
      r = a[i]
    if (!r || (r.link && dir > 0)) {
      report('项目任务保留在当前层级，可在下方添加子项')
      return
    }
    if (dir > 0 && (!i || a[i - 1].depth < r.depth)) {
      report('当前行前面需要一条同级内容')
      return
    }
    if (dir < 0 && r.depth === 0) return
    update((g) => {
      const ar = g[p],
        size = spanOf(ar, i),
        parent = ar.slice(0, i).findLast((x) => x.depth === r.depth)
      if (dir > 0 && parent) parent.folded = false
      for (const x of ar.slice(i, i + size)) x.depth += dir
    })
    popup(null)
  }
  function reorder(p, i, direction) {
    let list = groups[p],
      r = list[i],
      size = spanOf(list, i),
      j = direction < 0 ? i - 1 : i + size
    if (direction < 0) while (j >= 0 && list[j].depth > r.depth) j--
    if (list[j]?.depth !== r.depth) return
    update((g) => {
      const dest = direction < 0 ? j : i + spanOf(list, j)
      const moved = g[p].splice(i, size)
      g[p].splice(dest, 0, ...moved)
    })
  }
  function drop(e, p, i) {
    e.preventDefault()
    e.currentTarget.classList.remove('drop')
    const a = drag.current
    drag.current = null
    if (!a || a.p !== p) return
    const list = groups[p],
      size = spanOf(list, a.i),
      cur = list[a.i]
    if ((i >= a.i && i < a.i + size) || (cur.link && list[i].depth > 0)) return
    update((g) => {
      const moved = g[p].splice(a.i, size)
      for (const x of moved) x.depth += list[i].depth - cur.depth
      g[p].splice(i > a.i ? i - size : i, 0, ...moved)
    })
  }
  function change(p, i, text, composing) {
    const r = groups[p][i]
    const val = composing || r.link ? { text } : parse(text, r.kind)
    if (val.text !== text) at(r.id, Math.max(0, val.text.length))
    patch(p, i, val, 'type' + r.id)
  }
  function keys(e, p, i) {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return
    const a = groups[p],
      r = a[i],
      t = e.currentTarget,
      from = t.selectionStart,
      to = t.selectionEnd,
      mod = e.ctrlKey || e.metaKey
    const k = e.key,
      lines = Array.from(document.querySelectorAll('.write:not([hidden])'))
    if (mod && ['b', 'i', 'e'].includes(k.toLowerCase())) {
      e.preventDefault()
      const token = { b: '**', i: '*', e: String.fromCharCode(96) }[k.toLowerCase()]
      let inside = t.value.slice(from, to),
        b = t.value.slice(0, from),
        z = t.value.slice(to)
      const cancel = b.endsWith(token) && z.startsWith(token)
      patch(p, i, {
        text: cancel ? b.slice(0, -token.length) + inside + z.slice(token.length) : b + token + inside + token + z,
      })
      const delta = cancel ? -token.length : token.length
      at(r.id, from + delta, to + delta)
      return
    }
    if (k === 'Tab') {
      e.preventDefault()
      indent(p, i, e.shiftKey ? -1 : 1)
      return
    }
    if (k === 'Enter' && mod) {
      e.preventDefault()
      r.kind === 'todo' ? check(sel, { ...r, p }) : patch(p, i, { kind: 'todo', done: false })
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
      at(next.id, 0)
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
        if (a[i - 1]) at(a[i - 1].id)
        return
      }
      if (a[i - 1] && !a[i - 1].link) {
        let prev = a[i - 1]
        update((g) => {
          g[p][i - 1].text += r.text
          g[p].splice(i, 1)
        })
        at(prev.id, prev.text.length)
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
        let line = lines[lines.indexOf(t) + dir]
        if (line) {
          e.preventDefault()
          at(line.dataset.id, dir > 0 ? 0 : undefined)
        }
      }
    }
  }
  function paste(e, p, i) {
    const text = e.clipboardData?.getData('text/plain')?.trimEnd()
    if (!text?.includes('\n')) return
    e.preventDefault()
    const a = groups[p],
      r = a[i],
      t = e.currentTarget
    let lv = r.depth
    let parts = text
      .replace(/\r/g, '')
      .split('\n')
      .map((s, k) => {
        let m = s.match(/^\s*/)[0].replace(/\t/g, '  ').length
        lv = Math.min(lv + (k ? 1 : 0), r.depth + Math.floor(m / 2))
        const x = parse(s.trimStart())
        return item(x.text, x.kind, lv, x)
      })
    const last = parts.at(-1)
    update((g) => {
      const keep = r.link || (r.text && t.selectionEnd === t.selectionStart)
      if (keep) g[p].splice(i + spanOf(a, i), 0, ...parts)
      else g[p].splice(i, 1, ...parts)
    })
    at(last.id)
  }

  function ticking(row) {
    if (!timer) return false
    return noteClock
      ? noteClock.id === row.id && noteClock.date === sel && noteClock.project === projects[row.p].id
      : timer.id === row.link
  }
  // A handwritten todo does not create a project or a time log. Its timer
  // records actual minutes on the original row, even after a date change.
  async function finishNote() {
    const { date, project, id, start } = noteClock
    const minutes = Math.max(0, Math.round((Date.now() - start) / 60000))
    if (minutes) {
      const current = await request('outline.get', { date, project })
      if (current.revision !== agenda.currentRevision()) throw new Error('清单有更新，请再试一次')
      const rows = current.groups[0]?.rows || []
      const row = rows.find((r) => r.id === id && !r.task)
      if (row) {
        row.actual = (row.actual || 0) + minutes
        await run('outline.save', { date, project, rows })
      }
    }
    setNoteClock(null)
  }
  function clock(r) {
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
      if (r.link) await run('timer.start', { id: r.link })
      else setNoteClock({ id: r.id, date: sel, project: projects[r.p].id, start: Date.now() })
      setNow(Date.now())
    })
  }
  function editTime(r) {
    if (r.link) act(() => popup({ type: 'hours', r }))
    else popup({ type: 'time', r })
  }
  function moveTo(p, i, to) {
    const r = groups[p][i]
    act(async () => {
      if (noteClock) await finishNote()
      await run('outline.promote', { date: sel, project: projects[p].id, rowId: r.id, target: projects[to].id })
      scope(-1)
      collapse({})
      reveal(sel, r.id)
      report('已转为「' + projects[to].name + '」的项目任务')
    })
  }
  function nextDay(r) {
    act(async () => {
      const date = plus(sel, 1)
      if (r.link) {
        const next = await request('daily', { date, id: r.link })
        if (next.min === 0) throw new Error('次日已设为零分钟或任务已结束，请在任务详情中调整')
        if (!next.checked) await run('daily.check', { id: r.link, date, checked: false })
      } else await append(date, r.p, { ...r, id: uid(), depth: 0, done: false, actual: 0 })
      popup(null)
      report('次日清单已包含这项待办')
    })
  }
  function showRowMenu(e, r) {
    const b = e.currentTarget.getBoundingClientRect()
    popup({
      type: 'row',
      r,
      x: Math.max(10, Math.min(innerWidth - 222, b.right - 190)),
      y: Math.max(10, Math.min(innerHeight - 369, b.bottom + 4)),
    })
  }
  function rowView(r, p, i, a) {
    const isEdit = r.id === active,
      has = a[i + 1]?.depth > r.depth,
      entry = { ...r, p, i }
    const checked = r.kind === 'todo' && r.done,
      run = ticking(entry)
    const label = r.text || '空白行',
      hint = r.kind === 'todo' ? '输入待办内容…' : '写点什么，或输入 - [ ] 新建待办…'
    return (
      <div
        key={r.id}
        id={'r-' + r.id}
        className={[
          'row',
          r.kind,
          isEdit ? 'editing' : '',
          r.link ? 'daily-row linked' : 'local',
          checked ? 'checked' : '',
          marked === r.id ? 'found' : '',
        ].join(' ')}
        style={{ '--depth': r.depth }}
        onDragOver={(e) => {
          if (drag.current?.p === p) {
            e.preventDefault()
            e.currentTarget.classList.add('drop')
          }
        }}
        onDragLeave={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget)) e.currentTarget.classList.remove('drop')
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
            drag.current = { p, i }
            e.dataTransfer.setData('text/plain', label)
            e.dataTransfer.effectAllowed = 'move'
          }}
          onDragEnd={() => (drag.current = null)}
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
                onClick={() => leave(() => open(r.link))}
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
            id={'input-' + r.id}
            className="write"
            spellCheck={false}
            value={r.text}
            data-id={r.id}
            aria-label={r.link ? '项目任务 ' + label : '大纲行 ' + label}
            onChange={(e) => change(p, i, e.target.value, e.nativeEvent.isComposing)}
            onKeyDown={(e) => keys(e, p, i)}
            onPaste={(e) => paste(e, p, i)}
            onFocus={() => {
              edit(r.id)
              setMarked('')
            }}
            onBlur={() => edit((v) => (v === r.id ? null : v))}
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
              {r.actual > 0 && (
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

  function section(p) {
    const project = projects[p],
      a = groups[p]
    if (!a?.length && p !== notes && filter !== p) return null
    const list = a.filter((r) => r.kind === 'todo' && r.text.trim())
    let skip = -1
    return (
      <section
        key={p}
        className={'group ' + (p === notes ? 'jot' : '')}
        style={{ '--accent': project.color, '--tone': project.dark, '--tint': project.bg }}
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
  function cycle(n) {
    if (isDay) reveal(plus(sel, n))
    else setMon(month(mon, n))
  }
  function calendar(small = false) {
    const dates = grid(mon)
    return (
      <div className={small ? 'mini' : 'monthgrid'} style={{ '--weeks': dates.length / 7 }}>
        {week.map((w, i) => (
          <div className={'weekday ' + (i > 4 ? 'weekend' : '')} key={w}>
            {small ? w : '周' + w}
          </div>
        ))}
        {dates.map((s, i) => {
          const tasks = tasksAt(s),
            pending = tasks.filter((t) => !t.done),
            all = [...pending, ...(data.showDone ? tasks.filter((t) => t.done) : [])]
          const rest = all.length - 3
          const props = {
            key: s,
            className: [
              i % 7 > 4 ? 'weekend' : '',
              month(s) !== mon ? 'faint' : '',
              s === today ? 'calendarToday' : '',
              s === sel ? 'selected' : '',
            ].join(' '),
          }
          const label = date(s).getMonth() + 1 + ' 月 ' + date(s).getDate() + ' 日，' + pending.length + ' 项待办'
          if (small)
            return (
              <button
                key={s}
                className={props.className}
                aria-pressed={sel === s}
                aria-label={label}
                title={label}
                onClick={() => reveal(s)}
              >
                <span>{date(s).getDate()}</span>
                {!!pending.length && <i />}
              </button>
            )
          return (
            <div key={s} className={'cell ' + props.className} data-date={s} onClick={() => reveal(s)}>
              <div className="daynum">
                <button aria-label={label} onClick={() => reveal(s)}>
                  {date(s).getDate() === 1 ? date(s).getMonth() + 1 + '月1日' : date(s).getDate()}
                </button>
                {s === today && <strong>今天</strong>}
                {filter < 0 && !!data.docs[s]?.[notes]?.find((r) => r.kind !== 'todo' && r.text) && (
                  <span title="有笔记">
                    <I n="writing" s={14} />
                  </span>
                )}
              </div>
              {all.slice(0, 3).map((r) => (
                <div
                  key={r.p + '-' + r.id}
                  className={'event ' + (r.done ? 'finished' : '')}
                  style={{
                    '--accent': projects[r.p].color,
                    '--tint': projects[r.p].bg,
                    '--tone': projects[r.p].dark,
                  }}
                  title={projects[r.p].name + ' · ' + r.text + ' · ' + time(r.min)}
                >
                  <Box
                    r={r}
                    on={(e) => {
                      e.stopPropagation()
                      check(s, r)
                    }}
                  />
                  <button
                    className="eventName"
                    onClick={(e) => {
                      e.stopPropagation()
                      reveal(s, r.id)
                    }}
                  >
                    {r.text}
                  </button>
                </div>
              ))}
              {rest > 0 && (
                <button
                  className="rest"
                  onClick={(e) => {
                    e.stopPropagation()
                    popup({ type: 'more', s })
                  }}
                >
                  另有 {rest} 项
                </button>
              )}
            </div>
          )
        })}
      </div>
    )
  }
  function headings() {
    const matches = Object.keys(data.docs)
      .sort((a, b) => Math.abs(date(a) - date(today)) - Math.abs(date(b) - date(today)))
      .flatMap((s) => data.docs[s].flatMap((a, p) => a.map((r) => ({ ...r, p, s }))))
      .filter((r) => r.text && r.text.toLowerCase().includes(q.trim().toLowerCase()))
      .slice(0, 45)
    return (
      <>
        <input
          className="find"
          ref={search}
          placeholder="搜索任务和笔记"
          aria-label="搜索任务和笔记"
          autoFocus
          value={q}
          onChange={(e) => query(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && matches.length && !e.nativeEvent.isComposing) {
              scope(-1)
              reveal(matches[0].s, matches[0].id)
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
                  reveal(r.s, r.id)
                }}
              >
                <Mark id={projects[r.p].mark} size={23} />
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
    const { type, r, s } = pop,
      close = () => popup(null)

    const closed = () => {
      close()
      void refresh()
    }
    if (type === 'hours') return <Hours row={r.entry} date={sel} revision={sheet.revision} close={closed} />
    if (type === 'calendar') return <Calendar date={sel} settings={sheet.settings} close={closed} />
    if (type === 'existing')
      return <AddDaily date={sel} project={projects[filter]?.id || ''} revision={sheet.revision} close={closed} />
    const heading = {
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
      <div
        className={'shade ' + (type === 'row' || type === 'options' ? 'clear' : '')}
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) close()
        }}
      >
        {type === 'row' ? (
          <div className="popover" role="menu" style={{ top: pop.y, left: pop.x }}>
            {r.link && (
              <button onClick={() => leave(() => open(r.link))}>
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
                remove(r.p, r.i)
                if (!r.link) report('已从当天移除，可按 Ctrl Z 撤销')
              }}
            >
              <I n="trash" />
              从当天移除
            </button>
          </div>
        ) : type === 'options' ? (
          <div className="popover options" role="menu">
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
                update((_, x) => (x.showDone = !x.showDone))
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
          <section className={'dialog ' + type} role="dialog" aria-label={heading} aria-modal="true">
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
                  if (f.get('min') !== '' && +f.get('min') === 0) {
                    remove(r.p, r.i)
                    report('已从当天清单移除，可用 Ctrl Z 撤销')
                  } else {
                    patch(r.p, r.i, { min: f.get('min') === '' ? null : +f.get('min'), actual: +f.get('actual') })
                    close()
                    report('当天工时已更新')
                  }
                }}
              >
                <p>{r.text}</p>
                <div className="fields">
                  <label>
                    预计投入（分钟）
                    <input
                      type="number"
                      name="min"
                      autoFocus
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
                        <button onClick={() => reveal(s, row.id)}>{row.text}</button>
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
                    s = f.get('day'),
                    p = Number(f.get('project')),
                    str = f.get('text').trim()
                  if (!str) return
                  const min = f.get('min') === '' ? null : +f.get('min')

                  act(async () => {
                    if (p === notes) {
                      const row = item(str, 'todo', 0, { min })
                      if (s === sel && data.docs[sel]) update((g) => g[p].push(row))
                      else await append(s, p, row)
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
                  autoFocus
                />
                <label>
                  所属项目
                  <select name="project" defaultValue={filter === -1 ? notes : filter}>
                    {[notes, ...ids.slice(0, notes)].map((p) => (
                      <option key={p} value={p}>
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
      </div>
    )
  }

  layout(() => {
    if (!isDay && scroller.current) {
      const col = scroller.current.querySelector('.cell.selected')
      const w = scroller.current
      if (col && w.scrollWidth > w.clientWidth)
        w.scrollLeft = Math.max(0, col.offsetLeft - w.clientWidth / 2 + col.offsetWidth / 2)
    }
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
      {tip && (
        <div role="status" className="hint" key={tip}>
          <I n="check" />
          {tip}
        </div>
      )}
    </div>
  )
}
