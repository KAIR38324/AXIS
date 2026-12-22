import {useEffect,useRef,useState} from 'react'
import {createPortal} from 'react-dom'
import {Icon} from './Marks'
import {menuMotion} from './Interaction'
import {everything,projectRows,restricted,titles,types,rowType,type Visibility} from './visibility'
import type {Task} from './TaskTree'
import './visibility.css'

type Props={
  value:Visibility; change:(next:Visibility)=>void
  overview:boolean; rows:Task[]
}

export function VisibilityControls({value,change,overview,rows}:Props) {
  const [search,find]=useState('')
  const {excluded,hidden,included=[]}=value
  const available=types.filter(t=>overview||t!=='project')
  const lookup=new Map(rows.map(r=>[r.id,r]))
  const needle=search.trim().toLowerCase()
  const listed=needle?rows.filter(r=>(r.name||r.id).toLowerCase().includes(needle)):[]
  const exceptions=[...hidden.map(h=>h.id),...included]
  const ids=needle?listed.slice(0,80).map(r=>r.id):exceptions
  const groups=rows.filter(r=>r.kind==='project')
  const tasks=rows.filter(r=>r.kind!=='project')
  const visible=projectRows(tasks,groups,tasks,groups,value)
  const showing=new Set([...visible.groups,...visible.tasks].map(r=>r.id))
  function toggle(id:string) {
    const next:Visibility={...value,hidden:hidden.filter(h=>h.id!==id),included:included.filter(i=>i!==id)}
    if(showing.has(id)){
      const branch=lookup.get(id)?.kind==='stage'
      if(branch||!included.includes(id))next.hidden.push({id,branch})
    }else if(lookup.has(id)){
      const projected=projectRows(tasks,groups,tasks,groups,next)
      if(![...projected.groups,...projected.tasks].some(r=>r.id===id)){
        next.included?.push(id)
        next.isolate=undefined
      }
    }
    change(next)
  }
  return <div className="visibility-controls">
    <div className="visibility-heading">
      <strong>条目类型</strong>
      <button type="button" aria-label="恢复全部显示" disabled={!restricted(value)}
        onClick={()=>{find('');change(everything)}}>恢复全部</button>
    </div>
    <input className="visibility-search" type="search" aria-label="搜索阶段或条目"
      placeholder="搜索阶段或条目" value={search} onChange={e=>find(e.target.value)}/>
    {!needle && available.map(type=>{
      const on=!excluded.includes(type)
      const only=on&&available.every(t=>t===type||excluded.includes(t))
      return <div key={type} className="visibility-option">
        <button type="button" role="checkbox" aria-checked={on}
          onClick={()=>change({...value,excluded:on?[...excluded,type]:excluded.filter(t=>t!==type),
            included:included.filter(id=>{const r=lookup.get(id);return r&&rowType(r)!==type})})}>
          <i>{on&&<Icon id="check" size={13}/>}</i>{titles[type]}
        </button>
        <button type="button" aria-label={'仅显示'+titles[type]} aria-pressed={only}
          onClick={()=>change({...value,included:[],excluded:only?[]:available.filter(t=>t!==type)})}>
          {only?'全部类型':'仅显示'}
        </button>
      </div>
    })}
    {(needle||exceptions.length>0) && <div className="visibility-hidden">
      <div className="visibility-heading">
        <strong>{needle?'搜索结果 · '+listed.length:(included.length?'单独设置':'单独隐藏')+' · '+ids.length}</strong>
        {needle?<button type="button" onClick={()=>find('')}>返回</button>:
          <button type="button" onClick={()=>change({...value,hidden:[],included:[]})}>重置单项</button>}
      </div>
      {ids.map(id=>{
        const row=lookup.get(id)
        const name=row?.name||id
        const branch=hidden.find(h=>h.id===id)?.branch
        const on=showing.has(id)
        const parent=row && lookup.get(row.parent??row.project)
        const blocked=!!row && row.kind!=='project' && visible.suppressed?.has(row.parent??row.project)
        const scope=blocked?'请先显示上级':branch||(on&&row?.kind==='stage')?'含子项':''
        const hint=[row?titles[rowType(row)]:'',parent && parent.id!==id?parent.name:'',scope].filter(Boolean).join(' · ')
        return <button type="button" key={id} disabled={blocked} title={[name,hint].filter(Boolean).join(' · ')}
          aria-label={(on?'隐藏 ':'显示 ')+name} onClick={()=>toggle(id)}>
          <div>{name}{hint&&<small>{hint}</small>}</div><Icon id={on?'eye':'eyeOff'} size={16}/>
        </button>
      })}
      {!ids.length && <small>没有匹配条目</small>}
      {listed.length>ids.length && <small>仅列出前 80 项，请细化搜索</small>}
    </div>}
  </div>
}

export type HideTarget={row:Task; x:number; y:number}
export function HideMenu({target,hide,close,isolate}:{target:HideTarget;hide:(id:string,branch:boolean)=>void;close:()=>void;isolate:()=>void}){
  const panel=useRef<HTMLDivElement>(null)
  useEffect(()=>{
    const el=panel.current!
    const dismiss=(event:Event)=>{if(!el.contains(event.target as Node))close()}
    const escape=(event:KeyboardEvent)=>{
      if(event.key==='Escape'){event.preventDefault();event.stopPropagation();close()}
    }
    el.querySelector('button')?.focus({preventScroll:true})
    const controller=new AbortController()
    const opts={capture:true,signal:controller.signal}
    window.addEventListener('pointerdown',dismiss,opts)
    window.addEventListener('focusin',dismiss,opts)
    window.addEventListener('wheel',dismiss,opts)
    window.addEventListener('keydown',escape,opts)
    window.addEventListener('resize',close,opts)
    return ()=>controller.abort()
  },[target,close])
  const {row,x,y}=target
  const branch=row.kind==='project'||row.kind==='stage'||row.summary?.hasChildren
  return createPortal(<div ref={panel} className="axis-menu visibility-context" role="group" aria-label="条目显示"
      style={{left:Math.max(6,Math.min(innerWidth-210,x)),top:Math.max(6,Math.min(innerHeight-166,y))}}>
    <div ref={menuMotion}>
      <strong>{row.name||row.id}</strong>
      <button onClick={()=>hide(row.id,false)}><Icon id="eyeOff" size={15}/>仅隐藏此条目</button>
      {branch&&<button onClick={()=>hide(row.id,true)}><Icon id="layers" size={15}/>隐藏此条目和子项</button>}
      <button onClick={isolate}><Icon id="eye" size={15}/>仅显示此{row.kind==='stage'?'阶段':row.kind==='project'?'项目':'条目'}{branch?'和子项':''}</button>
    </div>
  </div>,document.body)
}
