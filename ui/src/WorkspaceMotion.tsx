import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'

const ease = 'cubic-bezier(.2,.78,.22,1)'
const reduce = () => matchMedia('(prefers-reduced-motion: reduce)').matches

// Move a single marker. Reading its current painted position lets rapid clicks
// redirect an unfinished animation without going back to the last destination.
export function SelectionMarker({rail=false}:{rail?:boolean}) {
  const ref=useRef<HTMLElement>(null)
  const previous=useRef<HTMLElement | null>(null)
  useLayoutEffect(()=>{
    const marker=ref.current!
    const parent=marker.parentElement!
    const target=parent.querySelector<HTMLElement>(rail?'.axis-space[aria-pressed=true]':'button[data-view][aria-pressed=true]')
    if(!target || !target.offsetHeight){
      marker.hidden=true
      previous.current=null
      return
    }
    const top=target.offsetTop+(rail?(target.offsetHeight-31)/2:0)
    const height=rail?31:target.offsetHeight
    if(previous.current===target && marker.style.top===top+'px' && marker.style.height===height+'px')return
    const moving=previous.current && previous.current!==target && !marker.hidden
    const from=marker.getBoundingClientRect().top
    marker.getAnimations().forEach(a=>a.cancel())
    marker.hidden=false
    marker.style.top=top+'px'
    marker.style.height=height+'px'
    previous.current=target
    if(!moving || reduce())return
    const dy=from-marker.getBoundingClientRect().top
    if(!dy || Math.abs(dy)>280)return
    marker.animate([{transform:'translateY('+dy+'px)'},{transform:'none'}],{duration:rail?220:210,easing:ease})
  })
  return <i aria-hidden="true" className={rail?'rail-glide':'nav-glide'} ref={ref}/>
}

type FrameProps={identity:string; pending:boolean; failed:boolean; children:ReactNode}

// Keep the last complete header, toolbar, grid and footer together while the
// next read is in flight. No stale task is interactive or paired with a new title.
export function WorkspaceFrame({identity, pending, failed, children}:FrameProps){
  const root=useRef<HTMLDivElement>(null)
  const complete=useRef<{identity:string; children:ReactNode} | null>(null)
  const [slow,setSlow]=useState(false)
  const animation=useRef<Animation | null>(null)
  useLayoutEffect(()=>{
    if(!pending || failed){setSlow(false);return}
    const timer=setTimeout(()=>setSlow(true),210)
    return ()=>clearTimeout(timer)
  },[pending,failed,identity])
  const hold=pending && !failed && !slow && complete.current!==null
  useLayoutEffect(()=>{
    if(failed){complete.current=null;return}
    if(pending)return
    const previous=complete.current
    complete.current={identity,children}
    if(!previous || previous.identity===identity || reduce())return
    const body=root.current?.querySelector<HTMLElement>('.axis-sheet, .personal')
    if(!body)return
    const active=animation.current
    const progress=active?.playState==='running' ? Number(active.effect?.getComputedTiming().progress??1) : 1
    active?.cancel()
    // Preserve contrast throughout the handoff. Never fade out a whole window.
    animation.current=body.animate([
      {opacity:1-.16*progress,transform:'translateY('+5*progress+'px)'},
      {opacity:1,transform:'none'},
    ],{duration:210,easing:ease})
  },[identity,pending,failed,children])
  return <div className="axis-work" ref={root} aria-busy={pending && !failed} inert={hold}>
    {hold ? complete.current?.children : children}
  </div>
}

export function LoadingRows(){
  return <div data-switch-placeholder="" role="status" aria-label="正在读取本地项目">
    {Array.from({length:12},(_,i)=><div key={i} aria-hidden="true"><i/><i/><i/></div>)}
  </div>
}
