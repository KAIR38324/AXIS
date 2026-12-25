import {useLayoutEffect,useRef,useState} from 'react'
import {Icon} from './Marks'
import './TimeField.css'

export const toHours=(minutes?:number|null)=>minutes==null?'':String(Number((minutes/60).toFixed(2)))
export const toMinutes=(hours:FormDataEntryValue|null)=>{
  const value=Number(hours)
  return value>0 ? Math.max(1,Math.round(value*60)) : 0
}

const pad=(n:number)=>String(n).padStart(2,'0')
const pattern='(?:[01][0-9]|2[0-3]):[0-5][0-9]'
const clock=new RegExp('^'+pattern+'$')
export function slotDuration([a,b]:string[]){
  const minutes=(s:string)=>Number(s.slice(0,2))*60+Number(s.slice(3))
  return clock.test(a)&&clock.test(b)?minutes(b)-minutes(a):null
}

type Props={label:string;value:string;onChange:(value:string)=>void;end:boolean}
export function TimeField({label,value,onChange,end}:Props){
  const input=useRef<HTMLInputElement>(null)
  const panel=useRef<HTMLDivElement>(null)
  const [hour,setHour]=useState<string|null>(null)
  const open=hour!==null
  function show(){setHour(clock.test(value)?value.slice(0,2):'')}
  function close(){setHour(null)}
  function choose(time:string){
    onChange(time)
    close()
    input.current?.focus({preventScroll:true})
  }
  useLayoutEffect(()=>{
    if(!open)return
    const box=panel.current!, anchor=input.current!
    box.showPopover()
    function position(){
      const r=anchor.getBoundingClientRect()
      const above=r.top-box.offsetHeight-6
      const below=r.bottom+6
      const top=below+box.offsetHeight<=innerHeight-8?below:above>=8?above:Math.max(8,innerHeight-box.offsetHeight-8)
      box.style.top=top+'px'
      box.style.left=Math.max(8,Math.min(innerWidth-box.offsetWidth-8,end?r.right-box.offsetWidth:r.left))+'px'
    }
    function outside(e:Event){
      if(e.target!==anchor&&!box.contains(e.target as Node))close()
    }
    position()
    window.addEventListener('resize',position)
    document.addEventListener('scroll',position,true)
    document.addEventListener('pointerdown',outside,true)
    document.addEventListener('focusin',outside,true)
    return ()=>{
      window.removeEventListener('resize',position)
      document.removeEventListener('scroll',position,true)
      document.removeEventListener('pointerdown',outside,true)
      document.removeEventListener('focusin',outside,true)
      if(box.matches(':popover-open'))box.hidePopover()
    }
  },[open,end])
  return <div className="axis-clock" onKeyDown={e=>{
    if(e.key==='Escape'&&open){
      e.preventDefault();e.stopPropagation();close();input.current?.focus({preventScroll:true})
    }
  }}>
    <Icon id="run" size={16}/>
    <input type="text" aria-label={label} aria-expanded={open} autoComplete="off" placeholder={end?'结束时间':'开始时间'}
      ref={input} required pattern={pattern} title="24 小时制，例如 09:15" maxLength={5}
      value={value} onClick={e=>{e.currentTarget.select();open?close():show()}}
      onChange={e=>{
        const t=e.target.value.replace('：',':')
        onChange(/^\d{4}$/.test(t)?t.slice(0,2)+':'+t.slice(2):t)
        close()
      }}
      onBlur={()=>{
        if(/^\d:\d\d$/.test(value))onChange('0'+value)
        if(/^\d{3}$/.test(value))onChange('0'+value[0]+':'+value.slice(1))
      }}
      onKeyDown={e=>{
        if(e.key==='ArrowDown'){e.preventDefault();show()}
        if(e.key==='Enter'&&open){e.preventDefault();if(hour)choose(hour+':'+(clock.test(value)?value.slice(3):'00'))}
      }}/>
    <Icon id="down" size={14}/>
    {open&&<div ref={panel} className="slot-picker" role="group" aria-label={label+'选择器'} popover="manual">
      <div className="slot-top"><strong>{end?'结束时间':'开始时间'}</strong>
        <b>{hour||'--'} : {clock.test(value)?value.slice(3):'--'}</b></div>
      <div className="slot-label">小时</div>
      <div className="slot-grid">{Array.from({length:24},(_,i)=>
        <button type="button" key={i} aria-label={pad(i)+' 时'} aria-pressed={hour===pad(i)}
          onClick={()=>setHour(pad(i))}>{pad(i)}</button>)}</div>
      <div className="slot-label">分钟<small>也可直接输入 09:07</small></div>
      <div className="slot-grid">{Array.from({length:12},(_,i)=>pad(i*5)).map(m=>
        <button type="button" key={m} aria-label={m+' 分'} disabled={!hour}
          aria-pressed={value.slice(3)===m} onClick={()=>choose(hour+':'+m)}>{m}</button>)}</div>
    </div>}
  </div>
}

