import {useLayoutEffect, useRef, useState} from 'react'
import {iso,serial,today} from './axis'
import {Icon} from './Marks'
import './QuickDate.css'

const week = ['一','二','三','四','五','六','日']
const weekday = (day:string) => ((serial(day)+3)%7+7)%7
function valid(day:string){
  return /^\d{4}-\d\d-\d\d$/.test(day) && day>='0001-01-01' &&
    Number.isFinite(serial(day)) && iso(serial(day))===day
}

type Props = {compact?:boolean;label:string; value:string; start:string; end:string; required?:boolean; change:(v:string)=>void}
export function QuickDate({compact,label,value,start,end,required,change}:Props){
  const field=useRef<HTMLInputElement>(null)
  const panel=useRef<HTMLDivElement>(null)
  const [draft,edit]=useState<string|null>(null)
  const [cursor,move]=useState('')
  useLayoutEffect(()=>edit(null),[value])
  const now=today()
  const anchor=cursor||value||now
  const first=anchor.slice(0,7)+'-01'
  const origin=serial(first)-weekday(first)
  const isEnd=label==='结束日期'||label==='计划结束'
  const minimum=isEnd?start:''
  function close(restore=false){
    move('')
    if(restore) field.current?.focus({preventScroll:true})
  }
  function choose(day:string){
    if(!valid(day)||day<minimum)return
    edit(null)
    change(day)
    close(true)
    field.current?.select()
  }
  function turn(step:number){
    const date=new Date(first+'T00:00:00Z')
    date.setUTCMonth(date.getUTCMonth()+step)
    const day=date.toISOString().slice(0,10)
    if(valid(day))move(day)
  }
  const open=!!cursor
  useLayoutEffect(()=>{
    if(!open)return
    const box=panel.current!, input=field.current!
    box.showPopover()
    function position(){
      const r=input.getBoundingClientRect()
      const above=r.top-8-box.offsetHeight
      box.style.top=Math.max(8,above>=8?above:Math.min(innerHeight-box.offsetHeight-8,r.bottom+8))+'px'
      box.style.left=Math.max(8,Math.min(innerWidth-box.offsetWidth-8,isEnd?r.right-box.offsetWidth:r.left))+'px'
    }
    function outside(e:Event){
      if(e.target!==input && !box.contains(e.target as Node))move('')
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
  },[open,isEnd])
  useLayoutEffect(()=>{
    field.current?.setCustomValidity(draft && !valid(draft)?'请输入有效日期，例如 2026-12-25':'')
  },[draft])
  return <div className="quick-date" onKeyDown={e=>{
    if(e.key==='Escape' && open){e.preventDefault();e.stopPropagation();close(true);return}
    if(!open && e.key==='ArrowDown'){e.preventDefault();move(value||now);return}
    if(!open || e.target!==field.current)return
    const steps:Record<string,number>={ArrowLeft:-1,ArrowRight:1,ArrowUp:-7,ArrowDown:7}
    if(e.key in steps){
      e.preventDefault()
      const next=iso(serial(cursor)+steps[e.key])
      if(valid(next))move(next)
    }else if(e.key==='Enter'){e.preventDefault();choose(cursor)}
  }}>
    <label>{!compact&&label}
      <span className="create-field">
        <Icon id="calendar" size={16}/>
        <input ref={field} value={draft??value} placeholder="选择日期" aria-label={label}
          autoComplete="off" required={required} maxLength={10} aria-expanded={open}
          onClick={e=>{e.currentTarget.select();move(value||now)}}
          onChange={e=>{
            const day=e.target.value
            close()
            edit(!day||valid(day)?null:day)
            if(!day||valid(day))change(day)
          }}/>
        {!compact && value && draft===null && <span className="date-display" aria-hidden="true">
          {value.slice(0,4)}年{Number(value.slice(5,7))}月{Number(value.slice(8))}日
          <small>周{week[weekday(value)]}</small>
        </span>}
        <Icon id="down" size={14}/>
      </span>
    </label>
    {open && <div ref={panel} popover="manual" className="quick-calendar" role="group" aria-label="选择日期">
      <div className="month-nav">
        <strong>{first.slice(0,4)} 年 {Number(first.slice(5,7))} 月</strong>
        <button type="button" onClick={()=>choose(now)} disabled={now<minimum}>今天</button>
        <button type="button" aria-label="上个月" onClick={()=>turn(-1)}><Icon id="left" size={16}/></button>
        <button type="button" aria-label="下个月" onClick={()=>turn(1)}><Icon id="right" size={16}/></button>
      </div>
      <div className="month-days">
        {week.map(d=><span key={d}>{d}</span>)}
        {Array.from({length:42},(_,i)=>{
          const day=iso(origin+i)
          const edge=day===start||day===end
          return <button type="button" key={day} aria-label={day} aria-pressed={edge}
            disabled={!valid(day)||day<minimum} onClick={()=>choose(day)}
            data-range={day>start && !!start && day<end || undefined}
            data-other={day.slice(0,7)!==first.slice(0,7)||undefined}
            data-current={day===now||undefined} data-cursor={day===cursor||undefined}>
            {Number(day.slice(8))}
          </button>
        })}
      </div>
    </div>}
  </div>
}
