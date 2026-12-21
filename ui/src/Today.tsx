import {useEffect,useState} from 'react'
import type {Data} from './bridge'
import {formatTime,request,SheetDialog} from './Calendar'
import type {Task} from './TaskTree'
import type {Entry} from './useAgenda'
import {Icon} from './Marks'
import './personal.css'
type Slot=[string,string]
export function Hours({row,date,revision,close}:{row:Entry;date:string;revision:number;close():void}) {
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
