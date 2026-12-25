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

type Props={label:string;value:string;onChange:(value:string)=>void}
export function TimeField({label,value,onChange}:Props){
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
      box.style.left=Math.max(8,Math.min(innerWidth-box.offsetWidth-8,r.left))+'px'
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
  },[open])
  return <div className="axis-clock" onKeyDown={e=>{
    if(e.key==='Escape'&&open){
      e.preventDefault();e.stopPropagation();close();input.current?.focus({preventScroll:true})
    }
  }}>
    <Icon id="run" size={16}/>
    <input type="text" aria-label={label} aria-expanded={open} autoComplete="off" placeholder="开始时间"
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
      <div className="slot-top"><strong>开始时间</strong>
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
export function slotEnd(start:string,hours:string){
  const from=slotDuration(['00:00',start])
  const minutes=toMinutes(hours)
  return from!==null && minutes>0 && from+minutes<1440 ? time(from+minutes) : ''
}
