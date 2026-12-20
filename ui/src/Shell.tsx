import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type FormEvent, type ReactElement } from 'react'
import { call, subscribe, type Args } from './bridge'
import { Icon, Mark, marks } from './Marks'
import { Preferences } from './Preferences'
import symbol from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import wordmark from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-wordmark.svg'
import './base.css'

type Project = { id: string; name: string; icon: string }
type Task = {
  id: string; name: string; project: string; kind: string; progress?: number
  start?: string; end?: string; owner?: string; delta?: number; actualDelta?: number
  summary?: { range?: [string, string]; progress: number }
}
const views = { gantt: '甘特图', table: '任务表格', milestones: '里程碑' }
const icons = { gantt: 'chart', table: 'table', milestones: 'mile' } as const
type View = keyof typeof views
const densities = ['紧凑', '标准', '宽松']
const presetNames = ['启航', '工作灯', '档案', '花期', '星环', '创作', '新芽', '目标', '寄送', '咖啡', '游戏', '方向']
const columns = [
  { name: '负责人', width: 53 }, { name: '结束日', width: 53 }, { name: '偏差', width: 58 },
  { name: '开始日', width: 66 }, { name: '完成度', width: 66 },
]
const progress = (row: Task) => row.summary?.progress ?? row.progress ?? 0
const running = (row: Task) => row.kind === 'task' && progress(row) > 0 && progress(row) < 100
const unscheduled = (row: Task) => row.kind === 'task' && !(row.end || row.summary?.range?.[1])
const delta = (row: Task) => row.actualDelta ?? row.delta
const filters = [
  { name: '进行中', icon: 'run', match: running },
  { name: '有延期', icon: 'alert', match: (row: Task) => (delta(row) ?? 0) > 0 },
  { name: '未排期', icon: 'calendar', match: unscheduled },
] as const

async function read(op: string, args: Args) {
  const data = await call(op, args)
  if (data.code) throw new Error(String(data.message ?? '无法访问此项目'))
  return data
}

function useWorkspace(project: string, kind: View, reload: number) {
  const [snapshot, setSnapshot] = useState<{
    project: string; kind: View; projects: Project[]; rows: Task[]; revision: number
  }>()
  const [error, setError] = useState('')
  useEffect(() => {
    let version = 0
    setError('')
    async function refresh() {
      const current = ++version
      try {
        const tree = await read('tree.list', {})
        const projects = await Promise.all((tree.projects as string[]).map(async (id, i) => {
          const p = await read('get', { id })
          return { id, name: String(p.name), icon: String(p.icon ?? marks[i % marks.length]) }
        }))
        const id = projects.find(p => p.id === project)?.id ?? projects[0]?.id
        const view = await read('view.read', { kind, project: project === '*' ? undefined : id })
        const rows = view.rows as Task[]
        await Promise.all(rows.filter(r => r.kind === 'task' && r.end).map(async row => {
          const result = await read('compare', { id: row.id })
          row.delta = result.delta as number
          row.actualDelta = result.actualDelta as number
        }))
        if (version === current) {
          setSnapshot({ project, kind, projects, rows, revision: Number(view.revision) })
          setError('')
        }
      } catch {
        if (version === current) setError('无法读取本地项目，请重新加载。')
      }
    }
    const off = subscribe(refresh)
    void refresh()
    return () => { ++version; off() }
  }, [project, kind, reload])
  // Keep project navigation available while a different selection is loading.
  const current = snapshot?.project === project && snapshot.kind === kind ? snapshot : undefined
  return { projects: snapshot?.projects, rows: current?.rows, revision: current?.revision, error }
}