const time=(n:number)=>pad(Math.floor(n/60))+':'+pad(n%60)
export function nextSlot(slots:[string,string][]):[string,string]{
  const end=Math.max(0,...slots.map(pair=>slotDuration(['00:00',pair[1]])??0))
  const start=end>0&&end<1439?end:540
  return [time(start),time(Math.min(1439,start+60))]
}
const clamp=(n:number,min:number,max:number)=>Math.min(max,Math.max(min,n))
type Edge='start'|'end'|'move'
export function SlotRail({pair,index,update}:{pair:[string,string];index:number;update:(p:[string,string])=>void}){
  const drag=useRef<{edge:Edge;x:number;width:number;a:number;b:number}|null>(null)
  const a=slotDuration(['00:00',pair[0]])??0
  const b=slotDuration(['00:00',pair[1]])??0
  if(b<=a)return null
  function adjust(edge:Edge,left:number,right:number,delta:number){
    if(edge==='move'){
      const shift=clamp(delta,-left,1439-right)
      update([time(left+shift),time(right+shift)])
    }else if(edge==='start')update([time(clamp(left+delta,0,right-1)),time(right)])
    else update([time(left),time(clamp(right+delta,left+1,1439))])
  }
  function thumb(edge:'start'|'end',value:number){
    const first=edge==='start'
    return <span role="slider" tabIndex={0} data-edge={edge}
      aria-label={(first?'开始':'结束')+'滑块 '+(index+1)} aria-valuemin={first?0:a+1}
      aria-valuemax={first?b-1:1439} aria-valuenow={value} aria-valuetext={time(value)}
      style={{left:value/14.4+'%',marginTop:b-a<85?(first?-7:7):0}}
      onKeyDown={e=>{
        const step=e.shiftKey?1:5
        const keys:Record<string,number>={ArrowRight:step,ArrowUp:step,ArrowLeft:-step,ArrowDown:-step,Home:-1440,End:1440}
        if(e.key in keys){e.preventDefault();adjust(edge,a,b,keys[e.key])}
      }}/>
  }
  return <div className="slot-scale">
    <div className="slot-rail" onPointerDown={e=>{
      if(!e.isPrimary||e.button!==0)return
      e.preventDefault()
      const {left,width}=e.currentTarget.getBoundingClientRect()
      const t=Math.round((e.clientX-left)*288/width)*5
      const hit=(e.target as HTMLElement).dataset.edge as Edge|undefined
      const edge=hit??(Math.abs(t-a)<Math.abs(t-b)?'start':'end')
      e.currentTarget.setPointerCapture(e.pointerId)
      drag.current={edge,x:e.clientX,width,a,b}
      if(!hit){
        const v=clamp(t,0,1439)
        if(edge==='start')drag.current.a=Math.min(v,b-1)
        else drag.current.b=Math.max(v,a+1)
        adjust(edge,drag.current.a,drag.current.b,0)
      }
    }} onPointerMove={e=>{
      const d=drag.current
      if(d&&e.currentTarget.hasPointerCapture(e.pointerId))
        adjust(d.edge,d.a,d.b,Math.round((e.clientX-d.x)*288/d.width)*5)
    }} onLostPointerCapture={()=>{drag.current=null}}>
      <span data-edge="move" style={{left:a/14.4+'%',width:(b-a)/14.4+'%'}}/>
      {thumb('start',a)}{thumb('end',b)}
    </div>
    <div aria-hidden="true">{['00','06','12','18','24'].map(h=><span key={h}>{h}</span>)}</div>
  </div>
}
