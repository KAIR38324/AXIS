import { createContext, useContext, useEffect, useRef, useState, type DragEvent, type MouseEvent, type ReactElement } from 'react'
import { call, type Data } from './bridge'
import { Scheduling } from './drag'
import {useModal} from './Interaction'
import type { Project, Task } from './TaskTree'
import { Icon } from './Marks'
import { today, serial } from './axis'

type Kind = 'task' | 'stage' | 'milestone'
export type NewItem = { kind?: Kind; project?: string; parent?: string; start?: string; end?: string }
const labels = { task:'任务', stage:'阶段', milestone:'里程碑' }

export function QuickCreate({ seed, projects, rows, revision, finish }: {
  seed: NewItem; projects: Project[]; rows: Task[]; revision: number; finish(id?:string,kind?:Kind): void
}) {
  const [kind, type] = useState<Kind>(seed.kind ?? 'task')
  const [project, setProject] = useState(seed.project ?? (projects.length === 1 ? projects[0].id : ''))
  const [parent, setParent] = useState(seed.parent || project)
  const [name, setName] = useState('')
  const [start, from] = useState(()=>seed.start ?? today())
  const [end, to] = useState(seed.end ?? start)
  const span=start && end && start<=end ? serial(end)-serial(start)+1 : 0
  function setRange(day:string) {
    from(day)
    to(day)
    setError('')
  }
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [initial] = useState(revision)
  const dirty = name.length > 0
  const dialog = useModal()
  const backdropPress = useRef(false)
  function onBackdrop(event: MouseEvent<HTMLDialogElement>) {
    if (event.target !== event.currentTarget) return false
    const {left,right,top,bottom} = event.currentTarget.getBoundingClientRect()
    return event.clientX < left || event.clientX >= right || event.clientY < top || event.clientY >= bottom
  }
  const choices = rows.filter(r=>r.project === project && (r.kind === 'stage' || (kind !== 'stage' && r.kind==='task')))
  const container = choices.find(r=>r.id===parent)?.id ?? project
  useEffect(()=>{
    dialog.current?.querySelector('input')?.focus()
    return () => { void call('ui.draft',{dirty:false}).catch(()=>{}) }
  },[])
  useEffect(()=>{
    void call('ui.draft',{dirty}).catch(()=>setError('无法同步输入状态，请先保存再退出。'))
  },[dirty])
  async function submit() {
    if (!name.trim() || !project || busy) return
    if (kind === 'task' && (Boolean(start)!==Boolean(end) || start>end)) {
      setError('请填写完整的起止日期，结束日不能早于开始日。也可以都留空。')
      return
    }
    setBusy(true)
    try {
      const dates = kind === 'milestone' ? {date:start || null} : kind === 'task' && start ? {start,end} : {}
      const result = await call(kind === 'milestone' ? 'node.create' : kind+'.create',
        {parent:container, name:name.trim(), ...dates, revision:initial})
      if (result.code) throw new Error(String(result.message || '创建失败'))
      finish(String(result.id),kind)
    } catch (err) {
      setError(err instanceof Error ? err.message : '未保存，请重试。')
      setBusy(false)
    }
  }
  return <dialog ref={dialog} className="project-form item-create" aria-label={'新建'+labels[kind]}
    onPointerDown={event=>{backdropPress.current = event.button === 0 && onBackdrop(event)}}
    onPointerCancel={()=>{backdropPress.current = false}}
    onClick={event=>{
      const dismiss = backdropPress.current && onBackdrop(event)
      backdropPress.current = false
      if (dismiss && !busy) finish()
    }}
    onCancel={event=>{event.preventDefault();if(!dirty && !busy)finish()}}>
    <form onSubmit={e=>{e.preventDefault();void submit()}}>
      <header>
        <h2><span><Icon id={kind==='milestone'?'mile':kind==='stage'?'layers':'run'} size={19}/></span>新建{labels[kind]}</h2>
        <button type="button" aria-label="关闭" disabled={busy} onClick={()=>finish()}><Icon id="close"/></button>
      </header>
      <fieldset disabled={busy}>
        <div className="create-type" role="group" aria-label="类型">
          {(Object.keys(labels) as Kind[]).map(k=><button type="button" key={k} aria-pressed={kind===k}
            onClick={()=>{type(k);setError('');if(k==='milestone'&&!start)setRange(today())}}>
            <Icon id={k==='task'?'run':k==='stage'?'layers':'mile'} size={16}/>{labels[k]}
          </button>)}
        </div>
        <input className="create-name" aria-label="名称" data-axis-draft="" data-initial-focus=""
          placeholder={'输入'+labels[kind]+'名称'} value={name} onChange={e=>setName(e.target.value)} required/>
        <div className="create-pair">
          <label>所属项目<span className="create-field"><Icon id="layers" size={16}/>
            <select aria-label="所属项目" value={project} required onChange={e=>{setProject(e.target.value);setParent(e.target.value)}}>
              <option value="" disabled>选择项目</option>
              {projects.map(p=><option key={p.id} value={p.id}>{p.name}</option>)}
            </select><Icon id="down" size={14}/></span></label>
          <label>上级<span className="create-field"><Icon id="child" size={16}/>
            <select aria-label="上级" value={container} onChange={e=>setParent(e.target.value)}>
              <option value={project}>项目根目录</option>
              {choices.map(r=><option key={r.id} value={r.id}>{'　'.repeat(Math.min(5,r.depth ?? 0))}{r.name || r.id}</option>)}
            </select><Icon id="down" size={14}/></span></label>
        </div>
        {kind==='stage' ? <div className="create-dates">
          <div className="create-schedule"><strong>阶段排期</strong><small>自动汇总</small></div>
          <div className="create-pair">
            <div>开始日期<span className="create-field stage-date"><Icon id="calendar" size={16}/>子项最早开始日</span></div>
            <div>结束日期<span className="create-field stage-date"><Icon id="calendar" size={16}/>子项最晚结束日</span></div>
          </div>
        </div> : <div className="create-dates">
          <div className="create-schedule">
            <strong>{kind==='task'?'计划排期':'里程碑日期'}</strong>
            {kind==='task' && <small>{span?span+' 天':!start&&!end?'未排期':''}</small>}
            <button type="button" onClick={()=>setRange(today())}>今天</button>
            {kind==='task' && <button type="button" onClick={()=>setRange('')}>暂不排期</button>}
          </div>
          <div className="create-pair">
            <label>{kind==='task'?'开始日期':'日期'}
              <span className="create-field"><Icon id="calendar" size={16}/>
                <input type="date" required={kind==='milestone'} value={start} onChange={e=>{
                  const day=e.target.value
                  if(day&&(!end||end<day||end===start))to(day)
                  from(day);setError('')
                }}/></span></label>
            {kind==='task' && <label>结束日期<span className="create-field"><Icon id="calendar" size={16}/>
              <input type="date" value={end} onChange={e=>{
                to(e.target.value);if(!start)from(e.target.value);setError('')
              }}/></span></label>}
          </div>
        </div>}
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <div className="form-actions">
        <button type="button" disabled={busy} onClick={()=>finish()}>取消</button>
        <button className="primary" disabled={busy || !name.trim() || !project}><Icon id="add" size={15}/>{busy?'创建中…':'创建'}</button>
      </div>
    </form>
  </dialog>
}

