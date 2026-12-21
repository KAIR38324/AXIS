import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Icon, Mark } from './Marks'
import { isWorkItem, type Project, type Task } from './TaskTree'
import { Preferences } from './Preferences'
import { Approval } from './Approval'
import { iso, serial, today } from './axis'
import { StartArt } from './StartArt'
import symbol from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import wordmark from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-wordmark.svg'
import './start.css'

type StartProps = {
  projects: Project[]; groups: Task[]; rows: Task[]
  loading: boolean; busy: boolean; error: string
  create(): void; enter(id:string): void; importDemo(): void; day(): void; retry(): void
  children: ReactNode
}

function schedule(range: [string,string] | undefined, date: string) {
  if(!range?.[0] || !range[1])return '未排期'
  const [from,to]=range
  const short=from.slice(0,4)===date.slice(0,4) && to.slice(0,4)===date.slice(0,4)
  const label=(s:string)=>s.slice(short?5:0).replaceAll('-','/')
  return from===to?label(from):label(from)+' – '+label(to)
}

// A single time scale for every project, including those hidden by the search.
function projectSchedule(groups:Task[],rows:Task[],date:string){
  const work=new Map<string,{count:number;milestones:Task[]}>()
  for(const row of rows){
    if(!isWorkItem(row))continue
    let item=work.get(row.project)
    if(!item){item={count:0,milestones:[]};work.set(row.project,item)}
    item.count++
    if(row.kind==='milestone' && row.end)item.milestones.push(row)
  }
  let first=Infinity,last=-Infinity
  const summary=new Map(groups.map(g=>{
    const range=g.summary?.range
    if(range?.[0] && range[1]){
      first=Math.min(first,serial(range[0]))
      last=Math.max(last,serial(range[1]))
    }
    return [g.id,g]
  }))
  const now=serial(date)
  if(first===Infinity){first=now-3;last=now+3}
  const length=Math.max(last-first+1,7)
  const pad=Math.max(1,Math.ceil(length*.065))
  const start=first-pad
  const days=length+pad*2
  const position=(d:number)=>(d-start)*100/days+'%'
  const tick=(d:number)=>iso(d).slice(days>365?2:5).replaceAll('-','/')
  const marks=Array.from({length:5},(_,i)=>first+Math.round((length-1)*i/4))
  const inRange=now>=first && now<=first+length-1
  if(inRange){
    const closest=marks.reduce((a,b)=>Math.abs(a-now)<Math.abs(b-now)?a:b)
    marks[marks.indexOf(closest)]=now
  }
  return {position,summary,work,days,ticks:marks.map(d=>({
    x:position(d+.5),label:tick(d),today:d===now
  }))}
}

