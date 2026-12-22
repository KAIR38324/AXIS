import { useMemo, useState } from 'react'
import type { Project, Task } from './TaskTree'

const key = 'axis:project-order'
function load():string[] {
  try {
    const ids = JSON.parse(localStorage.getItem(key) ?? '[]')
    if (Array.isArray(ids)) return ids.filter(id=>typeof id==='string')
  } catch { /* The workspace stays usable without local storage. */ }
  return []
}

export function useProjectOrder(catalog:Project[], partitions:Task[]) {
  const [order, setOrder] = useState(load)
  const rank = useMemo(()=>new Map(order.map((id,i)=>[id,i])),[order])
  function compare(a:{id:string},b:{id:string}) {
    return (rank.get(a.id)??Infinity)-(rank.get(b.id)??Infinity)
  }
  const projects=useMemo(()=>[...catalog].sort(compare),[catalog,rank])
  const groups=useMemo(()=>[...partitions].sort(compare),[partitions,rank])
  function moveProject(id:string, target:string, after:boolean) {
    if(id===target || !projects.some(p=>p.id===id))return
    const next=projects.map(p=>p.id).filter(p=>p!==id)
    const index=next.indexOf(target)
    if(index<0)return
    next.splice(index+Number(after),0,id)
    setOrder(next)
    try {localStorage.setItem(key,JSON.stringify(next))} catch { /* session only */ }
  }
  return {projects,groups,moveProject}
}
