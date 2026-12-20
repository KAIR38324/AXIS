import { useEffect, useState, type ReactElement } from 'react'
import { subscribe, type Data } from './bridge'
import { iso, serial, today } from './axis'
import { Calendar, formatTime, request, SheetDialog, type DaySettings } from './Calendar'
import { Mark, Icon } from './Marks'
import type { Task, Project } from './TaskTree'
import './personal.css'

type Slot=[string,string]
type Actual={entryId:string;minutes:number}
type Entry={id:string;project:string;name:string;min?:number;minutes?:number;slots?:Slot[];remaining?:number
  priority?:string;actual?:Actual[];checked?:boolean;completed?:boolean;locked?:boolean}
type List={date:string;items:Entry[];total:number;balances:Entry[];revision:number}
type Timer={state:'idle'|'pending'|'running';id:string;start:string}
type Sheet={settings:DaySettings;list:List;timer:Timer}
const priority:Record<string,string>={high:'高',medium:'中',low:'低'}
const actualTime=(row:Entry)=>(row.actual ?? []).reduce((total,e)=>total+e.minutes,0)

function Hours({row,date,revision,close}:{row:Entry;date:string;revision:number;close():void}) {
  const [slots,edit] = useState<Slot[]>(row.slots ?? [])
  const [minutes,set] = useState(row.min?.toString() ?? '')
  const [duration,record]=useState('')
  const [entryId,correct]=useState('')
  const [busy,wait]=useState(false)
  const [error,fail]=useState('')
  async function write(op:string, args:Data) {
    wait(true)
    try { await request(op,{id:row.id,date,revision,...args});close() }
    catch(e){fail((e as Error).message);wait(false)}
  }
  const others=!!row.slots?.length
  return <SheetDialog title={row.name || row.id} close={close} busy={busy}>
    <p>{date} · 预计 {formatTime(row.min)}{row.locked?' · 已锁定':''}</p>
    <fieldset disabled={busy}>
      <form className="personal-line" onSubmit={e=>{e.preventDefault();void write('lock',{min:Number(minutes)})}}>
        <label>当日投入（分钟）<input required type="number" min="0" value={minutes} onChange={e=>set(e.target.value)}/></label>
        {row.locked && <button type="button" disabled={others} title={others?'请先移除具体时段':''}
          onClick={()=>void write('unlock',{})}>解除锁定</button>}
        <button className="primary">保存分配</button>
      </form>
      <p>手动分配会锁定当天的数值，其余工时在未锁定的工作日均分。</p>
      <form onSubmit={e=>{e.preventDefault();void write(slots.length?'block.set':'block.remove',{slots})}}>
        <h3>时间段 <small>可选</small></h3>
        {slots.map((pair,index)=><div className="slot-row" key={index}>
          {pair.map((time,k)=><input key={k} type="time" value={time} required aria-label={(k?'结束':'开始')+'时间 '+(index+1)}
            onChange={e=>edit(slots.map((s,i)=>i===index?(k?[s[0],e.target.value]:[e.target.value,s[1]]):s))}/>)}
          <button type="button" aria-label={'移除时段 '+(index+1)} onClick={()=>edit(slots.filter((_,i)=>i!==index))}><Icon id="close"/></button>
        </div>)}
        <div className="personal-line">
          <button type="button" onClick={()=>edit([...slots,['','']])}><Icon id="add" size={14}/>添加时间段</button>
          {(others || !!slots.length) && <button className="primary">保存时段</button>}
        </div>
      </form>
      <h3>实际投入</h3>
      {row.actual?.map(a=><button key={a.entryId} className="actual-history" onClick={()=>{correct(a.entryId);record(String(a.minutes))}}>
        {formatTime(a.minutes)} · 修正</button>)}
      <form className="personal-line" onSubmit={e=>{
        e.preventDefault()
        void write(entryId?'actual.correct':'actual.add',{minutes:Number(duration),entryId:entryId||undefined})
      }}>
        <label>实际投入（分钟）<input type="number" min="0" value={duration} required onChange={e=>record(e.target.value)}/></label>
        <button className="primary">{entryId?'保存修正':'记录实际投入'}</button>
      </form>
    </fieldset>
    {error && <p role="alert">{error}</p>}
  </SheetDialog>
}