export function StartPage({projects,groups,rows,loading,busy,error,create,enter,importDemo,day,retry,children}:StartProps) {
  const [query,search]=useState('')
  const [arriving,setArriving]=useState(true)
  const input=useRef<HTMLInputElement>(null)
  const [date,setDate]=useState(today)
  const board=useMemo(()=>projectSchedule(groups,rows,date),[groups,rows,date])
  const ids=new Set(projects.map(p=>p.id))
  // demo.import creates related IDs. Names and artwork are user-editable.
  const existing=projects.some(p=>ids.has(p.id+'-studio') && ids.has(p.id+'-site'))
  const filtered=projects.filter(p=>p.name.toLowerCase().includes(query.trim().toLowerCase()))
  const [year,month,dayNumber]=date.split('-').map(Number)
  const weekday='日一二三四五六'[new Date(year,month-1,dayNumber).getDay()]
  const demoHint=busy?'正在导入…':existing?'打开已有示范项目总览':'导入三个并行项目和今天的任务清单'
  useEffect(()=>{
    function currentDay(){setDate(today())}
    function shortcut(e:KeyboardEvent){
      if(document.querySelector('dialog[open]') || e.isComposing || e.defaultPrevented)return
      if((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==='k' && input.current){
        e.preventDefault()
        input.current.focus()
        input.current.select()
      }
    }
    window.addEventListener('focus',currentDay)
    window.addEventListener('keydown',shortcut)
    const timer=window.setInterval(currentDay,60000)
    return ()=>{
      window.removeEventListener('focus',currentDay)
      window.removeEventListener('keydown',shortcut)
      clearInterval(timer)
    }
  },[])

  return <main className="axis-shell axis-start" aria-label="开始" data-axis-ready="">
    <header className="start-header">
      <div className="start-logo"><img src={symbol} alt="" width={33}/><img src={wordmark} alt="AXIS" width={64}/></div>
      <Approval/>
      <button className="start-day" disabled={busy} onClick={day}><Icon id="calendar" size={18}/>我的一天</button>
      <div className="axis-gear" title="设置"><Icon id="settings" size={19}/><Preferences/></div>
    </header>
    <div className="start-body">
      <section className="start-welcome" aria-label="快速开始">
        <StartArt/>
        <time dateTime={date}>{year} 年 {month} 月 {dayNumber} 日<span/>星期{weekday}</time>
        <h1>我的工作区</h1>
        <div className="start-actions">
          <button className="start-create" onClick={create} disabled={loading||busy}><Icon id="add" size={18}/>新建项目</button>
          <button className="start-example" onClick={existing?()=>enter('*'):importDemo} disabled={loading||busy}
            title={demoHint} aria-describedby="demo-hint"><Icon id="template"/>从参考样式开始</button>
          <span id="demo-hint" hidden>{demoHint}</span>
        </div>
      </section>
      <section aria-label="我的项目" className="start-projects" aria-busy={loading&&!error} data-arriving={arriving||undefined}>
        <div className="start-list-head">
          <h2>我的项目</h2><span>{projects.length}</span>
          {!!projects.length && <label><Icon id="search" size={16}/><input type="search" ref={input} aria-label="搜索项目" placeholder="搜索项目"
            value={query} onChange={e=>{setArriving(false);search(e.target.value)}} onKeyDown={e=>{
              if(e.key==='Escape')search('')
              if(e.key==='Enter' && !e.nativeEvent.isComposing && filtered.length===1 && !busy && !loading)enter(filtered[0].id)
            }}/>
            {!query && <kbd>Ctrl K</kbd>}
          </label>}
          <button className="start-overview" disabled={loading||busy} onClick={()=>enter('*')}>
            <Icon id="layers" size={18}/>项目总览<Icon id="arrow" size={16}/>
          </button>
        </div>
        {error ? <div className="start-note" role="alert">{error}<button onClick={retry}>重新加载</button></div>
          : loading ? <div className="start-note" role="status">正在读取项目…</div>
          : !projects.length ? <div className="start-note"><Mark id="folder" size={44}/><strong>还没有项目</strong>新建项目，或从参考样式开始体验并行排期。</div>
          : !filtered.length ? <div className="start-note">没有匹配的项目<button onClick={()=>search('')}>清空搜索</button></div>
          : <div className="start-list">
            <div className="start-headings" aria-hidden="true">
              <span>项目名称</span><span>完成度</span>
              <div className="start-scale">{board.ticks.map(t=><span key={t.x} className={t.today?'start-current':''} style={{left:t.x}}>{t.today?'今天':t.label}</span>)}</div>
            </div>
            {filtered.map(p=>{
              const group=board.summary.get(p.id)
              const range=group?.summary?.range
              const percent=group?.summary?.progress
              const item=board.work.get(p.id)
              const label=schedule(range,date)
              return <button key={p.id} className="start-row" aria-label={p.name} aria-describedby={'info-'+p.id}
                data-phase={group?.phase} disabled={busy} onClick={()=>enter(p.id)}>
                <span className="start-identity">
                  <Mark id={p.icon} size={42}/>
                  <span className="start-name"><strong title={p.name}>{p.name}</strong>
                    <small id={'info-'+p.id}>{item?.count??0} 项任务<span>·</span>{label}
                      {percent!=null && <span hidden>，已完成 {Math.round(percent)}%</span>}
                    </small>
                  </span>
                </span>
                <span className="start-progress">
                  <svg width="18" height="18" viewBox="0 0 20 20" aria-hidden="true">
                    <circle cx="10" cy="10" r="8" fill="none" stroke="var(--tint)" strokeWidth="3"/>
                    {!!percent && <circle cx="10" cy="10" r="8" fill="none" stroke="var(--tone)" strokeWidth="3" pathLength="100" strokeDasharray={percent+' 100'} strokeLinecap="round" transform="rotate(-90 10 10)"/>}
                  </svg>
                  {percent==null?'—':Math.round(percent)+'%'}
                </span>
                <span className="start-track" aria-hidden="true">
                  {board.ticks.map(t=><i key={t.x} className={t.today?'start-current':''} style={{left:t.x}}/>)}
                  {range?.[0] && range[1] && <span className="start-span" style={{
                    left:board.position(serial(range[0])),width:(serial(range[1])-serial(range[0])+1)*100/board.days+'%'
                  }}><i style={{width:(percent??0)+'%'}}/></span>}
                  {item?.milestones.map(m=><i key={m.id} className="start-point" title={m.name+' · '+m.end}
                    style={{left:board.position(serial(m.end!)+.5)}}/>)}
                </span>
                <Icon id="right" size={16}/>
              </button>
            })}
          </div>}
      </section>
    </div>
    {children}
  </main>
}
