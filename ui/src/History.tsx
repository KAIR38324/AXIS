import {useEffect,useState,type ReactElement} from 'react'
import {call,subscribe,type Data} from './bridge'
import {request,SheetDialog} from './Calendar'
import './find.css'

type Event={opId:string;now:string;op:string;origin:string;actor:string;reason:string;draft:{
  before?:Data[];after?:Data[];affected?:string[];result?:Data;irreversible?:boolean;target?:string}}
const names:Record<string,string>={rename:'修改名称',archive:'归档',unarchive:'取消归档',trash:'移入回收站',restore:'恢复',
  shift:'移动日期',resize:'调整日期',unschedule:'取消排期','task.edit':'编辑任务','project.edit':'编辑项目','task.create':'新建任务',
  'project.create':'新建项目','node.create':'新建里程碑','node.move':'调整里程碑','node.edit':'编辑里程碑','node.bind':'绑定里程碑',
  'stage.create':'新建阶段','document.save':'保存正文','log.append':'追加日志','daily.check':'当日勾选',complete:'完成任务',reopen:'重开任务',
  allocate:'分配工时',lock:'锁定工时',unlock:'解除锁定','value.set':'修改属性','field.define':'添加字段','field.edit':'编辑字段',
  'view.save':'保存视图','view.copy':'复制视图','view.delete':'删除视图',freeze:'冻结基线',supplement:'补录基线',snapshot:'保存快照',
  'tree.move':'调整层级','move.commit':'跨项目移动','template.save':'保存模板','template.apply':'应用模板',undo:'撤销',redo:'重做',purge:'永久删除'}
const fields:Record<string,string>={name:'名称',priority:'优先级',start:'开始日期',end:'结束日期',status:'状态',minutes:'工时',
  actualEnd:'实际完成日',progress:'进度',deleted:'回收站',archived:'归档',parent:'上级',project:'项目',owner:'负责人',icon:'图标',
  values:'属性',document:'正文',logs:'日志',files:'附件',checks:'每日勾选',dependencies:'依赖任务',locks:'锁定工时'}
function value(v:unknown){
  if(v==null)return '—'
  if(typeof v==='boolean')return v?'是':'否'
  if(typeof v==='string'&&v.startsWith('data:image/'))return '上传的图标'
  return (typeof v==='string'?v:JSON.stringify(v)).slice(0,180)
}
function diff(e:Event){
  const before=e.draft.before??[], after=e.draft.after??[]
  const lines:string[]=[]
  for(const row of after){
    const old=before.find(b=>b.id===row.id)
    for(const [key,label] of Object.entries(fields)){
      if(JSON.stringify(old?.[key])===JSON.stringify(row[key]))continue
      lines.push(String(row.name??'')+' · '+label+'　'+value(old?.[key])+' → '+value(row[key]))
    }
  }
  return lines.length?lines:[e.reason!==e.op?e.reason:value(e.draft.result)]
}
export function ConfirmRemoval({id,close}:{id?:string;close:()=>void}){
  const op=id?'purge':'history.clear'
  const [plan,preview]=useState<Data>()
  const [error,fail]=useState('')
  const [busy,wait]=useState(false)
  useEffect(()=>{
    let live=true
    void call(op,id?{id}:{}).then(r=>{
      if(!live)return
      if(r.token)preview(r)
      else fail(String(r.message??'无法读取影响范围'))
    }).catch(e=>fail(e.message))
    return ()=>{live=false}
  },[id,op])
  async function decide(confirm:boolean){
    if(!plan||busy)return
    wait(true)
    try{await request(op,{...(id?{id}:{}),[confirm?'confirm':'cancel']:plan.token,revision:plan.revision});close()}
    catch(e){if(!confirm)close();else fail((e as Error).message)}
    finally{wait(false)}
  }
  const cancel=()=>{if(!plan)close();else void decide(false)}
  return <SheetDialog title={id?'永久删除':'清空历史'} close={cancel} busy={busy}>
    {plan&&<><p>{String(plan.irreversible)}</p>
      <p>{String(plan.count)} 条记录 · {((plan.assets??plan.detachedFiles??[]) as unknown[]).length} 个托管附件</p>
      {id&&(plan.before as Data[])?.map((r,i)=><p key={i}>{String(r.name??r.id)}</p>)}
    </>}
    {error&&<p role="alert">{error}</p>}
    <div className="form-actions"><button autoFocus onClick={cancel}>取消</button>
      <button className="danger" disabled={busy||!plan||!!error} onClick={()=>void decide(true)}>确认{id?'永久删除':'清空历史'}</button></div>
  </SheetDialog>
}
export function History({close}:{close?:()=>void}={}):ReactElement{
  const [events,show]=useState<Event[]>([])
  const [error,fail]=useState('')
  const [clear,ask]=useState(false)
  const [count,more]=useState(40)
  const [busy,wait]=useState(false)
  useEffect(()=>{
    let v=0
    function read(){
      const n=++v
      void request('history').then(r=>{if(n===v)show(r.events as Event[])}).catch(e=>fail(e.message))
    }
    read();const off=subscribe(read);return ()=>{++v;off()}
  },[])
  async function edit(e:Event){
    wait(true);fail('')
    try{await request(e.op==='undo'?'redo':'undo',{opId:e.opId})}
    catch(e){fail((e as Error).message)}finally{wait(false)}
  }
  return <SheetDialog title="变更历史" close={()=>close?.()} busy={busy}>
    {error&&<p role="alert">{error}</p>}
    <div className="history-list">
      {!events.length&&<p>暂无变更历史</p>}
      {events.slice(0,count).map(e=><article key={e.opId} data-testid={'history-'+e.opId}>
        <div><strong>{names[e.op]??e.op}</strong>
          {!e.draft.irreversible&&!['purge','freeze','supplement','snapshot'].includes(e.op)&&
            <button disabled={busy} onClick={()=>void edit(e)}>{e.op==='undo'?'重做':'撤销'}</button>}</div>
        <small>{new Date(e.now).toLocaleString('zh-CN')} · {e.origin==='ui'?'本机':'MCP · '+e.actor}</small>
        {diff(e).map((line,i)=><p key={i}>{line}</p>)}
      </article>)}
      {events.length>count&&<button onClick={()=>more(count+40)}>加载更多</button>}
    </div>
    <div className="form-actions"><button disabled={!events.length} onClick={()=>ask(true)}>清空历史</button></div>
    {clear&&<ConfirmRemoval close={()=>ask(false)}/>}
  </SheetDialog>
}
