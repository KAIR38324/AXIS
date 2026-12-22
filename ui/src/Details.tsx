import {useEffect,useLayoutEffect,useRef,useState,type ReactElement} from 'react'
import {reduced,useModal} from './Interaction'
import {subscribe,type Data} from './bridge'
import {request,formatTime} from './Calendar'
import {Icon,Mark} from './Marks'
import type {Task,Project} from './TaskTree'
import type {Choices} from './Baselines'
import './details.css'
import {Editor} from './Editor'
import {Properties} from './Properties'
import type {Location} from './Find'
import {flush} from './SaveQueue'

type Row=Task & {minutes?:number;actualEnd?:string;completed?:boolean;dependencies?:string[];bind?:string;
  edge?:string;status?:string;priority?:string;parentProgress?:number;parentRange?:string[];revision:number}
type Log={kind:string;text:string;at:string}
type Roll={range?:(string|null)[];progress?:number;direct?:number;descendants?:number;hasChildren?:boolean}
type RecordData={row:Row;logs:Log[];tree:Row[];roll:Roll;comparison:Task}
type Props={id:string;close?:()=>void;projects?:Project[];bases?:Choices;match?:Location;readOnly?:boolean}
type Save=(op:string,args:Data)=>Promise<boolean>
const kinds:Record<string,string>={work:'工作日志',note:'备注',progress:'进展'}
const diff=(d?:number)=>d==null?'—':(d>0?'+':'')+d+' 天'
const span=(dates?:(string|null|undefined)[])=>[...new Set(dates?.filter(Boolean))].join(' – ')||'—'
async function read(id:string,bases?:Choices,readOnly=false):Promise<RecordData> {
  const row=await request('get',{id}) as Row
  if(readOnly)return {row,tree:[],logs:(row.logs??[]) as Log[],roll:{},comparison:{} as Task}
  const [tree,doc,roll,comparison]=await Promise.all([
    request('tree.list'), request('document.get',{id}),
    row.kind==='milestone'?{}:request('rollup',{id}),
    row.kind==='task'||row.kind==='milestone'?request('compare',{id,base:bases?.[row.project]}):{}
  ])
  return {row,tree:tree.rows as Row[],logs:doc.logs as Log[],roll,comparison:comparison as Task}
}
function Percentage({value,save}:{value?:number;save:(n:number)=>void}) {
  const [text,set]=useState(value==null?'':String(value))
  useEffect(()=>{set(value==null?'':String(value))},[value])
  function commit(v:string) {
    if(v===''||!Number.isInteger(+v)||+v<0||+v>100) set(value==null?'':String(value))
    else if(+v!==value) save(+v)
  }
  return <div className="detail-percent">
    <input aria-label="调整进度" type="range" min={0} max={100} value={text||0} onChange={e=>set(e.target.value)}
      onPointerUp={e=>commit(e.currentTarget.value)} onKeyUp={e=>commit(e.currentTarget.value)}/>
    <input aria-label="完成百分比" type="number" min={0} max={100} value={text} placeholder="—"
      onChange={e=>set(e.target.value)} onBlur={e=>commit(e.target.value)}/>%
  </div>
}
function Plan({row,roll,comparison,save}:{row:Row;roll:Roll;comparison:Task;save:Save}) {
  const node=row.kind==='milestone',task=row.kind==='task',parent=task&&roll.hasChildren
  const dates=roll.range ?? [row.start,row.end]
  const [a,b]=dates
  const [duration,setDuration]=useState('')
  useEffect(()=>{
    let current=true
    setDuration('')
    if(!node&&a&&b){
      void request('duration',{start:a,end:b,mode:'work'}).then(d=>{
        if(current)setDuration(d.calendarDays+' 自然日 · '+d.days+' 工作日')
      }).catch(()=>{if(current)setDuration('暂时无法计算')})
    }
    return ()=>{current=false}
  },[node,a,b])
  return <>
    {task && <>
      <dt>状态</dt><dd><select aria-label="状态" value={row.completed?'done':row.status ?? 'todo'}
        disabled={row.completed} onChange={e=>void save('task.edit',{status:e.target.value})}>
        <option value="todo">未开始</option><option value="doing">进行中</option><option value="paused">已暂停</option>
        {row.completed && <option value="done">已完成</option>}
      </select></dd>
      <dt>负责人</dt><dd><input placeholder="未指定" aria-label="负责人" defaultValue={row.owner} key={row.owner}
        onBlur={e=>{const owner=e.target.value.trim();if(owner!==(row.owner??''))void save('task.edit',{owner:owner||null})}}/></dd>
    </>}
    {(task||row.kind==='project') && <><dt>优先级</dt><dd>
      <select aria-label="优先级" value={row.priority??''} onChange={e=>void save(row.kind+'.edit',{priority:e.target.value})}>
        <option disabled value="">未指定</option><option value="high">高</option><option value="medium">中</option><option value="low">低</option>
      </select></dd></>}
    {!node && <><dt>完成度</dt><dd>{task&&!row.completed?<Percentage value={roll.progress}
      save={progress=>void save(parent?'override.parent':'task.edit',{progress})}/>:roll.progress==null?'—':roll.progress+'%'}
      {parent&&row.parentProgress!=null&&<button onClick={()=>void save('clear.parent',{field:'progress'})}>恢复进度汇总</button>}</dd></>}
    <dt>计划日期</dt><dd>{task?<form className="detail-dates" key={a+'-'+b} onSubmit={e=>{
      e.preventDefault()
      const data=new FormData(e.currentTarget), start=data.get('start'),end=data.get('end')
      void save(parent?'override.parent':'resize',parent?{range:[start,end]}:{start,end})
    }}><input type="date" required aria-label="计划开始" name="start" defaultValue={a??''}/>
      <input type="date" required aria-label="计划结束" name="end" defaultValue={b??''}/>
      <button>应用日期</button>
      {parent&&row.parentRange?<button type="button" onClick={()=>void save('clear.parent',{field:'range'})}>恢复自动跨度</button>:
       !parent&&a?<button type="button" onClick={()=>void save('unschedule',{})}>取消排期</button>:null}
    </form>:node&&!row.bind?<input type="date" aria-label="节点日期" defaultValue={b??''} key={b}
      onBlur={e=>{if(e.target.value&&e.target.value!==b)void save('node.move',{date:e.target.value})}}/>:span(dates)}</dd>
    {(task||node)&&<>
      {task&&a&&b&&<><dt>计划工期</dt><dd title="含首尾日，按大小周和调休计算">{duration||"—"}</dd></>}
      <dt>实际完成</dt><dd><input type="date" aria-label="实际完成日期" defaultValue={row.actualEnd??''} key={row.actualEnd}
        onBlur={e=>{const v=e.target.value;if(v!==(row.actualEnd??''))void save(node?'node.edit':'task.edit',{actualEnd:v||null})}}/></dd>
      <dt>对比基线</dt><dd>{span([comparison.baseline?.start,comparison.baseline?.end])}</dd>
      <dt>偏差</dt><dd>预计 {diff(comparison.delta)}　实际 {diff(comparison.actualDelta)}</dd>
    </>}
    {task&&<><dt>预计投入</dt><dd><input aria-label="预计投入分钟" type="number" min={0} key={row.minutes} placeholder="未设置"
      defaultValue={row.minutes} onBlur={e=>{if(e.target.value&&e.target.validity.valid&&+e.target.value!==row.minutes)void save('allocate',{min:+e.target.value})}}/> 分钟</dd></>}
    {roll.hasChildren&&<><dt>工时汇总</dt><dd>本项 {formatTime(roll.direct)}　下级 {formatTime(roll.descendants)}</dd></>}
  </>
}
function Relations({row,tree,save,jump,projects}:{row:Row;tree:Row[];save:Save;jump:(id:string)=>void;projects:Project[]}) {
  const task=row.kind==='task'
  const options=tree.filter(t=>t.kind==='task'&&t.id!==row.id&&!t.archived&&!t.deleted)
  const label=(t:Row)=> (projects.find(p=>p.id===t.project)?.name??t.project)+' / '+t.name
  if(!task&&row.kind!=='milestone')return null
  const bound=tree.find(t=>t.id===row.bind)
  function link(id:string,peer:Row|undefined,outgoing:boolean){
    const unlink=()=>void save('dependency.set',{id:outgoing?id:row.id,target:outgoing?row.id:id,enabled:false})
    const title=peer?label(peer):'目标不可用'
    return <div className="task-link" key={id}>
      <button disabled={!peer} data-testid={(outgoing?'next-':'jump-')+id} title={title+' · 按住 Ctrl 点击解除依赖'}
        onClick={e=>e.ctrlKey?unlink():jump(id)}>{title}</button>
      <button aria-label={'解除'+(outgoing?'后续':'前置')+'依赖 '+(peer?.name??id)} onClick={unlink}>解除</button>
    </div>
  }
  return task?<><dt>前置任务</dt><dd>
    {row.dependencies?.map(id=>link(id,tree.find(t=>t.id===id),false))}
    <select aria-label="选择依赖任务" value="" onChange={e=>void save('dependency.set',{target:e.target.value})}>
      <option value="" disabled>添加前置任务…</option>
      {options.filter(t=>!row.dependencies?.includes(t.id)).map(t=><option key={t.id} value={t.id}>{label(t)}</option>)}
    </select>
  </dd><dt>后续任务</dt><dd>
    {options.filter(t=>t.dependencies?.includes(row.id)).map(t=>link(t.id,t,true))}
    <select aria-label="选择后续任务" value="" onChange={e=>void save('dependency.set',{id:e.target.value,target:row.id})}>
      <option value="" disabled>添加后续任务…</option>
      {options.filter(t=>!t.dependencies?.includes(row.id)).map(t=><option key={t.id} value={t.id}>{label(t)}</option>)}
    </select>
  </dd></>:<><dt>节点绑定</dt><dd>
    <select aria-label="绑定到任务" value={row.bind??''} onChange={e=>void save('node.bind',{target:e.target.value,edge:row.edge??'end'})}>
      <option disabled value="">独立节点</option>
      {options.map(t=><option key={t.id} value={t.id}>{label(t)}</option>)}
    </select>
    {row.bind && <div><select aria-label="跟随位置" value={row.edge} onChange={e=>void save('node.bind',{target:row.bind,edge:e.target.value})}>
      <option value="start">开始日</option><option value="end">结束日</option></select>
      {bound&&<button onClick={()=>jump(bound.id)}>跳转</button>}<button onClick={()=>void save('node.detach',{})}>解除绑定</button></div>}
  </dd></>
}
// A native dialog receives backdrop clicks itself, as well as clicks on its padding.
function onBackdrop(e: React.MouseEvent<HTMLDialogElement>) {
  if(e.target!==e.currentTarget)return false
  const box=e.currentTarget.getBoundingClientRect()
  return e.clientX<box.left || e.clientX>=box.right || e.clientY<box.top || e.clientY>=box.bottom
}

