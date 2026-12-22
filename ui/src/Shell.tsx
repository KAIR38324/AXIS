import { useCallback, useEffect, useRef, useState, type FormEvent, type ReactElement } from 'react'
import {everything, normalize, projectRows, restricted, useVisibility, type Visibility} from './visibility'
import {HideMenu, VisibilityControls, type HideTarget} from './VisibilityControls'
import { call, subscribe, onNavigate, type Args } from './bridge'
import { Icon, Mark, marks } from './Marks'
import {menuMotion,notifySaved,useInteraction} from './Interaction'
import { colorStages } from './PlanBar'
import { useProjectOrder } from './ProjectOrder'
import { Appearance, BaselineLegend, Baselines, useComparison, type Catalog, type Choices } from './Baselines'
import { Preferences } from './Preferences'
import { Approval } from './Approval'
import { StartPage } from './StartPage'
import { useOpeningDay } from './useAgenda'
import { DailyOutline } from './DailyOutline'
import { LoadingRows, SelectionMarker, WorkspaceFrame } from './WorkspaceMotion'
import { Details } from './Details'
import { ProjectIcon,ProjectSettings } from './ProjectIcon'
import { today } from './axis'
import symbol from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import wordmark from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-wordmark.svg'
import './base.css'
import './selection.css'

import { Table,columnList,viewArgs,type Layout,type Bucket } from './Table'
import { useFields } from './Properties'
import { ViewMenu } from './ViewMenu'
import {Find} from './Find'
import {History} from './History'
import { QuickCreate, type NewItem } from './Selection'
import { delta, progress, isWorkItem, unfinishedRows, ProjectPicker, type Task, type Scope, type Project } from './TaskTree'

const views = { gantt: '甘特图', table: '任务表格', milestones: '里程碑' }
const icons = { gantt: 'chart', table: 'table', milestones: 'mile' } as const
type View = keyof typeof views
const densities = ['紧凑', '标准', '宽松']
const running = (row: Task) => row.kind === 'task' && progress(row) > 0 && progress(row) < 100
const unscheduled = (row: Task) => row.kind === 'task' && !(row.end || row.summary?.range?.[1])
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

