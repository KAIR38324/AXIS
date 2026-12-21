import {useLayoutEffect,useRef,useState,type PointerEvent as Press,type RefObject} from 'react'
import {createPortal} from 'react-dom'
import {call} from './bridge'
import type {Lane} from './TaskTree'
import {coordinates} from './PlanBar'
import type {Grid} from './Timeline'

type Point={x:number;y:number}
type Draw={from:Point;to:Point;target?:string;id:string;existing?:boolean;remove?:boolean}

export function relationText(row:Lane,full=false) {
  const group=(prefix:string,peers?:{name:string}[])=>{
    if(!peers?.length)return ''
    return prefix+(full?peers.map(t=>t.name).join('、'):peers[0].name+(peers.length>1?' +'+(peers.length-1):''))
  }
  return [group('前置 ',row.predecessors),group('后续 ',row.successors)].filter(Boolean).join(' · ')
}

// Vertical segments run in the gap between rows, not across the task labels.
export function route(x:number,y:number,a:number,b:number,mid:number){
  const out=x+8, into=a-9
  if(into>=out){
    const bend=(x+a)/2, r=Math.min(5,(a-x)/5,Math.abs(y-b)/2)
    const d=Math.sign(b-y)*r
    return 'M'+x+' '+y+' H'+(bend-r)+' Q'+bend+' '+y+' '+bend+' '+(y+d)+' V'+(b-d)+' Q'+bend+' '+b+' '+(bend+r)+' '+b+' H'+a
  }
  return 'M'+x+' '+y+' H'+out+' V'+mid+' H'+into+' V'+b+' H'+a
}

export function useDependencies(sheet:RefObject<HTMLDivElement|null>,rows:Lane[],revision:number,
  reveal:()=>void,fail:(message:string)=>void) {
  const [draw,paint]=useState<Draw>()
  const cancel=useRef<(()=>void)|null>(null)
  const busy=useRef(false)
  useLayoutEffect(()=>()=>cancel.current?.(),[revision])
  async function save(id:string,target:string,remove=false){
    if(busy.current || id===target)return
    const task=rows.find(r=>r.id===target)
    if(!task || task.kind!=='task')return
    if(!remove&&task.dependencies?.includes(id)){reveal();return}
    busy.current=true
    try{
      const result=await call('dependency.set',{id:target,target:id,enabled:!remove,revision})
      if(result.code)throw Error(String(result.message||'无法保存依赖'))
      if(!remove)reveal()
    }catch(e){fail(e instanceof Error?e.message:'未保存依赖，请重试')}
    finally{busy.current=false}
  }
  function start(e:Press<HTMLButtonElement>,id:string) {
    if(e.button!==0||!e.isPrimary||busy.current||!sheet.current)return
    e.stopPropagation()
    e.preventDefault()
    cancel.current?.()
    const origin=e.currentTarget.getBoundingClientRect()
    const from={x:origin.left+origin.width/2,y:origin.top+origin.height/2}
    const surface=sheet.current
    const pointer=e.pointerId
    const events=new AbortController()
    const options={capture:true,signal:events.signal}
    function clear(){
      events.abort()
      cancel.current=null
      paint(undefined)
    }
    cancel.current=clear
    function locate(ev:PointerEvent):Draw{
      const free={id,from,to:{x:ev.clientX,y:ev.clientY}}
      const point=document.elementFromPoint(ev.clientX,ev.clientY)
      const lane=point?.closest<HTMLElement>('[data-task]')
      if(!lane||!surface.contains(lane)||lane.dataset.task===id)return free
      const bar=lane.querySelector<HTMLElement>('.plan-bar')
      if(!bar)return free
      const rect=bar.getBoundingClientRect()
      if(ev.clientX<rect.left-14 || ev.clientX>rect.right+3 ||
         ev.clientY<rect.top-8 || ev.clientY>rect.bottom+8)return free
      const target=lane.dataset.task
      const existing=rows.find(r=>r.id===target)?.dependencies?.includes(id)
      return {id,from,to:{x:rect.left,y:rect.top+rect.height/2},target,existing,remove:existing&&ev.ctrlKey}
    }
    paint({id,from,to:from})
    window.addEventListener('pointermove',ev=>{
      if(ev.pointerId===pointer)paint(locate(ev))
    },options)
    window.addEventListener('pointerup',ev=>{
      if(ev.pointerId!==pointer)return
      const {target,remove}=locate(ev)
      clear()
      if(target)void save(id,target,remove)
    },options)
    function modifier(ev:KeyboardEvent){
      if(ev.key==='Control')paint(d=>d?.existing?{...d,remove:ev.ctrlKey}:d)
    }
    window.addEventListener('keyup',modifier,options)
    window.addEventListener('keydown',ev=>{
      modifier(ev)
      if(ev.key==='Escape'){ev.stopPropagation();ev.preventDefault();clear()}
    },options)
    window.addEventListener('pointercancel',clear,options)
    window.addEventListener('blur',clear,options)
    surface.addEventListener('scroll',clear,options)
  }
  function port(row:Lane,part:'tail'|'row',grid:Grid){
    if(row.kind!=='task')return null
    const [startDay,end]=row.summary?.range??[row.start,row.end]
    const box=coordinates(grid,{start:startDay,end},false)
    if(!box)return null
    const label='从「'+row.name+'」'+(part==='tail'?'条尾':'任务行')+'拖出依赖'
    return <button type="button" tabIndex={-1} className={'dep-port '+part} aria-label={label}
      title="拖到后续任务条的起点，按住 Ctrl 重连可解除，Esc 取消" data-testid={'link-'+part+'-'+row.id}
      style={part==='tail'?{left:box.right+1}:undefined}
      onClick={e=>e.stopPropagation()} onPointerDown={e=>start(e,row.id)}>
      {part==='row'?<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round">
        <path d="M6.5 4.5 8 3a3.54 3.54 0 1 1 5 5l-1.5 1.5M4.5 6.5 3 8a3.54 3.54 0 1 0 5 5l1.5-1.5M5.5 10.5l5-5"/></svg>:<i/>}
    </button>
  }
  const preview=draw&&createPortal(<><svg className="dep-preview" data-testid="link-preview" aria-hidden="true">
    <path d={route(draw.from.x,draw.from.y,draw.to.x,draw.to.y,(draw.from.y+draw.to.y)/2)} fill="none" strokeDasharray="4 4"/>
    <circle cx={draw.to.x} cy={draw.to.y} r={draw.target?5:3} fill="white"/>
  </svg><div className="dep-hint" role="status">{draw.remove?'松开解除依赖':draw.existing?'依赖已存在 · 按住 Ctrl 解除':
    draw.target?'松开即可建立依赖':'拖至后续任务的起点'}<kbd>Esc 取消</kbd></div></>,document.body)
  return {port,preview,draw}
}