function AddDaily({date,project,revision,close}:{date:string;project:string;revision:number;close():void}) {
  const [rows,fill]=useState<Task[]>([])
  const [chosen,choose]=useState('')
  const [min,set]=useState('')
  const [busy,wait]=useState(false)
  const [error,fail]=useState('')
  useEffect(()=>{
    void request('tree.list',project?{projects:[project]}:{}).then(result=>{
      fill((result.rows as Task[]).filter(row=>row.kind==='task' && !row.completed &&
        (!row.start||row.start<=date) && (!row.end||row.end>=date)))
    }).catch(e=>fail(e.message))
  },[project,date])
  const task=rows.find(r=>r.id===chosen)
  return <SheetDialog title="加入当日清单" close={close} busy={busy}>
    <form onSubmit={e=>{
      e.preventDefault()
      wait(true)
      void request(min?'lock':'daily.check',{date,id:chosen,revision,...(min?{min:Number(min)}:{checked:false})})
        .then(()=>close()).catch(e=>{fail(e.message);wait(false)})
    }}>
      <label>选择任务<select aria-label="选择任务" value={chosen} onChange={e=>choose(e.target.value)} required>
        <option value="" disabled>计划范围包含当日的任务</option>
        {rows.map(r=><option key={r.id} value={r.id}>{r.name || r.id}</option>)}
      </select></label>
      <label>当日投入（分钟）<input type="number" value={min} min="1" required={task?.minutes!=null}
        onChange={e=>set(e.target.value)} placeholder="尚未预计工时可留空"/></label>
      {error && <p role="alert">{error}</p>}
      <div className="form-actions"><button type="button" onClick={close}>取消</button>
        <button className="primary" disabled={busy}>加入清单</button></div>
    </form>
  </SheetDialog>
}

async function readDay(date:string):Promise<Sheet>{
  const [settings,list,timer]=await Promise.all([
    request('day',{date,settings:true}),request('daily',{date,details:true}),request('timer.resumeCheck')])
  return {settings,list,timer} as Sheet
}
// Prepare all three panels together before replacing the previous work surface.
export function useOpeningDay(active:boolean,date:string){
  const [opening,setOpening]=useState<{date:string;sheet?:Sheet;error?:string}>()
  useEffect(()=>{
    if(!active){setOpening(undefined);return}
    let live=true
    void readDay(date).then(sheet=>{if(live)setOpening({date,sheet})},
      e=>{if(live)setOpening({date,error:(e as Error).message})})
    return ()=>{live=false}
  },[active,date])
  return opening?.date===date?opening:undefined
}

