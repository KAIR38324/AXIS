import {useEffect,useState,type ReactElement} from 'react'
import {call,subscribe} from './bridge'
import {request,SheetDialog} from './Calendar'
import {ConfirmRemoval} from './History'
import {Mark} from './Marks'
import type {Project,Task} from './TaskTree'
import {Details} from './Details'
import './find.css'

export type Location={kind:string;index?:number;field?:string}
type Hit={id:string;root?:string;name:string;project:string;locations:Location[]}
const scopes={active:'全部项目',archived:'已归档',trash:'回收站'}
const labels:Record<string,string>={name:'标题',block:'正文',note:'备注',progress:'进展',work:'工作日志',field:'属性'}
type Scope=keyof typeof scopes
export function Find({initial='active',projects=[],close}:{initial?:Scope;projects?:Project[];close?:(id?:string)=>void}={}):ReactElement{
  const [query,search]=useState('')
  const [scope,select]=useState(initial)
  const [rows,show]=useState<Hit[]>([])
  const [loading,load]=useState(false)
  const [error,fail]=useState('')
  const [purge,ask]=useState('')
  const [hit,open]=useState<Hit>()
  const [located,locate]=useState('')
  const [missing,restore]=useState('')
  const [parents,choose]=useState<Task[]>([])
  const [count,more]=useState(60)
  const [working,wait]=useState(false)
  useEffect(()=>{
    let v=0
    const text=query.trim()
    function read(){
      const n=++v
      if(!text&&scope==='active'){show([]);load(false);return}
      load(true)
      void request('search',{scope,...(text?{text}:{browse:true})}).then(data=>{
        if(v===n)show(data.hits as Hit[])
      }).catch(e=>{if(v===n)fail(e.message)}).finally(()=>{if(v===n)load(false)})
    }
    show([]);more(60);fail('');restore('');load(true)
    const timer=setTimeout(read,query?120:0)
    const off=subscribe(read)
    return ()=>{clearTimeout(timer);++v;off()}
  },[query,scope])
  async function recover(id:string,parent?:string){
    wait(true);fail('')
    try{
      const reply=await call(scope==='archived'?'unarchive':'restore',{id,parent})
      if(reply.code==='PARENT_REQUIRED'){
        const result=await request('tree.list')
        choose((result.rows as Task[]).filter(t=>t.kind==='task'||t.kind==='stage'));restore(id)
      }else if(reply.code)throw Error(String(reply.message??'无法恢复，请重试'))
      else restore('')
    }catch(e){fail((e as Error).message)}finally{wait(false)}
  }
  function inspect(row:Hit){
    if(scope==='active')locate(row.id)
    open(row)
  }
  return <SheetDialog title="全局搜索" close={()=>close?.(located)} busy={working}>
    <div className="personal-segments">{(Object.keys(scopes) as Scope[]).map(s=>
      <button key={s} aria-pressed={scope===s} onClick={()=>select(s)}>{scopes[s]}</button>)}</div>
    <input className="find-input" type="search" aria-label="搜索所有记录" autoFocus placeholder="搜索标题、正文、备注或属性" value={query}
      onChange={e=>search(e.target.value)} onKeyDown={e=>{
        if(e.key==='Escape')e.preventDefault()
        if(e.key==='Escape'){e.stopPropagation();close?.(located)}
        if(e.key==='Enter'&&!e.nativeEvent.isComposing&&rows[0]&&!loading)inspect(rows[0])
      }}/>
    {error&&<p role="alert">{error}</p>}
    {missing&&<label>原父级不可用，请选择恢复位置<select value="" onChange={e=>void recover(missing,e.target.value)}>
      <option disabled value="">选择项目或任务</option>
      {[...projects,...parents].map(p=><option key={p.id} value={p.id}>{p.name}</option>)}</select></label>}
    <div className="find-results">
      {!rows.length&&<p>{loading?'读取中…':scope==='active'&&!query.trim()?'输入关键词查找记录':'没有匹配的记录'}</p>}
      {rows.slice(0,count).map(row=>{
        const project=projects.find(p=>p.id===row.project)
        const root=row.root??row.id
        return <div key={row.id}><button className="find-item" title={row.name} data-testid={'search-'+row.id} onClick={()=>inspect(row)}>
          {project&&<Mark id={project.icon} size={21}/>}
          <span><b>{row.name}</b><small>{project?.name}　{root!==row.id?'随上级一同恢复':labels[row.locations[0]?.kind]??''}</small></span>
        </button>
        {scope!=='active'&&<button disabled={working} data-testid={(scope==='archived'?'unarchive-':'restore-')+row.id}
          onClick={()=>void recover(root)}>{scope==='archived'?'取消归档':'恢复'}</button>}
        {scope==='trash'&&<button className="danger" data-testid={'purge-'+row.id} onClick={()=>ask(root)}>永久删除</button>}
        </div>
      })}
      {rows.length>count&&<button onClick={()=>more(count+60)}>加载更多</button>}
    </div>
    {purge&&<ConfirmRemoval id={purge} close={()=>ask('')}/>}
    {hit&&<Details id={hit.id} projects={projects} close={()=>open(undefined)} match={hit.locations[0]} readOnly={scope!=='active'}/>}
  </SheetDialog>
}
