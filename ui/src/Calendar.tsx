import { useEffect, useRef, useState, type ReactElement, type ReactNode } from 'react'
import { call, type Data } from './bridge'
import { Icon } from './Marks'

type Work = { work:boolean; available:number|null }
type Pattern = { anchor:string; weekStart:number; anchorWeek:'big'|'small'; big:Work[]; small:Work[] }
export type DaySettings = Work & { pattern: Pattern; revision:number; exception?:Work|null }
const week = ['周一','周二','周三','周四','周五','周六','周日']
export function formatTime(value?:number|null) {
  if (value==null) return '未设置'
  const hours = Math.floor(value / 60)
  return hours ? hours+' 小时'+(value%60?' '+value%60+' 分':'') : value+' 分钟'
}
export async function request(op:string,args:Data={}) {
  const data=await call(op,args)
  if(data.code) throw new Error(String(data.message ?? '读取失败，请重试。'))
  return data
}

export function SheetDialog({title,close,children,busy=false}:{title:string;close():void;children:ReactNode;busy?:boolean}) {
  const ref=useRef<HTMLDialogElement>(null)
  useEffect(()=>{
    ref.current?.showModal()
  },[])
  return <dialog className="personal-dialog" aria-label={title} ref={ref}
    onCancel={e=>{e.preventDefault(); e.stopPropagation();if(!busy)close()}}>
    <header><h2>{title}</h2><button aria-label="关闭" type="button" disabled={busy} onClick={close}><Icon id="close"/></button></header>
    {children}
  </dialog>
}

export function Calendar({date,settings,close}:{ date?:string;settings?:DaySettings;close?:()=>void }={}):ReactElement {
  const [single,select]=useState(false)
  const [pattern,edit]=useState(settings?.pattern)
  const [busy,wait]=useState(false)
  const [error,setError]=useState('')
  const dismiss=close ?? (()=>{})
  const [work,check]=useState(settings?.work ?? false)
  if (!pattern || !settings) return <span>正在读取日历…</span>
  const p=pattern
  const minutes=(value:FormDataEntryValue|null)=>value==='' ? null : Number(value)
  async function save(op:string,args:Data) {
    if (busy) return
    wait(true)
    try {
      await request(op,{...args,revision:settings!.revision})
      dismiss()
    } catch(e) {setError((e as Error).message); wait(false)}
  }
  function update(key:'big'|'small',index:number,patch:Partial<Work>) {
    edit({...p,[key]:p[key].map((d,i)=>i===index?{...d,...patch}:d)})
  }
  function reorder(next:number) {
    const rotate=(a:Work[])=>Array.from({length:7},(_,i)=>a[(i+next-p.weekStart+7)%7])
    edit({...p,weekStart:next,big:rotate(p.big),small:rotate(p.small)})
  }
  return <SheetDialog title="工作日历" close={dismiss} busy={busy}>
    <div className="personal-segments">
      <button aria-pressed={!single} onClick={()=>select(false)}>两周循环</button>
      <button aria-pressed={single} onClick={()=>select(true)}>单日调整</button>
    </div>
    <form onSubmit={e=>{
      e.preventDefault()
      const data=new FormData(e.currentTarget)
      if(single) void save('override',{date,work,available:minutes(data.get('available'))})
      else void save('calendar.set',p)
    }}>
      <fieldset disabled={busy}>
      {single ? <>
        <h3>{date?.replaceAll('-',' / ')}</h3>
        <div className="personal-line">
          <label><input type="checkbox" checked={work} onChange={e=>check(e.target.checked)}/>当日工作</label>
          <label>当日可用分钟<input type="number" name="available" min="0" max="1440" placeholder="未设置"
            defaultValue={settings.available ?? ''}/></label>
        </div>
        <p>只调整这一天。留空表示未设置，填 0 表示当天没有可用时间。</p>
      </> : <>
        <div className="personal-line">
          <label>每周始于<select aria-label="每周始于" value={p.weekStart} onChange={e=>reorder(Number(e.target.value))}>
            {week.map((w,i)=><option key={w} value={i+1}>{w}</option>)}</select></label>
          <label>锚点日期<input type="date" required value={p.anchor} onChange={e=>edit({...p,anchor:e.target.value})}/></label>
          <label>所在周<select aria-label="所在周" value={p.anchorWeek} onChange={e=>edit({...p,anchorWeek:e.target.value as Pattern['anchorWeek']})}>
            <option value="big">大周</option><option value="small">小周</option></select></label>
        </div>
        <p>勾选工作日，按需填写可用分钟。以锚点所在周为起点，每 14 天重复。</p>
        <div className="week-pattern">
          <b>星期</b><b>大周</b><b>小周</b>
          {week.map((_,index)=>{
            const w=week[(index+p.weekStart-1)%7]
            return <div className="pattern-row" key={w}><span>{w}</span>
              {(['big','small'] as const).map(key=>{
                const d=p[key][index], name=(key==='big'?'大周':'小周')+w
                return <div key={key}>
                  <input type="checkbox" aria-label={name+'工作'} checked={d.work} onChange={e=>update(key,index,{work:e.target.checked})}/>
                  <input type="number" aria-label={name+'可用分钟'} min="0" max="1440" value={d.available ?? ''} placeholder="—"
                    onChange={e=>update(key,index,{available:minutes(e.target.value)})}/>
                </div>
              })}</div>
          })}
        </div>
      </>}
      {error && <p role="alert">{error}</p>}
      <div className="form-actions">
        {single && settings.exception && <button type="button" onClick={()=>void save('override',{date,reset:true})}>恢复周期设置</button>}
        <button type="button" onClick={dismiss}>取消</button>
        <button className="primary">{single?'保存当日':'保存周期'}</button>
      </div>
      </fieldset>
    </form>
  </SheetDialog>
}
