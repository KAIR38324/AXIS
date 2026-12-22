import {useMemo,useState} from 'react'
import type { Task } from './TaskTree'

export const titles={
  project:'项目', stage:'阶段', parent:'父任务', child:'子任务', standalone:'独立任务', milestone:'里程碑',
}
export type RowType=keyof typeof titles
export const types=Object.keys(titles) as RowType[]
export type Visibility={ excluded:RowType[]; hidden:{id:string; branch:boolean}[]; isolate?:string; included?:string[] }
export const everything:Visibility={excluded:[],hidden:[]}
export function restricted(v:Visibility){
  return v.excluded.length>0 || v.hidden.length>0 || !!v.isolate || !!v.included?.length
}
export function normalize(v?:Visibility):Visibility {
  if(!Array.isArray(v?.excluded)||!Array.isArray(v?.hidden))return everything
  return {excluded:types.filter(t=>v.excluded.includes(t)),
    isolate:typeof v.isolate==='string'?v.isolate:undefined,
    included:Array.isArray(v.included)?v.included.filter(id=>typeof id==='string'):[],
    hidden:v.hidden.filter(h=>typeof h?.id==='string' && typeof h.branch==='boolean')}
}

export function useVisibility(project:string) {
  const [cache,setCache]=useState(()=>new Map<string,Visibility>())
  const key=(id:string)=>'axis:gantt:visibility:'+id
  const current=useMemo(()=>{
    const remembered=cache.get(project)
    if(remembered)return remembered
    try {return normalize(JSON.parse(localStorage.getItem(key(project))??'null'))}
    catch {return everything}
  },[project,cache])
  function change(next:Visibility,id=project) {
    setCache(previous=>new Map(previous).set(id,next))
    try {
      if(restricted(next))localStorage.setItem(key(id),JSON.stringify(next))
      else localStorage.removeItem(key(id))
    } catch { /* keep this session's choices */ }
  }
  return {current,change}
}

export function rowType(row:Task):RowType {
  if(row.kind==='project'||row.kind==='stage'||row.kind==='milestone')return row.kind
  if(row.summary?.hasTaskChildren)return 'parent'
  return (row.depth??1)>1 ? 'child' : 'standalone'
}

// Resolve the presentation hierarchy separately. Edits, moves and links always use real IDs.
export function projectRows(rows:Task[], groups:Task[], candidates:Task[], partitions:Task[], v:Visibility) {
  if(!restricted(v))return {tasks:candidates,groups:partitions,parents:undefined,suppressed:undefined}
  const hidden=new Map(v.hidden.map(entry=>[entry.id,entry.branch]))
  const suppressed=new Set<string>()
  const subtree=new Set(v.isolate?[v.isolate]:[])
  const parents=new Map<string,string>()
  const allowed=new Set(candidates.map(r=>r.id))
  const visible=new Set<string>()
  for(const group of groups)if(hidden.get(group.id))suppressed.add(group.id)
  const exceptions=new Set(v.included)
  const shown=partitions.filter(g=>(!v.isolate||g.id===v.isolate)&&!hidden.has(g.id)&&(!v.excluded.includes('project')||exceptions.has(g.id)))
  for(const group of shown)visible.add(group.id)
  // The workspace returns ancestors before their descendants in tree views.
  for(const row of rows){
    const parent=row.parent??row.project
    if(v.isolate){
      if(subtree.has(parent)||subtree.has(row.project))subtree.add(row.id)
      if(!subtree.has(row.id))continue
    }
    if(hidden.get(row.id)||suppressed.has(parent)||suppressed.has(row.project))suppressed.add(row.id)
    parents.set(row.id,visible.has(parent)?parent:parents.get(parent)??row.project)
    // Explicit inclusions override type filters, never a hidden ancestor.
    if(allowed.has(row.id)&&!hidden.has(row.id)&&!suppressed.has(row.id)&&
        (exceptions.has(row.id)||!v.excluded.includes(rowType(row))))visible.add(row.id)
  }
  return {tasks:candidates.filter(r=>visible.has(r.id)),groups:shown,parents,suppressed}
}
