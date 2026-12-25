import {useEffect,useState} from 'react'
import type {Data} from './bridge'
import {formatTime,request,SheetDialog} from './Calendar'
import type {Task} from './TaskTree'
import type {Entry} from './useAgenda'
import {Icon} from './Marks'
import './personal.css'
import { toHours,toMinutes,slotDuration } from './TimeField'
export function Hours({row,date,revision,close}:{row:Entry;date:string;revision:number;close():void}) {
  const [hours,set] = useState(toHours(row.min))
  const [duration,record]=useState('')
  const [entryId,correct]=useState('')
  const [busy,wait]=useState(false)
  const [error,fail]=useState('')
  async function write(op:string, args:Data) {
    wait(true)
    try { await request(op,{id:row.id,date,revision,...args});close() }
    catch(e){fail((e as Error).message);wait(false)}
  }
  const reserved=(row.slots??[]).reduce((total,pair)=>total+(slotDuration(pair)??0),0)
  return <SheetDialog title={row.name || row.id} close={close} busy={busy}>
    <div className="hours-meta"><Icon id="calendar" size={14}/>{date.replaceAll('-',' / ')}
      <span>预计 {formatTime(row.min)}</span>{row.locked && <span>已锁定</span>}</div>
    <fieldset className="hours-body" disabled={busy}>
      <form onSubmit={e=>{
        e.preventDefault()
        if(toMinutes(hours)<reserved){fail('已安排 '+formatTime(reserved)+'，请先移除原有时段再减少工时。');return}
        void write('lock',{min:toMinutes(hours)})
      }}>
        <div className="hours-title"><strong>当日投入</strong>{hours!==''&&<small>{formatTime(toMinutes(hours))}</small>}
          {reserved>0?<button type="button" onClick={()=>void write('block.remove',{})}>移除原有时段</button>:
           row.locked&&<button type="button" onClick={()=>void write('unlock',{})}>解除锁定</button>}</div>
        <div className="hours-line">
          <div className="hours-field"><input aria-label="当日投入（小时）" required type="number" step="any" min="0"
            placeholder="未估时" inputMode="decimal" value={hours} onFocus={e=>e.target.select()} onChange={e=>{set(e.target.value);fail('')}}/><span>小时</span></div>
          <button className="primary">保存分配</button>
        </div>
        <p>手动分配后锁定当天工时，其余工时在未锁定的工作日均分。</p>
      </form>
      <form onSubmit={e=>{
        e.preventDefault()
        void write(entryId?'actual.correct':'actual.add',{minutes:toMinutes(duration),entryId:entryId||undefined})
      }}>
        <div className="hours-title"><strong>实际投入</strong>{duration!==''&&<small>{formatTime(toMinutes(duration))}</small>}</div>
        {row.actual?.map(a=><button type="button" key={a.entryId} className="actual-history" onClick={()=>{correct(a.entryId);record(toHours(a.minutes))}}>
          {formatTime(a.minutes)} · 修正</button>)}
        <div className="hours-line">
          <div className="hours-field"><input aria-label="实际投入（小时）" type="number" step="any" min="0" value={duration} placeholder="0" required onChange={e=>record(e.target.value)}/><span>小时</span></div>
          <button className="primary">{entryId?'保存修正':'记录实际投入'}</button>
        </div>
      </form>
    </fieldset>
    {error && <p role="alert">{error}</p>}
  </SheetDialog>
}

export function AddDaily({date,project,revision,close}:{date:string;project:string;revision:number;close():void}) {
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
      void request(min?'lock':'daily.check',{date,id:chosen,revision,...(min?{min:toMinutes(min)}:{checked:false})})
        .then(()=>close()).catch(e=>{fail(e.message);wait(false)})
    }}>
      <label>选择任务<select aria-label="选择任务" value={chosen} onChange={e=>choose(e.target.value)} required>
        <option value="" disabled>计划范围包含当日的任务</option>
        {rows.map(r=><option key={r.id} value={r.id}>{r.name || r.id}</option>)}
      </select></label>
      <label>当日投入（小时）<input type="number" value={min} min="0.01" step="any" required={task?.minutes!=null}
        onChange={e=>set(e.target.value)} placeholder="尚未预计工时可留空"/></label>
      {error && <p role="alert">{error}</p>}
      <div className="form-actions"><button type="button" onClick={close}>取消</button>
        <button className="primary" disabled={busy}>加入清单</button></div>
    </form>
  </SheetDialog>
}