export function selection(ids:string[],anchor:string,action:string):string[] {
  if (action==='toggle') return ids.includes(anchor) ? ids.filter(id=>id!==anchor) : [...ids,anchor]
  if (action==='clear') return []
  return [anchor]
}

export function useSelection(rows: Task[]) {
  const [ids, set] = useState<string[]>([])
  const anchor = useRef('')
  const selected = ids.filter(id=>rows.some(row=>row.id===id))
  function pick(id:string, e:MouseEvent) {
    e.stopPropagation()
    const end = rows.findIndex(row=>row.id===id)
    const start = rows.findIndex(row=>row.id===anchor.current)
    if (e.shiftKey && start>=0) {
      set(rows.slice(Math.min(start,end),Math.max(start,end)+1).map(row=>row.id))
      return true
    } else {
      anchor.current=id
      const next=selection(selected,id,e.ctrlKey||e.metaKey?'toggle':selected.length===1 && selected[0]===id?'clear':'replace')
      set(next)
      return next.includes(id)
    }
  }
  const clear = () => {set([]);anchor.current=''}
  return {ids:selected,pick,clear,rows}
}
export const Multi = createContext<ReturnType<typeof useSelection>|null>(null)

export function BatchBar({ids}:{ids:string[]}):ReactElement {
  const {clear,rows} = useContext(Multi)!
  const {save,busy} = useContext(Scheduling)!
  const [priority, value] = useState('')
  const [archiving, ask] = useState(false)
  const items = rows.filter(row=>ids.includes(row.id))
  const tasks = items.filter(r=>r.kind==='task'||r.kind==='project')
  async function apply(archive=false) {
    const ops = archive ? items.map(r=>({op:'archive', id:r.id})) :
      tasks.map(r=>({op:r.kind+'.edit',id:r.id,priority}))
    if (await save({op:'batch',args:{ops}})) clear()
  }
  return <div className="batch-bar" role="toolbar" aria-label="批量操作">
    <b>已选 {ids.length} 项</b>
    {archiving ? <>
      <button disabled={busy} onClick={()=>ask(false)}>取消</button>
      <button disabled={busy} onClick={()=>void apply(true)}>确认归档</button>
    </> : <>
      {tasks.length>0 && <>
        <select aria-label="批量优先级" value={priority} onChange={e=>value(e.target.value)}>
          <option value="" disabled>优先级 · {tasks.length} 项</option>
          <option value="high">高</option><option value="medium">中</option><option value="low">低</option>
        </select>
        <button disabled={!priority || busy} onClick={()=>void apply()}>应用</button>
      </>}
      <button disabled={busy} onClick={()=>ask(true)}>归档</button>
      <button onClick={clear} aria-label="清除选择">×</button>
    </>}
  </div>
}