export function Details({id,projects=[],bases,close,match,readOnly}:Props):ReactElement {
  const [stack,setStack]=useState([id])
  const current=stack.at(-1)!
  const [record,show]=useState<RecordData>()
  const [busy,wait]=useState(false)
  const [error,fail]=useState('')
  const [retry,reload]=useState(0)
  const [note,write]=useState('')
  const [confirm,ask]=useState(false)
  const [full,expand]=useState(match?.kind==='block'&&!readOnly)
  const dialog=useModal()
  const backdropPress=useRef(false)
  useLayoutEffect(()=>{
    const el=dialog.current
    if(el && !el.contains(document.activeElement)){
      el.querySelector<HTMLElement>('header button:enabled')?.focus({preventScroll:true})
    }
  },[full])
  const revision=useRef(0)
  const queue=useRef(Promise.resolve(true))
  const saving=useRef(0)
  useEffect(()=>{
    let token=0
    async function refresh(){
      const version=++token
      try{
        const data=await read(current,bases,readOnly)
        if(version!==token)return
        if(!saving.current)revision.current=data.row.revision
        show(data)
      }catch(e){if(version===token) fail((e as Error).message)}
    }
    void refresh()
    const off=subscribe(()=>{if(!full&&!saving.current)void refresh()})
    return ()=>{++token;off()}
  },[current,bases,retry,full,readOnly])
  const data=record?.row.id===current?record:undefined
  const row=data?.row
  const project=projects.find(p=>p.id===(row?.project??current))
  const path:string[]=[]
  let parent=row?.parent
  while(parent&&data&&path.length<data.tree.length){
    const item=data.tree.find(t=>t.id===parent)
    if(!item)break
    path.unshift(item.name);parent=item.parent
  }
  const save:Save=(op,args)=>{
    saving.current++;wait(true)
    return queue.current=queue.current.then(async()=>{
      try {
        fail('')
        const result=await request(op,{id:current,...args,revision:revision.current})
        revision.current=Number(result.revision)
        return true
      }catch(e){fail((e as Error).message);return false}
      finally{if(!--saving.current){wait(false);reload(n=>n+1)}}
    })
  }
  function dismiss(){
    const el=dialog.current
    if(!el?.open || el.inert)return
    if(reduced()){close?.();return}
    // Keep the original drawer on the top layer until the last animation
    // frame. The document behind it remains modal, and no form is cloned.
    const style=getComputedStyle(el)
    const start={transform:style.transform,opacity:style.opacity}
    el.inert=true
    el.dataset.closing=''
    const motion=el.animate([start,{transform:'translateX(100%)',opacity:.75}],{
      duration:205,easing:'cubic-bezier(.45,0,.78,.45)',fill:'forwards'
    })
    motion.id='drawer-out'
    const finish=()=>{if(el.isConnected && el.open)close?.()}
    void motion.finished.then(finish,finish)
  }
  function leave(discard=false){
    if(note.trim()&&!discard){ask(true);return}
    const focus=document.activeElement
    if(focus instanceof HTMLInputElement && dialog.current?.contains(focus))focus.blur()
    if(saving.current) {
      void queue.current.then(ok=>{if(ok&&!saving.current)dismiss()})
    } else dismiss()
  }
  function jump(next?:string){
    if(note.trim()){fail('请先写入日志或清空草稿。');return}
    if(busy)return
    setStack(s=>next?[...s,next]:s.slice(0,-1));fail('')
  }
  function compact(){
    if(dialog.current?.querySelector('[data-importing]'))return
    void flush(current).then(()=>expand(false)).catch(()=>{})
  }
  return <dialog className={full?'details full-page':'details'} ref={dialog} aria-label="任务详情"
    onPointerDownCapture={e=>{
      backdropPress.current=!full && e.isPrimary && e.button===0 && onBackdrop(e)
      if(backdropPress.current)e.preventDefault()
    }}
    onPointerCancel={()=>{backdropPress.current=false}}
    onClick={e=>{
      const outside=backdropPress.current && !full && onBackdrop(e)
      backdropPress.current=false
      if(outside){e.stopPropagation();leave()}
    }}
    onKeyDown={e=>{
      if(full || readOnly || busy || e.nativeEvent.isComposing || e.key!=='Enter'||!(e.ctrlKey||e.metaKey))return
      const field=e.target as HTMLElement
      if(field.closest('dialog')!==dialog.current)return
      e.preventDefault()
      const form=field.closest('form')
      if(form?.classList.contains('detail-dates') || (form?.closest('.detail-log') && note.trim()))form.requestSubmit()
      else if(field.matches('input,textarea')){
        field.blur()
        if(field.isConnected)field.focus({preventScroll:true})
      }
    }}
    onCancel={e=>{e.preventDefault();e.stopPropagation();if(full)compact();else if(confirm)ask(false);else leave()}}>
    {full?<Editor key={current} id={current} projects={projects} back={compact} navigate={jump} match={id===current?match?.index:undefined}/>:<>
    <header>{stack.length>1&&<button aria-label="返回上一项" onClick={()=>jump()}>‹</button>}
      {project&&<Mark id={project.icon} size={22}/>}<span title={path.join(' / ')}>{[project?.name,...path].filter(Boolean).join(' / ')}</span>
      {busy&&<small>保存中…</small>}
      {!readOnly&&<button aria-label="打开完整页" disabled={busy} onClick={()=>{if(note.trim())fail('请先写入日志或清空草稿。');else expand(true)}}><Icon id="expand" size={15}/>打开完整页</button>}
      <button aria-label="关闭详情" onClick={()=>leave()}><Icon id="close"/></button>
    </header>
    {error&&<p role="alert">{error}<button onClick={()=>{fail('');reload(n=>n+1)}}>重新读取</button></p>}
    {confirm&&<div className="detail-confirm">尚有未写入的日志。<button onClick={()=>ask(false)}>继续编辑</button>
      <button onClick={()=>leave(true)}>放弃并关闭</button></div>}
    {readOnly&&row?<div className="detail-scroll">
      <input aria-label="标题" className="detail-title" readOnly value={row.name}/>
      <p>{row.deleted?'回收站':'已归档'} · {span([row.start,row.end])}</p>
      <p style={{overflowWrap:'anywhere'}}>{row.name}</p>
      {((row.document as Data)?.blocks as Data[]??[]).map((b,i)=><p key={i}>{String(b.text??'')}</p>)}
      {data?.logs.map((l,i)=><article key={i}>{l.text}</article>)}
    </div>:data&&row&&<div key={current} className="detail-scroll">
      <input aria-label="标题" className="detail-title" defaultValue={row.name} key={row.name}
        onBlur={e=>{const name=e.target.value.trim();if(!name)e.target.value=row.name
          else if(name!==row.name)void save(row.kind==='milestone'?'node.edit':'rename',{name})}}/>
      <dl><Plan {...data} save={save}/>
        <Relations row={row} tree={data.tree} save={save} jump={jump} projects={projects}/>
      </dl>
      <Properties id={row.id} project={row.project??row.id} kind={row.kind} match={current===id?match?.field:undefined}/>
      <section className="detail-log">
        <h2>工作日志</h2>
        <form onSubmit={e=>{
          e.preventDefault()
          const kind=new FormData(e.currentTarget).get('kind')
          void save('log.append',{kind,text:note.trim()}).then(ok=>{if(ok)write('')})
        }}>
          <textarea aria-label="追加记录" placeholder="写下进展或备注…" rows={2} value={note} data-axis-draft={note?'':undefined}
            disabled={busy} onChange={e=>write(e.target.value)}/>
          <select name="kind" aria-label="记录类型">{Object.entries(kinds).map(([key,label])=><option key={key} value={key}>{label}</option>)}</select>
          <button disabled={busy||!note.trim()}>写入日志</button>
        </form>
        {data.logs.slice().reverse().map((l,i)=><article key={i}
          data-match={current===id&&match?.kind===l.kind&&match.index===data.logs.length-1-i?'':undefined}
          ref={el=>{if(el?.hasAttribute('data-match'))el.scrollIntoView({block:'nearest'})}}>
          <small>{kinds[l.kind]} · {new Date(l.at).toLocaleString('zh-CN')}</small><p>{l.text}</p>
        </article>)}
      </section>
      <div className="record-actions">
        {['archive','trash'].map(op=><button key={op} className={op==='trash'?'danger':''} disabled={busy||!!note}
          onClick={()=>void save(op,{}).then(ok=>{if(ok)dismiss()})}>{op==='archive'?'归档':'移入回收站'}</button>)}
      </div>
    </div>}
    <footer>
      {!readOnly&&row?.kind==='task'&&<small>当日勾选只标记当天。{row.completed?'重开恢复未来安排。':'完成整项会移除未来安排。'}</small>}
      <button type="button" className="detail-close" onClick={()=>leave()}>关闭</button>
      {!readOnly&&row?.kind==='task'&&<button className="primary" disabled={busy} data-testid={(row.completed?'reopen-':'complete-')+current}
        onClick={()=>void save(row.completed?'reopen':'complete',{})}>
        <Icon id="check" size={15}/>{row.completed?'重新打开':'完成整项'}</button>}
    </footer>
    </>}
  </dialog>
}