export function Today({day,projects=[],open,initial}:{day:string;projects?:Project[];open?:(id:string)=>void;initial?:ReturnType<typeof useOpeningDay>}):ReactElement {
  const [date,go]=useState(day)
  const [sheet,show]=useState<Sheet|undefined>(initial?.sheet)
  const [scope,filter]=useState('')
  const [calendar,configure]=useState(false)
  const [adding,add]=useState(false)
  const [selected,edit]=useState<Entry>()
  const [error,fail]=useState('')
  const [busy,wait]=useState(false)
  const [retry,reload]=useState(0)
  useEffect(()=>{
    let version=0
    async function refresh() {
      const requestId=++version
      try {
        const next=await readDay(date)
        if(requestId===version) show(next)
      } catch(e) { if(requestId===version)fail((e as Error).message) }
    }
    const off=subscribe(refresh)
    if(!sheet || sheet.list.date!==date || retry) void refresh()
    return ()=>{++version;off()}
  },[date,retry])
  const list=sheet?.list.date===date?sheet.list:undefined
  const visible=(item:Entry)=>!scope||item.project===scope
  const rows=list?.items.filter(visible) ?? []
  const unapplied=list?.balances.filter(visible) ?? []
  const planned=rows.reduce((sum,r)=>sum+(r.min ?? 0),0)
  const timer=sheet?.timer
  async function save(op:string,args:Data) {
    if(busy||!list)return
    wait(true);fail('')
    try{await request(op,{...args,revision:list.revision})}
    catch(e){fail((e as Error).message)}
    finally {wait(false)}
  }
  const move=(n:number)=>go(iso(serial(date)+n))
  return <section className="personal">
    <div className="axis-tools day-tools">
      <button aria-label="前一天" onClick={()=>move(-1)}>‹</button>
      <input aria-label="清单日期" type="date" value={date} onChange={e=>{if(e.target.value)go(e.target.value)}}/>
      <button aria-label="后一天" onClick={()=>move(1)}>›</button>
      <button onClick={()=>go(today())}>今天</button>
      <select aria-label="清单范围" value={scope} onChange={e=>filter(e.target.value)}>
        <option value="">全部项目</option>
        {projects.map(p=><option key={p.id} value={p.id}>{p.name}</option>)}
      </select>
      <button disabled={!list} onClick={()=>configure(true)}><Icon id="calendar"/>工作日历</button>
    </div>
    {error && <div role="alert">{error}<button onClick={()=>{fail('');reload(n=>n+1)}}>重新读取</button></div>}
    {sheet && list && <div className="day-scroll">
      <div className="hours-band">
        <div><span>{scope?'当前项目预计':'预计投入'}</span><strong data-testid="planned">{formatTime(planned)}</strong></div>
        <div><span>个人可用</span><strong data-testid="available">{formatTime(sheet.settings.available)}</strong></div>
        <div><span>实际投入</span><strong>{formatTime(rows.reduce((sum,r)=>sum+actualTime(r),0))}</strong></div>
        {scope && <small>所有项目预计 {formatTime(list.total)}</small>}
      </div>
      {timer?.state==='pending' && <form className="timer-resume" onSubmit={e=>{
        e.preventDefault()
        const date = new Date(String(new FormData(e.currentTarget).get('at')))
        void save('timer.stop',{confirm:true,id:timer.id,at:date.toISOString()})
      }}>上次计时尚未结束，请核对结束时间。
        <input name="at" type="datetime-local" aria-label="实际结束时间" required/>
        <button disabled={busy}>确认结束</button></form>}
      {timer?.state==='running' && <div className="timer-resume">
        正在计时 · {list.items.find(r=>r.id===timer.id)?.name ?? timer.id}
        <button disabled={busy} onClick={()=>void save('timer.stop',{id:timer.id})}>停止计时</button></div>}
      <div className="day-title"><h2>当日清单 <small>{rows.length}</small></h2>
        <button onClick={()=>add(true)}><Icon id="add" size={15}/>加入任务</button></div>
      <div className="daily-head"><span>任务</span><span>所属项目</span><span>预计投入</span><span>实际投入</span><span>计时</span></div>
      {rows.map(r=>{
        const project=projects.find(p=>p.id===r.project)
        const running=timer?.id===r.id && timer?.state==='running'
        return <div className="daily-row" key={r.id} data-checked={r.checked}>
          <div>
            <input type="checkbox" data-testid={'daily-'+r.id} checked={r.checked} disabled={busy}
              aria-label={'当日完成 '+r.name} onChange={e=>void save('daily.check',{id:r.id,date,checked:e.target.checked})}/>
            <button onClick={()=>open?open(r.id):edit(r)} className="daily-name" title={r.name || r.id}>
              <b>{r.name || r.id}</b>
              {r.priority && <small>{priority[r.priority]}优先级</small>}
            </button>
          </div>
          <span><Mark id={project?.icon ?? 'launch'} size={20}/>{project?.name ?? r.project}</span>
          <button data-testid={'hours-'+r.id} className="day-amount" onClick={()=>edit(r)}>
            {formatTime(r.min)}{r.locked && <Icon id="lock" size={13}/>}</button>
          <button data-testid={'actual-'+r.id} onClick={()=>edit(r)}>{formatTime(actualTime(r))}</button>
          <button disabled={busy || timer?.state==='pending'} data-testid={'timer-'+r.id}
            aria-label={(running?'停止计时 ':'开始计时 ')+r.name} aria-pressed={running}
            onClick={()=>void save(running?'timer.stop':'timer.start',{id:r.id})}>
            <svg width="18" height="18" viewBox="0 0 20 20" aria-hidden="true">
              <circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" strokeWidth="1.5"/>
              <path d={running?'M7 7h6v6H7z':'M8 6.6v6.8l5.4-3.4z'} fill="currentColor"/>
            </svg>
          </button>
          {!!r.slots?.length && <div className="slot-list">
            {r.slots.map(([a,b],i)=><span key={i}>{a}–{b}</span>)}
            {!!r.remaining && <small>未指定时段 {formatTime(r.remaining)}</small>}
          </div>}
        </div>
      })}
      {!rows.length && <p className="empty">{scope?'所选项目当天没有安排':'当天没有安排'}。点击「加入任务」分配当天工时，无需指定时段。</p>}
      {!!unapplied.length && <section className="balances"><h3>未分配 · {formatTime(unapplied.reduce((a,r)=>a+Number(r.minutes),0))}</h3>
        {unapplied.map(r=><button key={r.id} onClick={()=>open?open(r.id):edit(r)}>{r.name} · {formatTime(r.minutes)}</button>)}</section>}
      {calendar && <Calendar date={date} settings={sheet.settings} close={()=>configure(false)}/>}
      {selected && <Hours row={selected} date={date} revision={list.revision} close={()=>edit(undefined)}/>}
      {adding && <AddDaily date={date} project={scope} revision={list.revision} close={()=>add(false)}/>}
    </div>}
  </section>
}