function ProjectForm({ revision, reload, retry, created }: {
  revision?: number; reload: number; retry(): void; created(id: string): void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [name, setName] = useState('')
  const [icon, setIcon] = useState('launch')
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [draftError, setDraftError] = useState('')
  const dirty = !!name.trim()
  useEffect(() => {
    let live = true
    void read('ui.draft', { dirty }).then(() => {
      if (live) setDraftError('')
    }).catch(() => {
      if (live) setDraftError('无法同步输入状态，请先处理项目名称再退出。')
    })
    return () => { live = false }
  }, [dirty, reload])

  async function submit(e: FormEvent) {
    e.preventDefault()
    if (saving || !dirty || revision == null) return
    setSaving(true)
    setError('')
    try {
      const data = await read('project.create', { name: name.trim(), icon, revision })
      created(String(data.id))
      dialog.current?.close()
    } catch (err) {
      setError(err instanceof Error ? err.message : '未能保存，项目名称已保留。')
    } finally {
      setSaving(false)
    }
  }

  const warning = draftError && <p role="alert">{draftError} <button onClick={retry} type="button">重新加载</button></p>
  return <>
    {warning && !dialog.current?.open && warning}
    <dialog id="new-project" ref={dialog} aria-labelledby="create-title" className="project-form"
      onCancel={e => { if (saving || dirty) e.preventDefault() }}
      onClose={() => { setName(''); setIcon('launch'); setError('') }}>
      <form onSubmit={submit}>
        <h2 id="create-title"><Mark id={icon} size={46} />新建项目</h2>
        <input autoFocus data-axis-draft="" placeholder="输入项目名称" aria-label="项目名称"
          value={name} disabled={saving} onChange={e => setName(e.target.value)} />
        <div className="presets">{marks.map((id, i) =>
          <button type="button" key={id} aria-pressed={id === icon} aria-label={presetNames[i]}
            title={presetNames[i]} disabled={saving} onClick={() => setIcon(id)}><Mark id={id} size={32} /></button>)}</div>
        {warning}
        {error && <p role="alert">{error} <button type="button" onClick={retry}>重新加载</button></p>}
        <div className="form-actions">
          <button type="button" disabled={saving} onClick={() => dialog.current?.close()}>{dirty ? '放弃输入' : '取消'}</button>
          <button className="primary" disabled={!dirty || saving || revision == null}>{saving ? '保存中…' : '新建项目'}</button>
        </div>
      </form>
    </dialog>
  </>
}

function createProject() {
  const dialog = document.querySelector<HTMLDialogElement>('#new-project')!
  dialog.showModal()
  dialog.querySelector('input')?.focus()
}

function TaskSheet({ rows, kind, visible, selected, select, toggleColumns }: {
  rows: Task[]; kind: View; visible: boolean[]; selected: string; select(id: string): void; toggleColumns(): void
}) {
  const scroll = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  useLayoutEffect(() => {
    const el = scroll.current!
    const observer = new ResizeObserver(() => setWidth(el.clientWidth))
    observer.observe(el)
    setWidth(el.clientWidth)
    return () => observer.disconnect()
  }, [])
  const name = width < 550 ? 136 : width < 790 ? 150 : width < 980 ? 161 : width < 1120 ? 172 : 186
  const other = columns.reduce((sum, c, i) => visible[i] ? sum + c.width : sum, 8)
  const all = name + other <= Math.max(180, Math.floor(width * .59))
  const fixed = all ? name + other : name
  function fieldCells(row?: Task) {
    const diff = row && delta(row)
    const date = (value?: string) => value ? value.slice(5).replace('-', '/') : '—'
    const values = row && [row.owner, date(row.end || row.summary?.range?.[1]),
      diff == null ? '—' : !diff ? '0' : <span className={diff > 0 ? 'late' : 'early'}>{diff > 0 && '+'}{diff} 天</span>,
      date(row.start || row.summary?.range?.[0]), progress(row) + '%']
    return <div role="presentation" className="axis-values" style={{ width: other }}>
      {columns.map((c, i) => visible[i] &&
        <div key={c.name} role={row ? 'gridcell' : 'columnheader'} style={{ width: c.width }}>
          {values ? values[i] ?? '—' : c.name}</div>)}
    </div>
  }
  function line(row?: Task) {
    const fields = fieldCells(row)
    const title = row?.name || row?.id
    return <div role="row" key={row?.id ?? 'head'} data-task={row?.id}
      aria-selected={row && row.id === selected} tabIndex={row ? -1 : undefined}
      onClick={row ? () => select(row.id) : undefined}
      className={row ? 'axis-item' : 'axis-head'}>
      <div role="presentation" data-testid={row ? undefined : 'fixed-head'} className="axis-fixed" style={{ width: fixed }}>
        <div className="axis-name" role={row ? 'gridcell' : 'columnheader'} style={{ width: name }}>
          {row ? <>
            {row.kind === 'milestone' ? <i className="diamond" /> :
              progress(row) === 100 ? <i className="done"><Icon id="check" size={12} /></i> :
              <i className="ring" style={{ '--progress': progress(row) + '%' } as CSSProperties} />}
            <button title={title} onClick={() => select(row.id)}>{title}</button>
          </> : <>任务名称<button aria-label="显示列" aria-haspopup="true" title="显示列" onClick={toggleColumns}><Icon id="columns" size={15} /></button></>}
        </div>
        {all && fields}
      </div>
      {!all && fields}
      <div className="axis-range" role={row ? 'gridcell' : 'columnheader'}>
        {row ? [row.start ?? row.summary?.range?.[0], row.end ?? row.summary?.range?.[1]].filter(Boolean).join(' – ') || '未排期' : '计划日期'}
      </div>
    </div>
  }
  return <div ref={scroll} className={'axis-sheet ' + kind} role="grid" aria-label={views[kind]}>
    {line()}
    {rows.map(line)}
    {!rows.length && <p className="empty">暂无匹配任务</p>}
  </div>
}

export function Shell(): ReactElement {
  const [project, setProject] = useState('')
  const [kind, setKind] = useState<View>(() => innerWidth < 620 ? 'table' : 'gantt')
  const [reload, setReload] = useState(0)
  const retry = () => setReload(n => n + 1)
  const { projects = [], rows = [], revision, error } = useWorkspace(project, kind, reload)
  const active = project === '*' ? undefined : projects.find(p => p.id === project) ?? projects[0]
  const [width, setWidth] = useState(205)
  const [collapsed, setCollapsed] = useState(false)
  const [mobile, setMobile] = useState(innerWidth <= 900)
  const [panel, setPanel] = useState(false)
  const [focus, setFocus] = useState(false)
  const [density, setDensity] = useState(1)
  const [visible, setVisible] = useState([true, true, true, false, false])
  const [menu, setMenu] = useState('')
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState(-1)
  const [selected, select] = useState('')
  const shown = !focus && (mobile ? panel : !collapsed)
  const search = useRef<HTMLInputElement>(null)
  const matches = rows.filter(r => !query || r.name?.toLowerCase().includes(query.trim().toLowerCase()))
  const tasks = matches.filter(r => filters[filter]?.match(r) ?? true)

  function chooseProject(id: string) {
    setProject(id)
    setQuery('')
    setFilter(-1)
    select('')
    setPanel(false)
  }
  function revealSearch() {
    setFocus(false)
    if (mobile) setPanel(true)
    else setCollapsed(false)
    requestAnimationFrame(() => search.current?.focus())
  }

  useEffect(() => {
    const onResize = () => {
      setMobile(innerWidth <= 900)
      if (innerWidth > 900) setPanel(false)
    }
    function onKey(e: KeyboardEvent) {
      if (e.isComposing || document.querySelector('dialog[open]')) return
      if (e.key === 'Escape') {
        if (menu) setMenu('')
        else if (panel) setPanel(false)
        else if (focus) setFocus(false)
        else select('')
        return
      }
      if (e.ctrlKey && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        revealSearch()
      }
      if (e.ctrlKey || e.metaKey || e.altKey || e.repeat ||
          (e.target as Element).closest('input,textarea,select,[contenteditable]')) return
      if (e.key.toLowerCase() === 'f') {
        setMenu('')
        setFocus(v => !v)
      }
    }
    const dismiss = (e: PointerEvent) => {
      if (!(e.target as Element).closest('.axis-menu, [aria-haspopup]')) setMenu('')
    }
    window.addEventListener('resize', onResize)
    window.addEventListener('keydown', onKey)
    window.addEventListener('pointerdown', dismiss)
    return () => {
      window.removeEventListener('resize', onResize)
      window.removeEventListener('keydown', onKey)
      window.removeEventListener('pointerdown', dismiss)
    }
  }, [menu, mobile, panel, focus])

  function locate() {
    const target = tasks.find(t => t.id === selected) ?? tasks.find(running) ?? tasks[0]
    if (!target) return
    select(target.id)
    const row = document.querySelector<HTMLElement>('[data-task="' + CSS.escape(target.id) + '"]')
    row?.scrollIntoView({ block: 'center', inline: 'nearest' })
    row?.focus({ preventScroll: true })
  }
  const toggle = (key: string) => setMenu(menu === key ? '' : key)
  const resize = (next: number) => setWidth(Math.min(315, Math.max(182, next)))
  const dates = tasks.flatMap(t => [t.start, t.end]).filter((v): v is string => !!v).sort()
  const month = (iso: string) => iso.slice(0, 4) + ' 年 ' + Number(iso.slice(5, 7)) + ' 月'
  const period = dates.length ? [...new Set([month(dates[0]), month(dates.at(-1)!)])].join(' – ') : '全部日期'

  return <main data-axis-ready="" className="axis-shell" data-density={density}>
    {mobile && shown && <button aria-label="关闭导航" className="axis-scrim" onClick={() => setPanel(false)} />}
    <div hidden={focus || (mobile && !panel)} className="axis-nav">
      <nav className="axis-rail" aria-label="项目">
        <div className="axis-brand"><img width={35} height={35} src={symbol} alt="AXIS" /></div>
        {projects.map(p => <button key={p.id} aria-label={p.name} title={p.name} className="axis-space"
          aria-pressed={p.id === active?.id} onClick={() => chooseProject(p.id)}><Mark id={p.icon} size={43} /></button>)}
        <button className="axis-space overview" aria-label="全部项目" title="全部项目" aria-pressed={project === '*'}
          onClick={() => chooseProject('*')}><Icon id="layers" size={20} /></button>
        <button className="add-project" aria-label="新建项目" title="新建项目" onClick={createProject}><Icon id="add" size={20} /></button>
      </nav>
      <aside data-testid="side" hidden={!shown} style={{ width }}>
        <div className="axis-logo">
          <img width={61} height={19} src={wordmark} alt="AXIS" />
          <button title="收起侧栏" aria-label="收起侧栏" onClick={() => mobile ? setPanel(false) : setCollapsed(true)}><Icon id="panel" /></button>
        </div>
        <div className="axis-views">
          <label className="axis-search"><Icon id="search" size={16} />
            <input ref={search} aria-label="搜索任务" type="search" value={query} placeholder="搜索任务" onChange={e => setQuery(e.target.value)} />
            {!query && <kbd>Ctrl K</kbd>}
          </label>
          <h2>项目视图</h2>
          {(Object.keys(views) as View[]).map(key =>
            <button key={key} aria-pressed={kind === key} onClick={() => { setKind(key); setPanel(false); setFilter(-1) }}>
              <Icon id={icons[key]} size={18} />{views[key]}</button>)}
          <h2>重点关注</h2>
          {filters.map((f, i) => <button className={f.icon} key={i} aria-pressed={filter === i}
            onClick={() => { setFilter(i === filter ? -1 : i); setPanel(false) }}>
            <Icon id={f.icon} size={18} />{f.name}{revision !== undefined && <small>{matches.filter(f.match).length}</small>}
          </button>)}
        </div>
        <div className="axis-profile"><Icon id="people" size={20} />
          <div>个人工作区<small>本地保存</small></div>
          <div className="axis-gear" title="设置"><Icon id="settings" /><Preferences /></div>
        </div>
        {!mobile && <div role="separator" tabIndex={0} aria-label="侧栏宽度" aria-orientation="vertical" title="拖动调整宽度，双击复位"
          aria-valuenow={width} aria-valuemin={182} aria-valuemax={315} className="axis-split"
          onDoubleClick={() => setWidth(205)}
          onPointerDown={e => e.currentTarget.setPointerCapture(e.pointerId)}
          onPointerMove={e => { if (e.currentTarget.hasPointerCapture(e.pointerId)) resize(e.clientX - 68) }}
          onKeyDown={e => {
            if (e.key === 'ArrowLeft') resize(width - 8)
            if (e.key === 'ArrowRight') resize(width + 8)
            if (e.key === 'Home') setWidth(205)
          }} />}
      </aside>
    </div>
    <div className="axis-work">
      <header className="axis-top">
        {!shown && !focus && <button title="展开侧栏" aria-label="展开侧栏"
          onClick={() => mobile ? setPanel(true) : setCollapsed(false)}><Icon id="panel" /></button>}
        {active ? <Mark id={active.icon} size={26} /> : <Icon id="layers" />}
        <strong title={active?.name}>{active?.name ?? '全部项目'}</strong>
        <span className="axis-slash">/</span>
        <h1>{views[kind]}</h1>
        <button className="primary" onClick={createProject} aria-label="新建项目" title="新建项目"><Icon id="add" /><span>新建项目</span></button>
      </header>
      <div className="axis-tools">
        <b title={period}>{period}</b>
        {(query || filter >= 0) && <button onClick={() => { setQuery(''); setFilter(-1) }}>清除筛选<Icon id="close" size={13} /></button>}
        <button onClick={() => toggle('columns')} aria-haspopup="true" aria-label="属性" title="属性" aria-expanded={menu === 'columns'}>
          <Icon id="table" /><span>属性</span>
        </button>
        <button onClick={() => toggle('density')} aria-haspopup="true" aria-label="密度" title="密度" aria-expanded={menu === 'density'}>
          <Icon id="sliders" />
        </button>
        {menu && <div className="axis-menu">
          {menu === 'density' ? densities.map((title, i) =>
            <button key={title} aria-pressed={density === i} onClick={() => { setDensity(i); setMenu('') }}>
              {title}{density === i && <Icon id="check" />}</button>) :
            columns.map((column, i) => <button key={column.name} aria-pressed={visible[i]}
              onClick={() => setVisible(visible.map((v, k) => i === k ? !v : v))}>
              {column.name}{visible[i] && <Icon id="check" />}</button>)}
        </div>}
      </div>
      {error && <p role="alert">{error} <button onClick={retry}>重新加载</button></p>}
      <ProjectForm revision={revision} created={chooseProject} reload={reload} retry={retry} />
      {revision === undefined ? <p className="empty">{!error && '正在读取本地项目…'}</p> :
        projects.length === 0 ? <p className="empty">还没有项目，点击「新建项目」开始。</p> :
        <TaskSheet rows={tasks} kind={kind} visible={visible} selected={selected} select={select} toggleColumns={() => toggle('columns')} />}
      <footer className="axis-footer">
        {revision !== undefined && <span>{tasks.length} 项任务</span>}
        <span><i className="diamond" />里程碑</span>
        <button disabled={!tasks.length} onClick={locate} title="聚焦"><Icon id="focus" size={15} />聚焦</button>
        <button onClick={() => setFocus(!focus)} title="专注模式 (F)" aria-label="专注模式" aria-pressed={focus}><Icon id="expand" size={15} /></button>
      </footer>
    </div>
  </main>
}
