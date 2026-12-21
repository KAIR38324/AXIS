import { useEffect, useState, type ReactElement } from 'react'
import { call, type Args, type Data } from './bridge'
import { Icon } from './Marks'
import symbol from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'

const rights: Record<string, string> = {
  read: '读取', write: '编辑任务与文档', calendar: '个人日历', structure: '结构与属性',
  baseline: '基线', files: '附件内容', history: '变更历史', maintenance: '数据维护', window: '窗口定位',
}
type Grant = {client: string; projects: string[]; scopes: string[]}
type Project = {id:string; name:string}

function toggle(current: string[], id: string) {
  return current.includes(id) ? current.filter(k => k !== id) : [...current, id]
}

async function request(op: string, args: Args = {}): Promise<Data> {
  const response = await call(op, args)
  if (response.code) throw new Error(String(response.message ?? response.code))
  return response
}

export function Access(): ReactElement {
  const [clients, list] = useState<Grant[]>([])
  const [projects, catalog] = useState<Project[]>([])
  const [chosen, choose] = useState<string[]>([])
  const [scopes, select] = useState(['read'])
  const [name, rename] = useState('')
  const [config, show] = useState('')
  const [editing, edit] = useState(false)
  const [error, report] = useState('')
  const [busy, lock] = useState(false)
  async function refresh() {
    list((await request('access.clients')).clients as Grant[])
  }
  async function run(action: () => Promise<void>) {
    lock(true)
    report('')
    try { await action() }
    catch (e) { report(e instanceof Error ? e.message : '无法连接本机服务') }
    finally { lock(false) }
  }
  useEffect(() => { void run(refresh) }, [])
  function start() {
    show('')
    rename('')
    select(['read'])
    choose([])
    void run(async () => {
      catalog((await request('tree.list', {catalog:true})).projects as Project[])
      edit(true)
    })
  }
  function grant() {
    void run(async () => {
      const result = await request('access.grant', {client:name.trim(), projects:chosen, scopes})
      show(JSON.stringify({command:result.command,args:['--mcp'],env:{
        AXIS_CHANNEL:result.channel, AXIS_TOKEN:result.token,
      }}, null, 2))
      edit(false)
      await refresh()
    })
  }
  const renewing = clients.some(c => c.client === name.trim())
  return <section className="pref-group access">
    <div className="pref-row"><strong>本机 MCP</strong>
      {!editing && !config && <button className="primary" disabled={busy} onClick={start}><Icon id="add" size={15}/>连接助手</button>}</div>
    <p>只允许已授权的本机助手连接。退出 AXIS 后停止服务。</p>
    {!clients.length && !editing && !config && !busy && !error && <div className="access-empty">
      <div aria-hidden="true"><img src={symbol} width={34} height={34} alt=""/><i/><Icon id="lock" size={18}/><i/><Icon id="people" size={30}/></div>
      <strong>尚未连接助手</strong>
      <p>选择允许访问的项目和操作，再将生成的配置粘贴到助手的 MCP 设置中。</p>
      <small>你可以随时撤销授权。</small>
    </div>}
    {clients.map(c => <div className="pref-row grant" key={c.client}>
      <div><strong>{c.client}</strong><small>{c.projects.includes('*')?'全部项目':c.projects.length+' 个项目'} · {c.scopes.map(k=>rights[k]).join('、')}</small></div>
      <button aria-label={'撤销 '+c.client} disabled={busy} onClick={()=>void run(async()=>{
        await request('access.revoke',{client:c.client})
        show('')
        await refresh()
      })}>撤销</button>
    </div>)}
    {editing && <fieldset disabled={busy}>
      <input aria-label="客户端名称" placeholder="客户端名称" value={name} maxLength={60} onChange={e=>rename(e.target.value)}/>
      <strong>项目范围</strong>
      <div className="choices">
        <label><input type="checkbox" checked={chosen.includes('*')} onChange={e=>choose(e.target.checked?['*']:[])}/>全部及今后新建的项目</label>
        {projects.map(p=><label key={p.id}><input type="checkbox" aria-label={'项目 '+p.name}
          disabled={chosen.includes('*')} checked={chosen.includes('*')||chosen.includes(p.id)}
          onChange={()=>choose(toggle(chosen,p.id))}/>{p.name}</label>)}
      </div>
      <strong>允许操作</strong>
      <div className="choices permissions">{Object.entries(rights).map(([key,label])=>
        <label key={key}><input type="checkbox" disabled={key==='read'} checked={scopes.includes(key)}
          onChange={()=>select(toggle(scopes,key))}/>{label}</label>)}</div>
      {renewing && <p>重新授权会立即停用同名客户端的旧配置。</p>}
      <div className="pref-actions"><button onClick={()=>edit(false)}>取消</button>
        <button className="primary" disabled={!chosen.length||!name.trim()} onClick={grant}>{renewing?'替换旧配置':'生成配置'}</button></div>
    </fieldset>}
    {config && <>
      <p>配置包含私密凭据，仅显示本次。请复制到可信客户端的本地 MCP 设置中。</p>
      <textarea rows={7} readOnly aria-label="MCP 配置" onFocus={e=>e.target.select()} value={config}/>
      <button onClick={()=>show('')}>已保存，隐藏配置</button>
    </>}
    {error && <p role="alert">{error}</p>}
  </section>
}