function useWorkspace(project: string, kind: View, reload: number, bases: Choices, layout:Layout,scope?: Scope) {
  const catalog=useRef<{projects:Project[];sets:Project[];revision:number;reload:number}|null>(null)
  const [snapshot, setSnapshot] = useState<{
    buckets:Bucket[]
    project: string; kind: View; scope?: Scope; versions: Catalog; projects: Project[]; sets: Project[]; groups: Task[]; rows: Task[]; revision: number
  }>()
  const [error, setError] = useState('')
  useEffect(() => {
    let version = 0
    setError('')
    async function refresh(reuse=false):Promise<void> {
      const current = ++version
      try {
        // A pure navigation usually has the same catalog. Changes and retries
        // always read it again; reject a cache hit across workspace revisions.
        const cached=reuse && catalog.current?.reload===reload ? catalog.current : null
        const tree = cached ?? await read('tree.list', { catalog: true })
        if(current!==version)return
        const projects = cached?.projects ?? (tree.projects as Project[]).map((p, i) => ({
          ...p, name: p.name || p.id, icon: p.icon ?? marks[i % marks.length],
        }))
        const id = projects.find(p => p.id === project)?.id ?? projects[0]?.id
        const multi = project === '*'
        const view = await read('view.read', { ...viewArgs(layout), kind, compare: true, relations: true, bases, portfolio: multi,
          ...(multi ? scope : { project: id }) })
        if(current!==version)return
        if(cached && Number(view.revision)!==cached.revision)return refresh()
        const rows = view.rows as Task[]
        colorStages(rows)
        const totals = view.totals as Record<string, Task['summary']>
        if (multi && kind === 'milestones') {
          for (const node of rows) {
            if (!node.end) continue
            const [start, end] = totals[node.project]?.range ?? [node.end, node.end]
            totals[node.project] = { range: [start < node.end ? start : node.end, end > node.end ? end : node.end], progress: null }
          }
        }
        const groups = multi ? (view.projects as string[]).map(id => ({
          id, project: id, kind: 'project', phase:projects.findIndex(p=>p.id===id)%3, name: projects.find(p => p.id === id)?.name ?? id,
          summary: totals[id], icon:projects.find(p=>p.id===id)?.icon,
        })) : []
        if (version === current) {
          catalog.current={projects,sets:tree.sets as Project[],revision:Number(view.revision),reload}
          setSnapshot({ project, kind, scope, buckets:view.groups as Bucket[],versions: view.versions as Catalog, projects, sets: tree.sets as Project[], groups, rows, revision: Number(view.revision) })
          setError('')
        }
      } catch {
        if (version === current) setError('无法读取本地项目，请重新加载。')
      }
    }
    const off = subscribe(()=>{catalog.current=null;void refresh()})
    void refresh(true)
    return () => { ++version; off() }
  }, [project, kind, reload, bases, scope,layout])
  // Keep project navigation available while a different selection is loading.
  const current = snapshot?.project === project && snapshot.kind === kind && snapshot.scope === scope ? snapshot : undefined
  return { buckets:current?.buckets,versions: current?.versions, projects: snapshot?.projects, sets: snapshot?.sets, groups: current?.groups, rows: current?.rows, revision: current?.revision, error }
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
        <ProjectIcon icon={icon} select={setIcon} disabled={saving}/>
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

export function Shell(): ReactElement {
  useInteraction()
  const [project, setProject] = useState('*')
  const [kind, setKind] = useState<View>('gantt')
  const [reload, setReload] = useState(0)
  const retry = () => setReload(n => n + 1)
  const [scope, setScope] = useState<Scope>()
  const [focusTarget, setTarget] = useState<{ id: string; date?: string }>()
  const [planDay, setPlanDay] = useState<string>()
  const comparison = useComparison()
  const [layout,setLayout]=useState<Layout>({})
  const [config,configure]=useState(false)
  const [library,browse]=useState<''|'active'|'archived'|'history'>('')
  const [epoch,refreshView]=useState(0)
  const { buckets,versions, projects:catalog = [], sets = [], groups:partitions = [], rows = [], revision, error } =
    useWorkspace(project, kind, reload, comparison.bases, layout,scope)
  const {projects,groups,moveProject}=useProjectOrder(catalog,partitions)
  const active = project === '*' ? undefined : projects.find(p => p.id === project) ?? projects[0]
  const version = active && versions?.[active.id]?.find(v => v.base === comparison.bases[active.id])
  const baseLabel = active ? version?.name ?? '原始基线' :
    groups.some(g => comparison.bases[g.id]) ? '项目基线' : '原始基线'
  const [width, setWidth] = useState(205)
  const [collapsed, setCollapsed] = useState(false)
  const [mobile, setMobile] = useState(innerWidth <= 900)
  const [panel, setPanel] = useState(false)
  const [personal,setPersonal] = useState(false)
  const [dayProject,setDayProject]=useState<string>()
  const [monthView,setMonthView]=useState(false)
  const [routeSeq,changeRoute]=useState(0)
  const openingDate = planDay ?? today()
  const opening = useOpeningDay(personal,openingDate,routeSeq)
  const [details,inspect]=useState('')
  const [settings,editProject]=useState<Project>()
  const [links,setLinks]=useState(()=>{
    try{return localStorage.getItem('axis-show-dependencies')==='1'}catch{return false}
  })
  function showLinks(enabled:boolean){
    setLinks(enabled)
    try{localStorage.setItem('axis-show-dependencies',enabled?'1':'0')}catch{/* session only */}
  }
  const [demoBusy,setDemoBusy]=useState(false)
  const [home,setHome]=useState(true)
  const [demoError,setDemoError]=useState('')
  async function importDemo(){
    if(demoBusy || revision===undefined)return
    setDemoBusy(true)
    setDemoError('')
    setMenu('')
    try{
      await read('demo.import',{revision})
      enterProject('*')
      refreshView(n=>n+1)
      showLinks(true)
      notifySaved('已导入 3 个示范项目，今日安排可在「我的一天」查看')
    }catch(e){setDemoError(e instanceof Error?e.message:'导入失败，请重新尝试')}
    finally{setDemoBusy(false)}
  }
  const [focus, setFocus] = useState(false)
  const [density, setDensity] = useState(1)
  const definitions=useFields(active?[active.id]:groups.map(g=>g.id))
  const fields=columnList(kind,definitions,layout)
  const [menu, setMenu] = useState('')
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState(-1)
  const [pendingOnly,setPendingOnly] = useState(false)
  const overview = project==='*' && kind==='gantt'
  const pending = overview && pendingOnly
  const visibility=useVisibility(project)
  const visibilityValue=kind==='gantt'?visibility.current:everything
  const adjusted=restricted(visibilityValue)
  const [hideTarget,setHideTarget]=useState<HideTarget>()
  const closeHide=useCallback(()=>setHideTarget(undefined),[])
  function changeVisibility(next:Visibility){
    visibility.change(next)
    select('')
    closeHide()
  }
  function hideItem(id:string,branch:boolean){
    changeVisibility({...visibilityValue,isolate:id===visibilityValue.isolate?undefined:visibilityValue.isolate,
      included:visibilityValue.included?.filter(item=>item!==id),
      hidden:[...visibilityValue.hidden.filter(h=>h.id!==id),{id,branch}]})
  }
  const [selected, select] = useState('')
  const [draft, create] = useState<NewItem>()
  function newItem(seed:NewItem={}) {
    if (revision===undefined) return
    if (!projects.length) return createProject()
    const row = [...rows,...groups].find(r=>r.id===selected)
    const project = seed.project ?? row?.project ?? active?.id
    const parent = row && (row.kind==='stage'||row.kind==='project') ? row.id : row?.parent
    create({project,parent:parent ?? project,kind:kind==='milestones'?'milestone':'task',...seed})
  }
  const shown = !focus && (mobile ? panel : !collapsed)
  const search = useRef<HTMLInputElement>(null)
  const matches = (pending?unfinishedRows(rows):rows).filter(r => !query || r.name?.toLowerCase().includes(query.trim().toLowerCase()))
  const candidates = matches.filter(r => filters[filter]?.match(r) ?? true)
  const shownProjects = new Set(candidates.map(t => t.project))
  const filtered = !!query || filter >= 0 || !!layout.group?.length || !!layout.sort?.length || !!layout.range || !!Object.keys(layout.where??{}).length
  const {tasks,groups:displayGroups,parents}=projectRows(rows,groups,candidates,filtered || pending ?
    groups.filter(g=>shownProjects.has(g.id)):groups,visibilityValue)

  function chooseProject(id: string) {
    setLayout({})
    setMonthView(false)
    setDayProject(undefined)
    setPersonal(false)
    setScope(undefined)
    setTarget(undefined)
    setMenu('')
    setProject(id)
    setQuery('')
    setFilter(-1)
    select('')
    setPanel(false)
  }
  function enterProject(id:string) {
    chooseProject(id)
    setKind('gantt')
    setHome(false)
  }
  function openStart() {
    // A second launch must not discard an in-progress form or editor.
    if(document.querySelector('dialog[open], [contenteditable="true"]:focus'))return
    chooseProject('*')
    setKind('gantt')
    setFocus(false)
    setDemoError('')
    setHome(true)
  }
  useEffect(() => onNavigate(target => {
    if (!Object.keys(target).length || document.querySelector('.dailyDemo [data-axis-draft],dialog[open]')) return
    if(target.view==='start'){openStart();return}
    setHome(false)
    const date = typeof target.date === 'string' ? target.date : undefined
    const id = typeof target.id === 'string' ? target.id : ''
    if (target.view === 'day' || target.view === 'month') {
      setDayProject(typeof target.project==='string'?target.project:undefined)
      setMonthView(target.view==='month')
      changeRoute(n=>n+1)
      setPlanDay(date)
      setPersonal(true)
      setPanel(false)
      return
    }
    chooseProject(typeof target.project === 'string' ? target.project : project)
    if(id)setPendingOnly(false)
    setKind(target.view === 'table' || target.view === 'milestones' ? target.view : 'gantt')
    if (id || date) setTarget({id, date})
  }), [project])
  function revealSearch() {
    setMenu('')
    browse('active')
  }

  useEffect(() => {
    const onResize = () => {
      setMobile(innerWidth <= 900)
      if (innerWidth > 900) setPanel(false)
    }
    function onKey(e: KeyboardEvent) {
      if (home || personal || e.defaultPrevented || e.isComposing || document.querySelector('dialog[open]')) return
      if (e.key === 'Escape') {
        if (menu) {
          document.querySelector<HTMLElement>('.axis-work [aria-haspopup][aria-expanded=true]')?.focus({preventScroll:true})
          setMenu('')
        }
        else if (panel) setPanel(false)
        else if (focus) setFocus(false)
        else select('')
        return
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        revealSearch()
      }
      if (e.ctrlKey || e.metaKey || e.altKey || e.repeat ||
          (e.target as Element).closest('input,textarea,select,[contenteditable]')) return
      if(e.key==='/'){e.preventDefault();revealSearch();return}
      if (e.key.toLowerCase()==='n') {
        e.preventDefault()
        setMenu('')
        newItem()
      }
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
  }, [home, personal, menu, mobile, panel, focus, selected, revision, project, kind, scope])

  function locate() {
    const target = tasks.find(t => t.id === selected) ?? tasks.find(running) ?? tasks[0]
    if (!target) return
    setTarget({ id: target.id })
  }
  const toggle = (key: string) => setMenu(menu === key ? '' : key)
  const resize = (next: number) => setWidth(Math.min(315, Math.max(182, next)))
  const dates = tasks.flatMap(t => [t.start, t.end]).filter((v): v is string => !!v).sort()
  const month = (iso: string) => iso.slice(0, 4) + ' 年 ' + Number(iso.slice(5, 7)) + ' 月'
  const timeTools = useRef<HTMLDivElement>(null)
  const period = dates.length ? [...new Set([month(dates[0]), month(dates.at(-1)!)])].join(' – ') : '全部日期'

  const preference = JSON.stringify(['axis-fold', kind, active?.id ?? '*', scope])
  function applyView(next:Layout){
    setPendingOnly(!!next.pendingOnly)
    const view:View=next.kind==='milestones'||next.kind==='table'?next.kind:'gantt'
    if(view==='gantt')visibility.change(normalize(next.visibility),next.project??'*')
    const nextScope=next.sets||next.projects?{sets:next.sets??[],projects:next.projects??[]}:undefined
    const key=JSON.stringify(['axis-fold',view,next.project??'*',nextScope])
    try{localStorage.setItem(key,JSON.stringify([...(next.collapsed??[]).map(id=>[id,false]),...(next.expanded??[]).map(id=>[id,true])]))}catch{/* temporary view */}
    setProject(next.project??'*');setScope(nextScope);setKind(view);setLayout(next)
    if(next.bases)for(const p of projects)comparison.compare(p.id,next.bases[p.id])
    setFilter(next.filter??-1);setQuery(next.query??'');setLinks(!!next.links)
    setDensity(next.density==='compact'?0:next.density==='large'?2:1)
    configure(false);refreshView(n=>n+1)
  }
  if(!home && personal && opening?.sheet)return <Appearance.Provider value={comparison}>
    <DailyOutline project={dayProject} key={routeSeq} initial={opening.sheet} startMonth={monthView} open={inspect} home={openStart}
      goProject={id=>enterProject(id||active?.id||'*')}/>
    {details && <Details id={details} close={()=>inspect('')} projects={projects} bases={comparison.bases}/>}
  </Appearance.Provider>
  if(home)return <Appearance.Provider value={comparison}><StartPage projects={projects} groups={groups} rows={rows}
    loading={revision===undefined} busy={demoBusy} error={error||demoError}
    retry={()=>{setDemoError('');retry()}} create={createProject} enter={enterProject} importDemo={importDemo}
    day={()=>{setPlanDay(undefined);setPersonal(true);setHome(false)}}>
    <ProjectForm revision={revision} created={enterProject} reload={reload} retry={retry}/>
  </StartPage></Appearance.Provider>
  return <Appearance.Provider value={comparison}><main data-axis-ready="" className="axis-shell" data-density={density}>
    {mobile && shown && <button aria-label="关闭导航" className="axis-scrim" onClick={() => setPanel(false)} />}
    <div hidden={focus || (mobile && !panel)} className="axis-nav">
      <nav className="axis-rail" aria-label="项目">
        <SelectionMarker rail/>
        <button className="axis-brand" aria-label="开始" title="返回开始页" onClick={openStart}><img width={30} height={30} src={symbol} alt="AXIS" />开始</button>
        {projects.map(p => <button key={p.id} aria-label={p.name} title={p.name} className="axis-space"
          onContextMenu={e=>{e.preventDefault();editProject(p)}}
          aria-pressed={!personal && p.id === active?.id} onClick={() => chooseProject(p.id)}><Mark id={p.icon} size={43} /></button>)}
        <button className="axis-space overview" aria-label="全部项目" title="全部项目" aria-pressed={!personal && project === '*'}
          disabled={revision === undefined && projects.length === 0}
          onClick={() => chooseProject('*')}><Icon id="layers" size={20} /></button>
        <button className="add-project" aria-label="新建项目" title="新建项目" onClick={createProject}><Icon id="add" size={20} /></button>
      </nav>
      <aside data-testid="side" hidden={!shown} style={{ width }}>
        <div className="axis-logo">
          <img width={61} height={19} src={wordmark} alt="AXIS" />
          <button title="收起侧栏" aria-label="收起侧栏" onClick={() => mobile ? setPanel(false) : setCollapsed(true)}><Icon id="panel" /></button>
        </div>
        <div className="axis-views">
          <SelectionMarker/>
          <label className="axis-search"><Icon id="search" size={16} />
            <input ref={search} aria-label="搜索任务" type={library?'text':'search'} value={query} placeholder="搜索任务" onChange={e => {setPersonal(false);setQuery(e.target.value)}}
              onKeyDown={e=>{if(e.key==='Escape')setQuery('');if(e.key==='Enter')revealSearch()}}/>
            {!query && <kbd onClick={e=>{e.preventDefault();revealSearch()}}>Ctrl K</kbd>}
          </label>
          <button data-view="day" aria-pressed={personal} onClick={()=>{setPlanDay(undefined);setPersonal(true);setPanel(false);setMenu('');setFilter(-1);setQuery('')}}>
            <Icon id="calendar" size={18}/>我的一天</button>
          <h2>项目视图</h2>
          {(Object.keys(views) as View[]).map(key =>
            <button data-view={key} key={key} aria-pressed={!personal && kind === key} onClick={() => { if(key!==kind)setLayout({});setPersonal(false);setKind(key); setPanel(false); setFilter(-1) }}>
              <Icon id={icons[key]} size={18} />{views[key]}</button>)}
          <button onClick={()=>browse('history')}><Icon id="history" size={18}/>变更历史</button>
          <button onClick={()=>browse('archived')}><Icon id="layers" size={18}/>归档与回收站</button>
          <h2>重点关注</h2>
          {filters.map((f, i) => <button className={f.icon} key={i} aria-pressed={filter === i}
            onClick={() => { setPersonal(false); setFilter(i === filter ? -1 : i); setPanel(false) }}>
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
    {/* Keep the sticky grid still when filtering within the same portfolio. */}
    <WorkspaceFrame identity={personal?'day':JSON.stringify([kind, active?.id])} pending={personal?!opening:revision===undefined}
      failed={personal?!!opening?.error:!!error}>
      <header className="axis-top">
        {!shown && !focus && <button title="展开侧栏" aria-label="展开侧栏"
          onClick={() => mobile ? setPanel(true) : setCollapsed(false)}><Icon id="panel" /></button>}
        {personal ? <><Icon id="people"/><strong>个人工作区</strong></> : <>
          {active && <button aria-label="编辑项目" title="项目属性" onClick={()=>editProject(active)}><Mark id={active.icon} size={26} /></button>}
          <div className="project-switch">
            <button aria-label="切换项目" aria-haspopup="true" aria-expanded={menu==='switch'} onClick={()=>toggle('switch')}>
              {!active && <Icon id="layers" size={19}/>}
              <strong title={active?.name}>{active?.name ?? '总览'}</strong><Icon id="down" size={14}/>
            </button>
            {menu==='switch' && <div className="axis-menu" ref={menuMotion} aria-label="项目列表">
              <button aria-pressed={!active} onClick={()=>chooseProject('*')}><Icon id="layers" size={19}/>总览{!active&&<Icon id="check" size={15}/>}</button>
              {projects.map(p=><button key={p.id} aria-pressed={active?.id===p.id} onClick={()=>chooseProject(p.id)}>
                <Mark id={p.icon} size={20}/><strong>{p.name}</strong>{active?.id===p.id&&<Icon id="check" size={15}/>}
              </button>)}
            </div>}
          </div>
        </>}
        <span className="axis-slash">/</span>
        <h1>{personal?'我的一天':views[kind]}</h1>
        <Approval />
        {projects.length ? <div className="quick-actions">
          <button className="primary" onClick={()=>newItem()} aria-label="新建任务" title="新建任务 (N)">
            <Icon id="add" /><span>新建任务</span></button>
          <button aria-label="更多新建方式" aria-haspopup="true" aria-expanded={menu==='create'}
            onClick={()=>toggle('create')}><Icon id="down" size={14}/></button>
          {menu==='create' && <div className="axis-menu" ref={menuMotion}>
            <button onClick={()=>{setMenu('');newItem({kind:'stage'})}}>新建阶段</button>
            <button onClick={()=>{setMenu('');newItem({kind:'milestone'})}}>新建里程碑</button>
            {rows.some(r=>r.id===selected && r.kind==='task') &&
              <button onClick={()=>{setMenu('');newItem({kind:'task',parent:selected})}}>新建子任务</button>}
            <button onClick={()=>{setMenu('');createProject()}}>新建项目</button>
            <button disabled={demoBusy} onClick={importDemo}>导入示范项目</button>
          </div>}
        </div> : <button className="primary" onClick={createProject} aria-label="新建项目" title="新建项目">
          <Icon id="add" /><span>新建项目</span></button>}
      </header>
      {!personal && <div className="axis-tools">
        {project === '*' && !!projects.length && <button aria-label="选择项目" title="选择项目组合" aria-haspopup="true"
          aria-expanded={menu === 'projects'} onClick={() => toggle('projects')}>
          <Icon id="filter"/><span>{scope ? '已选 ' + groups.length + ' 个项目' : '选择项目'}</span>
        </button>}
        {overview && !!projects.length && <button className="pending-toggle" aria-label="仅看未完成"
          aria-pressed={pending} title={pending?'显示全部任务':'仅看未完成'}
          onClick={()=>{setPendingOnly(!pending);setMenu('');select('')}}>
          <Icon id="run" size={16}/><span>仅看未完成</span>
        </button>}
        {kind === 'gantt' ? <div className="time-tools" ref={timeTools} /> : <b title={period}>{period}</b>}
        {(query || filter >= 0) && <button onClick={() => { setQuery(''); setFilter(-1) }}>清除筛选<Icon id="close" size={13} /></button>}
        {versions && !!(active || groups.length) && <button className="base-toggle" aria-label="对比基线"
          title="对比基线" aria-haspopup="true" aria-expanded={menu === 'baseline'} onClick={() => toggle('baseline')}>
          <Icon id="layers" /><span>{comparison.hidden ? '隐藏基线' : baseLabel}</span>
        </button>}
        {visibilityValue.isolate&&<button className="visibility-exit" aria-label="退出单独显示" title="退出单独显示"
          onClick={()=>changeVisibility({...visibilityValue,isolate:undefined})}>
          <span>退出单独显示</span><Icon id="close" size={14}/>
        </button>}
        {kind==='gantt' && !!projects.length && <button className="visibility-toggle" onClick={()=>toggle('visibility')}
          aria-haspopup="true" aria-label="显示内容" aria-expanded={menu==='visibility'} aria-pressed={adjusted}
          title={adjusted?'显示内容 · 已隐藏部分条目':'显示内容'}><Icon id="eye"/></button>}
        <button onClick={() => toggle('columns')} aria-haspopup="true" aria-label="属性" title="属性" aria-expanded={menu === 'columns'}>
          <Icon id="table" /><span>属性</span>
        </button>
        <button onClick={() => toggle('density')} aria-haspopup="true" aria-label="密度" title="密度" aria-expanded={menu === 'density'}>
          <Icon id="sliders" />
        </button>
        <button aria-label="视图设置" title={layout.name??'视图设置'} onClick={()=>configure(true)}><Icon id="settings" /></button>
        {menu==='visibility'? <div className="axis-menu visibility-panel" ref={menuMotion}>
          <VisibilityControls value={visibilityValue} change={changeVisibility} overview={overview} rows={[...groups,...rows]}/>
        </div> : menu === 'baseline' ? versions && <Baselines project={active?.id ?? '*'} groups={groups}
          rows={rows} versions={versions} revision={revision} selected={selected} /> : menu === 'projects' ? <ProjectPicker projects={projects} sets={sets} scope={scope}
          apply={next => { chooseProject('*'); setScope(next) }} /> : menu && menu!=='switch' && menu!=='create' && <div className="axis-menu" ref={menuMotion}>
          {menu==='density' && <button aria-pressed={links} onClick={()=>{showLinks(!links);setMenu('')}}>
            依赖连线{links && <Icon id="check"/>}</button>}
          {menu === 'density' ? densities.map((title, i) =>
            <button key={title} aria-pressed={density === i} onClick={() => { setDensity(i); setMenu('') }}>
              {title}{density === i && <Icon id="check" />}</button>) :
            <>{fields.map(column => <button key={column.field} aria-pressed={column.visible} data-testid={'hide-'+column.field}
              onClick={() => setLayout({...layout,columns:fields.map(c=>c===column?{...c,visible:!c.visible}:c)})}>
              {column.name}{column.visible && <Icon id="check" />}</button>)}
              <button data-testid="reset-columns" onClick={()=>setLayout({...layout,columns:undefined,frozen:undefined})}>还原默认列</button></>}
        </div>}
      </div>}
      {error && <p role="alert">{error} <button onClick={retry}>重新加载</button></p>}
      <ProjectForm revision={revision} created={chooseProject} reload={reload} retry={retry} />
      {settings&&<ProjectSettings project={settings} initial={marks[Math.max(0,projects.findIndex(p=>p.id===settings.id))%marks.length]}
        revision={revision} close={()=>editProject(undefined)} inspect={()=>{inspect(settings.id);editProject(undefined)}}/>}
      {draft && <QuickCreate seed={draft} projects={active?[active]:projects.filter(p=>groups.some(g=>g.id===p.id))}
        rows={rows} revision={revision!} finish={(id,type)=>{
          create(undefined)
          if (id) {
            notifySaved('已创建'+(type==='stage'?'阶段':type==='milestone'?'里程碑':'任务'))
            setPersonal(false);setQuery('');setFilter(-1)
            if (kind==='milestones' && type!=='milestone') setKind('gantt')
            setTarget({id});select(id)
          }
        }}/>}
      {details && <Details id={details} close={()=>inspect('')} projects={projects} bases={comparison.bases}/>}
      {library==='history'?<History close={()=>browse('')}/>:library&&<Find initial={library} projects={projects}
        close={id=>{browse('');if(id&&!personal&&tasks.some(t=>t.id===id)){setTarget({id});select(id)}}}/>}
      {hideTarget && <HideMenu target={hideTarget} hide={hideItem} close={closeHide}
        isolate={()=>changeVisibility({...visibilityValue,isolate:hideTarget.row.id})}/>}
      {config&&<ViewMenu projects={projects} sets={sets} definitions={definitions} selected={selected} rows={[...groups,...rows]}
        layout={{...layout,kind,columns:fields,project:active?.id,projects:scope?.projects,sets:scope?.sets,query,filter,links,
          visibility:kind==='gantt'?visibilityValue:undefined,pendingOnly:pending,
          density:['compact','standard','large'][density],bases:comparison.bases}} preference={preference} apply={applyView} close={()=>configure(false)}/>}
      {demoError && <div className="schedule-error" role="alert">{demoError}<button onClick={()=>setDemoError('')}>关闭</button></div>}
      {personal ? (opening?.error?<p role="alert">{opening.error}<button onClick={openStart}>返回开始页</button></p>:<LoadingRows/>) :
        revision === undefined ? (!error && <LoadingRows/>) :
        projects.length === 0 ? <section className="demo-start">
          <svg viewBox="0 0 124 76" width="124" height="76" aria-hidden="true">
            <rect x="5" y="4" width="114" height="68" rx="12" fill="#f6f7fc" stroke="#e4e7f0"/>
            <path d="M24 13v49m25-49v49m25-49v49m25-49v49" stroke="#e4e7f0"/>
            <path d="M55 21h9v16h8M91 38h10v10H56v7" stroke="#858da9" fill="none" strokeDasharray="3 3"/>
            <rect x="18" y="16" width="38" height="10" rx="4" fill="#9386f8"/>
            <rect x="69" y="32" width="24" height="10" rx="4" fill="#43c2ae"/>
            <rect x="41" y="51" width="33" height="10" rx="4" fill="#629ef4"/>
          </svg>
          <h2>从第一个项目开始</h2>
          <p>新建空白项目，或导入三个并行项目，体验跨项目排期和「我的一天」。</p>
          <div><button className="primary" onClick={createProject}><Icon id="add"/>新建空白项目</button>
          <button className="demo-import" aria-label="导入示范项目" disabled={demoBusy} onClick={importDemo}>{demoBusy?'正在导入…':'从参考样式开始'}</button></div>
        </section> :
      <Table key={preference+epoch} view={{ rows: tasks, pending, moveProject, groups: displayGroups,
          parents, sourceRows:rows, hideItem, visibility:visibilityValue, openHide:setHideTarget, restore:()=>changeVisibility(everything),
          filtered, preference, kind, timeTools, revision, label: views[kind], fields,definitions,layout,buckets,projects,selected, select, focusTarget, density, newItem, inspect, links,
          revealLinks:()=>showLinks(true), consumeFocus: () => setTarget(undefined), toggleColumns: () => toggle('columns') }} />}
      {!personal && <footer className="axis-footer">
        {revision !== undefined && <span>{adjusted?tasks.length+displayGroups.length+' 个条目':tasks.filter(isWorkItem).length+' 项任务'}</span>}
        {kind === 'gantt' && <BaselineLegend label={baseLabel} />}
        {!visibilityValue.excluded.includes('milestone')&&<span><i className="diamond" />里程碑</span>}
        <button disabled={!tasks.length} onClick={locate} title="聚焦"><Icon id="focus" size={15} />聚焦</button>
        <button onClick={() => setFocus(!focus)} title="专注模式 (F)" aria-label="专注模式" aria-pressed={focus}><Icon id="expand" size={15} /></button>
      </footer>}
    </WorkspaceFrame>
  </main></Appearance.Provider>
}