type Migration = { args:Data; result:Data; from:string; to:string; title:string; details:string[][] }
async function describeMigration(args:Data,result:Data,rows:Task[]):Promise<Migration> {
  const byId = new Map(rows.map(r=>[r.id,r]))
  const title = (id:unknown) => byId.get(String(id))?.name || String(id)
  const path: string[] = []
  let cursor = String(result.parent)
  const seen = new Set<string>()
  while (cursor && !seen.has(cursor)) {
    seen.add(cursor)
    path.unshift(title(cursor))
    if (cursor===result.targetProject) break
    const entry = byId.get(cursor)
    cursor = String(entry?.parent ?? result.targetProject)
  }
  const mapping = result.mapping as Record<string,string|null>
  const fields = new Map<string,string>()
  if (Object.keys(mapping).length) {
    const lists = await Promise.all([result.sourceProject,result.targetProject].map(project=>
      call('field.list',{project,includeArchived:true})))
    for (const list of lists) {
      if (!Array.isArray(list.fields)) throw new Error('无法读取字段名称，请重新预览。')
      for (const field of list.fields) fields.set(field.id,field.name)
    }
  }
  const details = [
    ['移动内容',...(result.ids as string[]).map(title)],
    ['字段映射',...Object.entries(mapping).map(([a,b])=>
      (fields.get(a) ?? a)+' → '+(b ? fields.get(b) ?? b : '保留原值'))],
    ['留在原项目的基线',...Object.entries(result.baseline as Record<string,string[]>).map(([id,bases])=>
      title(id)+' · '+bases.join('、'))],
    ['受影响的绑定节点',...(result.bindings as string[]).map(id=>{
      const target=byId.get(id)?.bind
      return title(id)+(target?' → '+title(target):'')
    })],
  ]
  return {args,result,details,from:title(result.sourceProject),to:path.join(' / '),title:title(args.id)}
}
export function useHierarchy(rows:Task[], revision:number, sorted:boolean, locate:(id:string)=>void,
  moveProject:(id:string,target:string,after:boolean)=>void, schedule:NonNullable<React.ContextType<typeof Scheduling>>) {
  const [request, ask] = useState<Migration>()
  const [error, fail] = useState('')
  const [pending, setPending] = useState(false)
  const [over, mark] = useState('')
  const source = useRef<Task | null>(null)
  const [reveal, setReveal] = useState<{id:string; revision:number}>()
  useEffect(()=>{
    // Expand the destination path only after the committed tree reaches this view.
    if (reveal && revision >= reveal.revision) {
      locate(reveal.id)
      setReveal(undefined)
    }
  },[reveal, revision, locate])
  async function run(op:string,args:Data) {
    setPending(true)
    fail('')
    try {
      const result = await call(op,args)
      if (result.code) throw new Error(String(result.message ?? '移动未保存'))
      if (op==='move.preview') {
        ask(await describeMigration(args,result,rows))
      } else {
        ask(undefined)
        setReveal({id:String(args.id),revision:Number(result.revision)})
      }
    } catch(err) {
      fail(err instanceof Error ? err.message : '移动失败，请重试。')
    } finally {setPending(false)}
  }
  type Placement = 'before'|'after'|'inside'
  function destination(node:Task, target:Task, ratio:number, nest:boolean) {
    if (pending || sorted || node.id===target.id) return
    if (node.kind==='project') {
      const project=rows.find(r=>r.id===target.project)
      if(!project || project.id===node.id)return
      return {target:project,where:rows.findIndex(r=>r.id===node.id)<rows.indexOf(project)?'after' as const:'before' as const}
    }
    if(node.kind==='stage'){
      while(target.kind!=='stage' && target.parent && target.parent!==target.project) {
        const parent=rows.find(r=>r.id===target.parent)
        if(!parent)break
        target=parent
        nest=false
      }
    }
    if(node.id===target.id)return
    let where:Placement=ratio<.5?'before':'after'
    if(!nest && Math.abs(ratio-.5)<.12){
      where=rows.findIndex(r=>r.id===node.id)<rows.findIndex(r=>r.id===target.id)?'after':'before'
    }
    if(target.kind==='project' || (nest && ratio>=.28 && ratio<=.72 && target.kind!=='milestone'
        && (node.kind!=='stage'||target.kind==='stage')))where='inside'
    return {target,where}
  }
  type Drop = ReturnType<typeof destination>
  function show(drop:Drop) {
    mark(drop ? drop.target.id+'|'+drop.where : '')
  }
  function place(node:Task, drop:Drop) {
    mark('')
    if(!drop)return
    const {target,where:whereTo}=drop
    if(node.kind==='project')return moveProject(node.id,target.id,whereTo==='after')
    const parent = whereTo==='inside' ? target.id : target.parent ?? target.project
    const anchor = whereTo==='inside' ? {} : whereTo==='before'?{beforeId:target.id}:{afterId:target.id}
    const args = {id:node.id,revision,...anchor}
    if (target.project !== node.project) void run('move.preview',{...args,target:parent})
    else if(parent===(node.parent??node.project))void schedule.save({op:'tree.move',args:{...args,parent}})
    else void run('tree.move',{...args,parent})
  }
  function nativeDrop(e:DragEvent, row:Task) {
    const rect=e.currentTarget.getBoundingClientRect()
    return source.current ? destination(source.current,row,(e.clientY-rect.top)/rect.height,
      !!(e.target as Element).closest('.task-name')) : undefined
  }
  const draggable=!sorted && !pending
  function handles(row:Task) {
    return {
      'data-placement':over.startsWith(row.id+'|') ? over.slice(row.id.length+1) : undefined,
      onDragStart:(e: DragEvent)=>{
        if(!draggable || !(e.target as Element).closest('.axis-fixed,.axis-values')){e.preventDefault();return}
        source.current=row
        e.dataTransfer.setData('text/plain',row.name)
        e.dataTransfer.effectAllowed='move'
      },
      onDragOver:(e:DragEvent)=>{
        if (!source.current) return
        e.preventDefault()
        show(nativeDrop(e,row))
      },
      onDragLeave:()=>mark(''),
      onDragEnd:()=>{mark('');source.current=null},
      onDrop:(e:DragEvent)=>{
        e.preventDefault()
        if(source.current)place(source.current,nativeDrop(e,row))
        source.current=null
      },
    }
  }
  const notice = error && <p role="alert" className="schedule-error">{error}<button onClick={()=>fail('')}>关闭</button></p>
  const modal = request ? <dialog ref={el=>{if (el && !el.open)el.showModal()}} className="schedule-dialog"
    onCancel={e=>{e.preventDefault();if(!pending)ask(undefined)}}>
    <h3>跨项目移动</h3><p>{request.title} · {request.from} → <strong>{request.to}</strong> · 第 {Number(request.result.index)+1} 项</p>
    <div className="move-impact">
      {request.details.map(([label,...lines])=><section key={label}>
        <b>{label} · {lines.length}</b>
        {lines.map((line,i)=><div key={i}>{line}</div>)}
      </section>)}
    </div>
    <p>原项目的基线保留。新项目里未纳入基线的任务可以单独补录。</p>
    {error && <p role="alert">{error}</p>}
    <div className="form-actions">
      <button disabled={pending} onClick={()=>{ask(undefined);fail('')}}>取消</button>
      <button disabled={pending} className="primary" onClick={()=>void run('move.commit',{...request.args,confirm:request.result.preview})}>确认移动</button>
    </div>
  </dialog> : notice
  return {handles,modal,draggable,destination,show,place}
}
