import type {ReactElement} from 'react'
import {Portfolio,columns} from './Portfolio'
import type {Data} from './bridge'
import type {Field} from './Properties'
import type {Lane,Task,Project} from './TaskTree'
import {Mark} from './Marks'

export type Column={field:string;name:string;width:number;visible:boolean;type?:string;index?:number}
export type Bucket={field:string;key:string;ids:string[];groups:Bucket[]}
export type Layout={
  visibility?:import('./visibility').Visibility
  pendingOnly?:boolean
  id?:string;name?:string;kind?:string;project?:string;projects?:string[];sets?:string[]
  columns?:Column[];group?:string[];sort?:{field:string;desc:boolean}[];where?:Data;range?:string
  color?:{field:string;colors?:Record<string,string>};density?:string;scale?:string;collapsed?:string[];expanded?:string[]
  frozen?:number;bases?:Record<string,string>;query?:string;filter?:number;links?:boolean
}
export const priority:Record<string,string>={high:'高',medium:'中',low:'低'}
export const status:Record<string,string>={todo:'未开始',doing:'进行中',paused:'已暂停',done:'已完成'}
export const standard=['owner','end','delta','start','progress','actualDelta']
export const extra:Record<string,string>={priority:'优先级',status:'进行状态',project:'所属项目',projectPriority:'项目优先级',stage:'阶段',labels:'标签'}
export function columnList(kind:string,fields:Field[],layout:Layout):Column[]{
  const base:Column[]=[
    ...columns.map((c,i)=>({...c,field:standard[i],visible:i<3,index:i})),
    ...Object.entries(extra).map(([field,name])=>({field,name,visible:kind==='table'&&field==='priority',width:field==='priority'?68:104})),
    ...fields.map(f=>({field:f.id,name:f.name,type:f.type,visible:false,width:120})),
  ]
  const out:Column[]=[]
  for(const col of layout.columns??[]){
    const current=base.find(b=>b.field===col.field)
    if(current&&!out.some(b=>b.field===col.field))out.push({...current,visible:col.visible!==false,
      width:Math.min(360,Math.max(Math.min(current.width,76),Number(col.width)||current.width))})
  }
  return [...out,...base.filter(c=>!out.some(b=>b.field===c.field))]
}
export function viewArgs(layout:Layout){
  const {group,where,range,sort,color,columns}=layout
  return {group,where,range,sort,color:color??{field:'stage'},columns:columns?.filter(c=>c.visible&&!standard.includes(c.field))}
}
type Decorated=Record<string,{raw:unknown;value:unknown}>
function label(value:unknown){
  if(value==null)return '—'
  if(typeof value==='boolean')return value?'是':'否'
  if(typeof value==='object'&&!Array.isArray(value))return String((value as Data).url??'—')
  return Array.isArray(value)?value.join('、'):String(value)
}
export function cell(row:Task,c:Column,projects:Project[],rows:Task[]){
  const val=(row.fields as Decorated)?.[c.field]
  const raw=val?.raw??row[c.field]
  if(c.field==='project'){
    const p=projects.find(p=>p.id===row.project)
    return p?<span className="table-project" title={p.name}><Mark id={p.icon} size={18}/>{p.name}</span>:'—'
  }
  if(c.field==='status')return status[String(raw)]??'未开始'
  if(c.field==='stage')return rows.find(t=>t.id===raw)?.name??'—'
  if(c.field==='priority'||c.field==='projectPriority')return priority[String(raw)]??'—'
  const text=label(val?.value??raw)+(c.type==='percent'&&raw!=null?'%':'')
  return <span title={text}>{text}</span>
}
export function groupedRows(groups:Bucket[],rows:Task[],projects:Project[],defs:Field[],open:Map<string,boolean>,source=rows){
  const lanes:Lane[]=[]
  const lookup=new Map(rows.map(r=>[r.id,r]))
  function append(b:Bucket,parent:string,level:number){
    const matches=b.ids.filter(id=>lookup.has(id))
    if(!matches.length)return
    const field=defs.find(f=>f.id===b.field)
    const key=JSON.stringify([parent,b.field,b.key])
    const value=b.field==='project'?projects.find(p=>p.id===b.key)?.name:b.field==='stage'?source.find(r=>r.id===b.key)?.name:
      field?.options?.find(o=>o.id===b.key)?.name??priority[b.key]??status[b.key]
    const name=(field?.name??extra[b.field]??(b.field==='owner'?'负责人':b.field))+' · '+(value??b.key??'未设置')
    const expanded=open.get(key)??true
    lanes.push({id:key,name,kind:'bucket',level,count:matches.length,expanded,nodes:new Map(),project:''})
    if(!expanded)return
    if(b.groups.length)b.groups.forEach(child=>append(child,key,level+1))
    else for(const id of matches)lanes.push({...lookup.get(id)!,groupKey:key,level:0,count:0,expanded:true,nodes:new Map()})
  }
  groups.forEach(b=>append(b,'',0))
  return lanes
}
export function Table({view}:{view:Data}):ReactElement{return <Portfolio view={view}/>}
