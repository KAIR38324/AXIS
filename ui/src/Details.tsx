import {QuickDate} from './QuickDate'
import {toHours,toMinutes} from './TimeField'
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
function initial({row,roll}:RecordData){
  const [a,b]=roll.range??[row.start,row.end]
  return {name:row.name,owner:row.owner??'',priority:row.priority??'',status:row.status??'todo',
    progress:String(row.completed?100:roll.progress??row.progress??''),hours:toHours(row.minutes),
    start:a??'',end:b??'',actual:row.actualEnd??'',autoRange:false,autoProgress:false}
}
type Fields=ReturnType<typeof initial>
type Step=Data&{op:string;id:string}
function operations(data:RecordData,f:Fields,extras:Step[]){
  const {row,roll}=data,base=initial(data),id=row.id
  const task=row.kind==='task', parent=task&&roll.hasChildren
  const ops:Step[]=[]
  function add(op:string,args:Data={}){ops.push({id,op,...args})}
  const finish=task&&!row.completed&&+f.progress===100&&base.progress!==f.progress&&!f.autoProgress
  if(row.completed&&f.progress!==base.progress&&!f.autoProgress)add('reopen')
  if(f.name!==base.name)add(row.kind==='milestone'?'node.edit':'rename',{name:f.name.trim()})
  const patch:Data={}
  if(f.owner!==base.owner)patch.owner=f.owner.trim()||null
  if(f.status!==base.status&&!finish&&+f.progress!==100)patch.status=f.status
  if(f.priority!==base.priority&&f.priority)patch.priority=f.priority
  if(f.actual!==base.actual&&!finish)patch.actualEnd=f.actual||null
  if(f.autoProgress)add('clear.parent',{field:'progress'})
  else if(f.progress!==base.progress&&(!finish||parent)){
    if(parent)add('override.parent',{progress:+f.progress})
    else patch.progress=+f.progress
  }
  if(Object.keys(patch).length)add(row.kind==='milestone'?'node.edit':row.kind+'.edit',patch)
  if(f.autoRange)add('clear.parent',{field:'range'})
  else if(task&&(f.start!==base.start||f.end!==base.end)){
    if(parent)add('override.parent',{range:[f.start,f.end]})
    else if(!f.start&&!f.end)add('unschedule')
    else add('resize',{start:f.start,end:f.end})
  }
  if(f.hours!==base.hours&&f.hours!=='')add('allocate',{min:toMinutes(f.hours)})
  ops.push(...extras)
  if(row.kind==='milestone'&&!row.bind&&f.end!==base.end)add('node.move',{date:f.end})
  if(finish)add('complete',f.actual?{actualEnd:f.actual}:{})
  return ops
}
function Plan({row,roll,comparison,f,change}:{row:Row;roll:Roll;comparison:Task;f:Fields;change:(patch:Partial<Fields>)=>void}) {
  const node=row.kind==='milestone',task=row.kind==='task',parent=task&&roll.hasChildren
  const {start:a,end:b}=f, done=+f.progress===100&&!f.autoProgress
  const progress=(v:string)=>change({progress:v,autoProgress:false,...(row.completed&&+v!==100&&f.status==='done'?{status:String(row.previousStatus??'doing')}:{})})
  const date=(label:string,value:string,set:(v:string)=>void)=><QuickDate compact label={label} value={value}
    start={label==='计划结束'?a:''} end={label==='计划开始'?b:''} change={set}/>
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
    {task&&<>
      <dt>状态</dt><dd><select aria-label="状态" value={done?'done':f.status} disabled={done}
        onChange={e=>change({status:e.target.value})}>
        <option value="todo">未开始</option><option value="doing">进行中</option><option value="paused">已暂停</option>
        {done&&<option value="done">已完成</option>}
      </select></dd>
      <dt>负责人</dt><dd><input placeholder="未指定" aria-label="负责人" value={f.owner} onChange={e=>change({owner:e.target.value})}/></dd>
    </>}
    {(task||row.kind==='project')&&<><dt>优先级</dt><dd>
      <select aria-label="优先级" value={f.priority} onChange={e=>change({priority:e.target.value})}>
        <option disabled value="">未指定</option><option value="high">高</option><option value="medium">中</option><option value="low">低</option>
      </select></dd></>}
    {!node&&<><dt>完成度</dt><dd>{task?<div className="detail-percent">
      <input aria-label="调整进度" type="range" min={0} max={100} value={f.progress||0}
        style={{background:'linear-gradient(to right,var(--violet) '+(+f.progress)+'%,#e7eaf5 0)'}} onChange={e=>progress(e.target.value)}/>
      <span className="detail-unit"><input aria-label="完成百分比" type="number" min={0} max={100} value={f.progress} placeholder="—"
        onChange={e=>progress(e.target.value)}/>%</span>
    </div>:roll.progress==null?'—':roll.progress+'%'}
      {parent&&row.parentProgress!=null&&<button disabled={f.autoProgress} onClick={()=>change({autoProgress:true})}>{f.autoProgress?'保存后自动汇总':'恢复进度汇总'}</button>}</dd></>}
    <dt>计划日期</dt><dd>{task?<div className="detail-dates">
      {date('计划开始',a,v=>change({start:v,end:v>b?v:b,autoRange:false}))}<span>–</span>
      {date('计划结束',b,v=>change({end:v,start:a||v,autoRange:false}))}
      {parent&&row.parentRange?<button disabled={f.autoRange} onClick={()=>change({autoRange:true})}>{f.autoRange?'保存后自动计算':'恢复自动跨度'}</button>:
       !parent&&(a||b)?<button onClick={()=>change({start:'',end:''})}>取消排期</button>:null}
    </div>:node&&!row.bind?date('节点日期',b,v=>change({end:v})):span([a,b])}</dd>
    {(task||node)&&<>
      {task&&a&&b&&<><dt>计划工期</dt><dd title="含首尾日，按大小周和调休计算">{duration||'—'}</dd></>}
      <dt>实际完成</dt><dd className="detail-actual">{date('实际完成日期',f.actual,v=>change({actual:v}))}
        {f.actual?<button onClick={()=>change({actual:''})}>清除</button>:done?<small>保存时记为今天</small>:null}</dd>
      <dt>对比基线</dt><dd>{span([comparison.baseline?.start,comparison.baseline?.end])}</dd>
      <dt>偏差</dt><dd>预计 {diff(comparison.delta)}　实际 {diff(comparison.actualDelta)}</dd>
    </>}
    {task&&<><dt>预计投入</dt><dd><span className="detail-unit"><input aria-label="预计投入（小时）" type="number" min={0} step="any" placeholder="未设置"
      value={f.hours} onChange={e=>change({hours:e.target.value})}/>小时</span></dd></>}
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
  const [edits,setEdits]=useState<Partial<Fields>>({})
  const staged=useRef<Record<string,Step>>({})
  const dirty=useRef(false)
  function change(patch:Partial<Fields>){
    dirty.current=true
    setEdits(old=>({...old,...patch}))
  }
  function reset(){
    staged.current={}
    dirty.current=false
    setEdits({})
    show(undefined)
    fail('')
    reload(n=>n+1)
  }
  const stage:Save=async(op,args)=>{
    const id=String(args.id??current)
    const key=op==='dependency.set'?JSON.stringify([id,args.target]):op==='value.set'?'field:'+args.field:'bind'
    staged.current[key]={op,...args,id}
    change(args.field==='priority'?{priority:''}:{})
    return true
  }
  function preview(item:Row){
    let next=item
    for(const step of Object.values(staged.current)){
      if(step.id!==item.id)continue
      if(step.op==='dependency.set'){
        const deps=new Set(next.dependencies)
        const target=String(step.target)
        if(step.enabled===false)deps.delete(target)
        else deps.add(target)
        next={...next,dependencies:[...deps]}
      }else if(step.op==='node.bind')next={...next,bind:String(step.target),edge:String(step.edge)}
      else if(step.op==='node.detach')next={...next,bind:undefined}
    }
    return next
  }
  const revision=useRef(0)
  const queue=useRef(Promise.resolve(true))
  const saving=useRef(0)
  useEffect(()=>{
    let token=0
    async function refresh(){
      const version=++token
      try{
        const data=await read(current,bases,readOnly)
        if(version!==token||dirty.current)return
        if(!saving.current)revision.current=data.row.revision
        show(data)
      }catch(e){if(version===token) fail((e as Error).message)}
    }
    void refresh()
    const off=subscribe(()=>{if(!full&&!saving.current)void refresh()})
    return ()=>{++token;off()}
  },[current,bases,retry,full,readOnly])
  const data=record?.row.id===current?record:undefined
  const row=data&&preview(data.row)
  const fields=data&&{...initial(data),...edits}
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
        const result=await request(op,{...(op==='batch'?{}:{id:current}),...args,revision:revision.current})
        revision.current=Number(result.revision)
        return true
      }catch(e){fail((e as Error).message);return false}
      finally{if(!--saving.current){wait(false);reload(n=>n+1)}}
    })
  }
  async function submit(){
    if(!data||!row||!fields||saving.current)return
    const invalid=dialog.current?.querySelector<HTMLInputElement>('.detail-scroll input:invalid')
    if(invalid){invalid.reportValidity();return}
    if(!fields.name.trim()){fail('请填写标题');return}
    if(edits.progress!==undefined&&!fields.progress){fail('请填写完成度');return}
    if(edits.hours===''&&row.minutes!=null){fail('请填写预计投入，零投入请填 0');return}
    if(row.kind==='task'&&!fields.autoRange&&(!!fields.start!==!!fields.end||fields.start>fields.end)){
      fail('请完整选择计划日期，结束日期不能早于开始日期');return
    }
    const ops=operations({...data,row},fields,Object.values(staged.current))
    if(note.trim())ops.push({id:current,op:'log.append',kind:dialog.current?.querySelector<HTMLSelectElement>('[name=kind]')?.value,text:note.trim()})
    if(!ops.length||await save('batch',{ops}))dismiss()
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
    if((note.trim()||dirty.current)&&!discard){ask(true);return}
    const focus=document.activeElement
    if(focus instanceof HTMLInputElement && dialog.current?.contains(focus))focus.blur()
    if(saving.current) {
      void queue.current.then(ok=>{if(ok&&!saving.current)dismiss()})
    } else dismiss()
  }
  function jump(next?:string){
    if(note.trim()){fail('请先写入日志或清空草稿。');return}
    if(busy)return
    if(dirty.current){fail('请先保存当前修改');return}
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
      field.blur()
      void submit()
    }}
    onCancel={e=>{e.preventDefault();e.stopPropagation();if(full)compact();else if(confirm)ask(false);else leave()}}>
    {full?<Editor key={current} id={current} projects={projects} back={compact} navigate={jump} match={id===current?match?.index:undefined}/>:<>
    <header>{stack.length>1&&<button aria-label="返回上一项" onClick={()=>jump()}>‹</button>}
      {project&&<Mark id={project.icon} size={22}/>}<span title={path.join(' / ')}>{[project?.name,...path].filter(Boolean).join(' / ')}</span>
      {busy&&<small>保存中…</small>}
      {!readOnly&&<button aria-label="打开完整页" disabled={busy} onClick={()=>{if(dirty.current||note.trim())fail('请先保存当前修改');else expand(true)}}><Icon id="expand" size={15}/>打开完整页</button>}
      <button aria-label="关闭详情" onClick={()=>leave()}><Icon id="close"/></button>
    </header>
    {error&&<p role="alert">{error}<button onClick={reset}>重新读取</button></p>}
    {confirm&&<div className="detail-confirm">尚有未保存的修改。<button onClick={()=>ask(false)}>继续编辑</button>
      <button onClick={()=>leave(true)}>放弃并关闭</button></div>}
    {readOnly&&row?<div className="detail-scroll">
      <input aria-label="标题" className="detail-title" readOnly value={row.name}/>
      <p>{row.deleted?'回收站':'已归档'} · {span([row.start,row.end])}</p>
      <p style={{overflowWrap:'anywhere'}}>{row.name}</p>
      {((row.document as Data)?.blocks as Data[]??[]).map((b,i)=><p key={i}>{String(b.text??'')}</p>)}
      {data?.logs.map((l,i)=><article key={i}>{l.text}</article>)}
    </div>:data&&row&&fields&&<div key={current} className="detail-scroll" inert={busy||undefined}>
      <input aria-label="标题" className="detail-title" value={fields.name} onChange={e=>change({name:e.target.value})}/>
      <dl><Plan {...data} row={row} f={fields} change={patch=>{
        if(patch.priority)delete staged.current['field:priority']
        change(patch)
      }}/>
        <Relations row={row} tree={data.tree.map(preview)} save={stage} jump={jump} projects={projects}/>
      </dl>
      <Properties id={row.id} stage={(field,args)=>void stage('value.set',{field,...args})} dirty={dirty.current} project={row.project??row.id} kind={row.kind} match={current===id?match?.field:undefined}/>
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
          <button disabled={busy||dirty.current||!note.trim()}>写入日志</button>
        </form>
        {data.logs.slice().reverse().map((l,i)=><article key={i}
          data-match={current===id&&match?.kind===l.kind&&match.index===data.logs.length-1-i?'':undefined}
          ref={el=>{if(el?.hasAttribute('data-match'))el.scrollIntoView({block:'nearest'})}}>
          <small>{kinds[l.kind]} · {new Date(l.at).toLocaleString('zh-CN')}</small><p>{l.text}</p>
        </article>)}
      </section>
      <div className="record-actions">
        {['archive','trash'].map(op=><button key={op} className={op==='trash'?'danger':''} disabled={busy||dirty.current||!!note}
          onClick={()=>void save(op,{}).then(ok=>{if(ok)dismiss()})}>{op==='archive'?'归档':'移入回收站'}</button>)}
      </div>
    </div>}
    <footer>
      {!readOnly&&row?.kind==='task'&&fields&&+fields.progress===100&&!row.completed&&!fields.autoProgress&&<small>保存后完成任务并移除未来安排</small>}
      <button type="button" className="detail-close" disabled={busy} onClick={()=>leave(!note.trim())}>{readOnly?'关闭':'取消'}</button>
      {!readOnly&&<button className="primary" disabled={busy||!row} onClick={()=>void submit()}><Icon id="check" size={15}/>保存</button>}
    </footer>
    </>}
  </dialog>
}
