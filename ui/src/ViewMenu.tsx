import {useEffect,useState,type ReactElement} from 'react'
import {request,SheetDialog} from './Calendar'
import type {Data} from './bridge'
import type {Project,Task} from './TaskTree'
import {extra,status,priority,type Layout} from './Table'
import type {Field} from './Properties'
import {Icon,Mark} from './Marks'

import {VisibilityControls} from './VisibilityControls'
import {normalize} from './visibility'
type Template={id:string;name:string;kind:string}
type Props={layout:Layout;rows:Task[];projects:Project[];sets:Project[];definitions:Field[];preference:string;selected:string;close:()=>void;apply:(v:Layout)=>void}
const tones:Record<string,string>={high:'#d57142',medium:'#6961df',low:'#159a8d',todo:'#7e8aad',doing:'#5d58e8',paused:'#d28a2f',done:'#0b9b85'}
export function ViewMenu(props?:Props):ReactElement{
  if(!props)return <span>视图设置</span>
  return <Configure {...props}/>
}
function Configure({layout,rows,projects,sets,definitions,preference,apply,close}:Props){
  const [visibility,setVisibility]=useState(()=>normalize(layout.visibility))
  const [name,title]=useState(layout.name??'')
  const [saved,show]=useState<Layout[]>([])
  const [templates,load]=useState<Template[]>([])
  const [target,move]=useState(layout.project??projects[0]?.id??'')
  const [newSet,create]=useState('')
  const [setId,choose]=useState('')
  const [members,pick]=useState<string[]>([])
  const [error,fail]=useState('')
  const [busy,wait]=useState(false)
  const [columns,arrange]=useState(layout.columns??[])
  const [frozen,freeze]=useState(layout.frozen??0)
  const [first,group]=useState(layout.group?.[0]??'')
  const [second,sub]=useState(layout.group?.[1]??'')
  const [sort,order]=useState(layout.sort?.[0]?.field??'')
  const [desc,reverse]=useState(layout.sort?.[0]?.desc??false)
  const [field,filter]=useState(Object.keys(layout.where??{})[0]??'')
  const [wanted,match]=useState(String(layout.where?.[field]??''))
  const [range,limit]=useState(layout.range??'')
  const [color,paint]=useState(layout.color?.field??'stage')
  const [palette,tint]=useState({...tones,...layout.color?.colors})
  const options:Record<string,string>={...extra,owner:'负责人',...Object.fromEntries(definitions.map(f=>[f.id,f.name]))}
  const available=Object.entries(options).map(([key,v])=><option key={key} value={key}>{v}</option>)
  const choices=(key:string):Record<string,string>=>key==='priority'||key==='projectPriority'?priority:key==='status'?status:
    key==='project'?Object.fromEntries(projects.map(p=>[p.id,p.name])):
    Object.fromEntries((definitions.find(f=>f.id===key)?.options??[]).filter(o=>!o.archived).map(o=>[o.id,o.name]))
  const keys=choices(field)
  const type=definitions.find(f=>f.id===field)?.type
  const value=type==='number'||type==='percent'?Number(wanted):type==='checkbox'?wanted==='true':wanted
  async function run(fn:()=>Promise<void>){
    if(busy)return
    fail('');wait(true)
    try{await fn()}catch(e){fail((e as Error).message)}finally{wait(false)}
  }
  const refresh=async()=>{
    const [a,b]=await Promise.all([request('view.list'),request('template.list')])
    show((a.views as Layout[]).filter(v=>!v.kind||['gantt','table','milestones'].includes(v.kind)))
    load(b.items as Template[])
  }
  useEffect(()=>{void run(refresh)},[])
  function config():Layout{
    let folds:[string,boolean][]=[]
    try{folds=JSON.parse(localStorage.getItem(preference)??'[]')}catch{/* no stored folds */}
    const scale=document.querySelector('.scale-buttons [aria-pressed=true]')?.textContent??layout.scale
    return {...layout,name:name.trim()||undefined,columns,frozen,scale,
      visibility:layout.kind==='gantt'?visibility:undefined,
      collapsed:folds.filter(f=>!f[1]).map(f=>f[0]),expanded:folds.filter(f=>f[1]).map(f=>f[0]),
      group:first?[...new Set([first,second].filter(Boolean))]:[],sort:sort?[{field:sort,desc}]:[],
      where:field&&wanted?{[field]:value}:{},range:range||undefined,color:{field:color,colors:palette}}
  }
  function save(copy:boolean){
    void run(async()=>{
      const next=config()
      if(!next.name)throw Error('请输入视图名称')
      if(copy)delete next.id
      const result=await request('view.save',{...next,range:next.range??null})
      apply({...next,id:String(result.id)})
    })
  }
  return <SheetDialog title="视图设置" close={close} busy={busy}>
    <div className="view-options">
      {saved.map(v=><div className="view-item" key={v.id}>
        <button onClick={()=>apply(v)}>{v.name??v.id}</button>
        <button onClick={()=>{title(v.name??'');void run(async()=>{
          await request('view.copy',{id:v.id,name:(v.name??v.id)+' 副本'});await refresh()
        })}}>复制</button>
        <button onClick={()=>void run(async()=>{await request('view.delete',{id:v.id});await refresh()})}>删除</button>
      </div>)}
      <label>视图名称<input placeholder="例如 交付节点" value={name} onChange={e=>title(e.target.value)}/></label>
      {layout.kind==='gantt' && <details><summary>显示内容</summary>
        <VisibilityControls value={visibility} change={setVisibility} overview={!layout.project} rows={rows}/>
      </details>}
      <div className="layout-fields">
        <label>第一分组<select value={first} onChange={e=>{group(e.target.value);sub('')}}><option value="">按原层级</option>{available}</select></label>
        <label>第二分组<select disabled={!first} value={second} onChange={e=>sub(e.target.value)}><option value="">无</option>{available}</select></label>
        <label>筛选属性<select value={field} onChange={e=>{filter(e.target.value);match('')}}><option value="">全部</option>{available}</select></label>
        <label>等于{Object.keys(keys).length?<select value={wanted} onChange={e=>match(e.target.value)}>
          <option value="">全部</option>{Object.entries(keys).map(([id,name])=><option value={id} key={id}>{name}</option>)}</select>:
          type==='checkbox'?<select value={wanted} onChange={e=>match(e.target.value)}><option value="">全部</option>
            <option value="true">勾选</option><option value="false">未勾选</option></select>:
          <input disabled={!field} value={wanted} onChange={e=>match(e.target.value)}/>}</label>
        <label>时间范围<select value={range} onChange={e=>limit(e.target.value)}><option value="">所有日期</option><option value="thisWeek">本周</option></select></label>
        <label>着色依据<select value={color} onChange={e=>paint(e.target.value)}>{available}</select></label>
        <label>排序<select value={sort} onChange={e=>order(e.target.value)}><option value="">手动顺序</option>
          <option value="name">名称</option>{available}</select></label>
        <label>方向<select disabled={!sort} value={String(desc)} onChange={e=>reverse(e.target.value==='true')}>
          <option value="false">升序</option><option value="true">降序</option></select></label>
      </div>
      {!!Object.keys(choices(color)).length&&<div className="personal-line">
        {Object.entries(choices(color)).map(([id,name])=><label key={id} className="switch-field">
          <input aria-label={name+'颜色'} type="color" value={palette[id]??definitions.find(f=>f.id===color)?.options.find(o=>o.id===id)?.color??'#5b57e9'}
            onChange={e=>tint({...palette,[id]:e.target.value})}/>{name}</label>)}
      </div>}
      <details><summary>列顺序、宽度和冻结</summary>
        <label className="switch-field"><input type="checkbox" checked={frozen===1} onChange={e=>freeze(e.target.checked?1:0)}/>只冻结任务名，其他列随时间轴滚动</label>
        {columns.map((col,i)=><div key={col.field} className="view-item">
          <button aria-pressed={col.visible} onClick={()=>arrange(columns.map(c=>c===col?{...c,visible:!c.visible}:c))}>{col.visible?'✓ ':''}{col.name}</button>
          <input aria-label={col.name+'列宽'} type="number" min={53} max={360} value={col.width}
            onChange={e=>arrange(columns.map(c=>c===col?{...c,width:+e.target.value}:c))}/>
          <button disabled={i===0} aria-label={'上移'+col.name} onClick={()=>{const next=columns.slice();next.splice(i,1);next.splice(i-1,0,col);arrange(next)}}>↑</button>
        </div>)}
      </details>
      <details><summary>管理项目集</summary>
        <div className="personal-line"><select aria-label="项目集" value={setId} onChange={e=>{
          choose(e.target.value);const s=sets.find(v=>v.id===e.target.value);create(s?.name??'');pick(s?.projects??[])
        }}><option value="">新建项目集</option>{sets.map(s=><option key={s.id} value={s.id}>{s.name}</option>)}</select>
        <input aria-label="项目集名称" value={newSet} onChange={e=>create(e.target.value)}/></div>
        {projects.map(p=><label className="switch-field" key={p.id}><input type="checkbox" checked={members.includes(p.id)}
          onChange={e=>pick(e.target.checked?[...members,p.id]:members.filter(k=>k!==p.id))}/><Mark id={p.icon} size={18}/>{p.name}</label>)}
        <button disabled={!newSet.trim()||!members.length} onClick={()=>void run(async()=>{
          const r=await request(setId?'set.edit':'set.create',{id:setId||undefined,name:newSet.trim(),projects:members})
          apply({...config(),project:undefined,projects:[],sets:[setId||String(r.id)]})
        })}>保存并查看</button>
      </details>
      {!!templates.length&&<>
        <h3>应用模板</h3>
        <select aria-label="模板目标项目" value={target} onChange={e=>move(e.target.value)}>
          {projects.map(p=><option key={p.id} value={p.id}>{p.name}</option>)}
        </select>
        {templates.map(t=><button key={t.id} aria-label={'应用模板 '+t.name} onClick={()=>void run(async()=>{
          await request('template.apply',{id:t.id,...(t.kind==='project'?{}:{target})});close()
        })}>{t.name}</button>)}
      </>}
      {error&&<p role="alert">{error}</p>}
      <div className="form-actions">
        <button onClick={close}>取消</button>
        <button onClick={()=>save(true)} disabled={busy}>另存视图</button>
        {layout.id&&<button onClick={()=>save(false)} disabled={busy}>更新视图</button>}
        <button className="primary" onClick={()=>apply(config())}>应用</button>
      </div>
    </div>
  </SheetDialog>
}
