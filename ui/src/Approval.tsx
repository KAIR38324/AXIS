import { useEffect, useRef, useState, type ReactElement } from 'react'
import { createPortal } from 'react-dom'
import { call, subscribe } from './bridge'
import { Comparison, type Preview } from './Preferences'

const titles = {
  purge:'永久删除', 'history.clear':'清空历史', 'field.convert':'转换字段类型', restore_backup:'恢复工作区',
}
type Request = {
  ticket:string; operation:keyof typeof titles; client:string; expiresAt:string; revision:number
  count:number; history:number; assets:number; irreversible:string; rows?:{id:string;name?:string}[]
  path:string; preview:Preview; impact?:{name:string; type:string; affected:string[]; invalid:string[]}
}
const messages: Record<string,string> = {
  FORBIDDEN:'授权已撤销。', EXPIRED:'申请已过期。', CONFLICT:'工作区已变化，请让助手重新申请。',
  UNSAVED:'请先保存正在编辑的内容。', TIMER_ACTIVE:'请先处理正在运行的计时。',
}

export function Approval(): ReactElement | null {
  const [requests, update] = useState<Request[]>([])
  const [active, show] = useState<Request>()
  const [busy, lock] = useState(false)
  const [error, report] = useState('')
  const dialog = useRef<HTMLDialogElement>(null)
  async function refresh() {
    const result = await call('access.pending', {})
    update((result.items ?? []) as Request[])
  }
  useEffect(() => {
    const read = () => { void refresh().catch(()=>{}) }
    const stop = subscribe(event => {
      if (['approvals','restore','move'].includes(event.opId)) read()
    })
    read()
    return stop
  }, [])
  useEffect(() => {
    if (active) dialog.current?.showModal()
  }, [active])
  useEffect(() => {
    if (!requests.length) return
    const timer = window.setInterval(() => { void refresh().catch(()=>{}) },30000)
    return () => clearInterval(timer)
  },[requests.length])
  async function decide(allow:boolean) {
    if (busy || !active) return
    lock(true)
    try {
      const op = !allow ? 'reject' : active.operation==='restore_backup'?'restore':'approve'
      const result = await call('access.'+op, {ticket:active.ticket})
      if (result.code && result.code!=='REJECTED') {
        report(messages[String(result.code)] ?? String(result.message ?? '操作未完成，请重新核对。'))
      } else show(undefined)
      await refresh()
    } catch { report('暂时无法读取结果，请回到工作区核对。') }
    finally { lock(false) }
  }
  if (!requests.length && !active) return null
  return <>
    {!!requests.length && <button className="axis-pending" aria-label={'待确认 '+requests.length}
      onClick={()=>{report('');show(requests[0])}}>待确认 {requests.length}</button>}
    {active && createPortal(<dialog ref={dialog} className="axis-settings" aria-labelledby="approval-title"
      onCancel={event=>{event.preventDefault();if(!busy)show(undefined)}}>
      <div className="pref-head">
        <h2 id="approval-title">{titles[active.operation]}</h2>
        <button disabled={busy} aria-label="稍后处理" onClick={()=>show(undefined)}>×</button>
      </div>
      <div className="pref-body">
        <strong>{active.client}</strong> · 修订 {active.revision}
        <p>申请有效至 {new Date(active.expiresAt).toLocaleTimeString('zh-CN')}。工作区内容改变后需重新申请。</p>
        {active.operation==='restore_backup' ? <Comparison path={active.path} preview={active.preview}/> :
          active.impact ? <>
            <strong>{active.impact.name} → {active.impact.type}</strong>
            <p>影响 {active.impact.affected.length} 项，无法转换 {active.impact.invalid.length} 项。</p>
            <p>{active.impact.affected.join('、')}</p>
          </> : <>
            <strong>{active.rows?'将删除 '+active.count+' 个条目，清除 '+active.history+' 条相关历史':'历史记录将从 '+active.count+' 条变为 0 条'}</strong>
            <p>同时移除 {active.assets} 份无引用的托管附件。</p>
            {active.rows?.map(row=><p key={row.id}>{row.name || row.id} → 永久删除</p>)}
            <p className="danger">{active.irreversible}</p>
          </>}
        {error && <p role="alert">{error}</p>}
      </div>
      <div className="pref-foot">
        <button disabled={busy} onClick={()=>void decide(false)}>拒绝</button>
        <button className="destructive" disabled={busy||!!error||!!active.impact?.invalid.length}
          onClick={()=>void decide(true)}>确认{titles[active.operation]}</button>
      </div>
    </dialog>, document.body)}
  </>
}
