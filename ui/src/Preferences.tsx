import { useEffect, useRef, useState, type ReactElement } from 'react'
import { listen } from '@tauri-apps/api/event'
import { call, type Args, type Data } from './bridge'
import { BaselineStyles } from './Baselines'
import { Access } from './Access'
import { Icon } from './Marks'
import symbol from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import './preferences.css'

type Settings = { root: string; days: number; login: boolean; loginAvailable: boolean; version: string }
type Package = { path: string; kind: string; createdAt: string }
type Counts = Record<string, number>
type Link = { id: string; path: string }
type Revision = { revision: number; counts: Counts }
export type Preview = {
  manifest: Revision & Package & { format: number; schema: number; external: Link[]; externalNote: string }
  current: Revision; token: string; impact: string; missing: Link[]; managed: number
  requiredBytes: number; retainedBytes: number
}
type Action = { to: string } | { path: string; preview: Preview }

async function request<T = Data>(op: string, args: Args = {}) {
  const value = await call(op, args)
  if (value.code) throw new Error(String(value.message ?? '无法完成操作，请重试。'))
  return value as T
}

const kinds: Record<string, string> = {
  project: '项目', task: '任务', stage: '阶段', file: '附件', page: '页面', document: '文档', milestone: '里程碑',
}
const size = (n: number) => Math.ceil(n / 1024 / 1024).toLocaleString() + ' MiB'
const stamp = (b: Package) => (b.kind === 'manual' ? '手动' : '自动') + ' · ' + new Date(b.createdAt).toLocaleString('zh-CN')

export function Comparison({ path, preview }: { path: string; preview: Preview }) {
  const { manifest: backup, current, missing } = preview
  const keys = new Set([...Object.keys(current.counts), ...Object.keys(backup.counts)])
  return <>
    <strong>{stamp(backup)}</strong>
    <p>{path}</p>
    <p>备份格式 {backup.format} · 数据版本 {backup.schema}</p>
    <table>
      <thead><tr><th>对象</th><th>当前 · 修订 {current.revision}</th><th>备份 · 修订 {backup.revision}</th></tr></thead>
      <tbody>{[...keys].map(k => <tr key={k}><th>{kinds[k] ?? k}</th><td>{current.counts[k] ?? 0}</td><td>{backup.counts[k] ?? 0}</td></tr>)}</tbody>
    </table>
    <strong>托管附件 {preview.managed} · 外链 {backup.external.length} · 失效 {missing.length}</strong>
    <p>{backup.externalNote}。失效的外链可在恢复后重新定位。</p>
    {missing.map(item => <p className="danger" key={item.id}>{item.id} · {item.path}</p>)}
    {backup.external.length > 0 && <details><summary>查看外链路径</summary>
      {backup.external.map((item, i) => <p key={i}>{item.id} · {item.path}</p>)}
    </details>}
    <p>预计额外需要 {size(preview.requiredBytes)}，原库及托管附件约 {size(preview.retainedBytes)}。</p>
    <p className="danger">{preview.impact}此操作无法通过普通撤销回退。</p>
  </>
}

const tabs = [
  {id:'general', label:'常规', icon:'sliders'},
  {id:'data', label:'数据与备份', icon:'archive'},
  {id:'assistant', label:'助手连接', icon:'people'},
] as const

export function Preferences(): ReactElement {
  const [section, selectSection] = useState(0)
  const dialog = useRef<HTMLDialogElement>(null)
  const body = useRef<HTMLDivElement>(null)
  const [settings, setSettings] = useState<Settings>()
  const [packages, setPackages] = useState<Package[]>([])
  const [days, setDays] = useState('')
  const [action, setAction] = useState<Action>()
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')

  useEffect(() => {
    const off = listen<boolean>('axis-login', e => setSettings(old => old && { ...old, login: e.payload }))
    return () => { void off.then(stop => stop()) }
  }, [])
  useEffect(() => {
    if (dialog.current?.open) {
      body.current?.scrollTo(0, 0)
      body.current?.focus()
    }
  }, [action])

  async function run(work: () => Promise<void>) {
    if (busy) return
    setBusy(true)
    setError('')
    setNotice('')
    try { await work() }
    catch (e) { setError(e instanceof Error ? e.message : '无法连接本地工作区，请重试。') }
    finally { setBusy(false) }
  }

  async function load() {
    const config = await request<Settings>('settings')
    setSettings(config)
    setDays(String(config.days))
    setPackages([])
    const list = await request<{ items: Package[] }>('backup.list')
    setPackages(list.items)
  }

  function open() {
    selectSection(0)
    dialog.current?.showModal()
    void run(load)
  }

  function cancel() {
    if (busy) return
    if (action && 'preview' in action) {
      void run(async () => {
        setAction(undefined)
        await request('restore.cancel', { token: action.preview.token })
      })
    } else if (action) setAction(undefined)
    else {
      dialog.current?.close()
      setSettings(undefined)
    }
  }

  async function preview(path: string) {
    setAction({ path, preview: await request<Preview>('restore.preview', { path }) })
  }

  async function backup(directory?: string) {
    const result = await request('backup', { kind: 'manual', directory })
    setNotice('备份已核验，请完整保留整个目录。' + result.path)
    setPackages((await request<{ items: Package[] }>('backup.list')).items)
  }

  function choose(kind: 'backup' | 'restore' | 'move') {
    void run(async () => {
      const { path } = await request<{ path: string | null }>('folder.pick')
      if (!path) return
      if (kind === 'backup') await backup(path)
      if (kind === 'restore') await preview(path)
      if (kind === 'move') setAction({ to: path })
    })
  }

  function confirm() {
    if (!action) return
    void run(async () => {
      try {
        if ('preview' in action) {
          const result = await request('restore.confirm', { path: action.path, token: action.preview.token })
          setNotice('工作区已恢复。回退备份位于 ' + result.rollback)
        } else {
          const result = await request('storage.move', { to: action.to })
          setNotice('已迁移到 ' + result.root + '。原目录已保留。')
        }
        await load()
      } finally { setAction(undefined) }
    })
  }

  function switchTab(index: number) {
    if (busy) return
    selectSection(index)
    body.current?.scrollTo(0,0)
    setNotice('')
  }
  function panel(index: number) {
    const id = tabs[index].id
    return {id:'prefs-'+id, role:'tabpanel', 'aria-labelledby':'prefs-tab-'+id, hidden:section!==index, className:'pref-panel'}
  }
  const moving = action && 'to' in action
  return <>
    <button className="axis-settings-open" onClick={open} aria-haspopup="dialog">设置</button>
    <dialog ref={dialog} className="axis-settings" aria-labelledby="settings-title"
      onCancel={e => { e.preventDefault(); cancel() }}>
      <div className="pref-head">
        <h2 id="settings-title"><Icon id={action ? 'history' : 'settings'} size={21}/>{moving ? '迁移工作区' : action ? '恢复预览' : '本地设置'}</h2>
        <button disabled={busy} aria-label={action ? '取消操作' : '关闭设置'} onClick={cancel}>
          <Icon id="close" size={18}/>
        </button>
      </div>
      {!action && <div role="tablist" aria-label="设置分类" className="pref-tabs">
        {tabs.map(({id,label,icon},i)=><button key={id} id={'prefs-tab-'+id} role="tab"
          aria-controls={'prefs-'+id} aria-selected={section===i} tabIndex={section===i?0:-1}
          disabled={busy} onClick={()=>switchTab(i)} onKeyDown={e=>{
            const next = { ArrowRight:(i+1)%tabs.length, ArrowLeft:(i+tabs.length-1)%tabs.length,
              Home:0, End:tabs.length-1 }[e.key]
            if(next==null)return
            e.preventDefault()
            switchTab(next)
            dialog.current?.querySelectorAll<HTMLButtonElement>('[role=tab]')[next]?.focus()
          }}><Icon id={icon} size={16}/>{label}</button>)}
      </div>}
      <div ref={body} className="pref-body" tabIndex={-1} aria-busy={busy}>
        {action ? ('preview' in action ? <Comparison {...action}/> : <>
          <strong>从当前目录</strong><p>{settings?.root}</p>
          <strong>迁移至空目录</strong><p>{action.to}</p>
          <p>将复制现用数据、托管附件、备份和保留设置。外链仍指向原文件。</p>
          <p>校验通过后才会切换。原数据和历史目录会留在原位置，继续占用磁盘空间。</p>
        </>) : settings && <fieldset disabled={busy}>
          <section {...panel(1)}>
          <div className="pref-group">
            <div className="pref-row"><strong>数据目录</strong><button onClick={() => choose('move')}>迁移到空目录</button></div>
            <p className="pref-path" title={settings.root}><Icon id="archive" size={16}/><span>{settings.root}</span></p>
          </div>
          <div className="pref-group">
            <div className="pref-row">
              <strong>每日自动备份</strong>
              <form onSubmit={e => {
                e.preventDefault()
                void run(async () => {
                  const result = await request<{ days: number }>('backup.settings', { days: Number(days) })
                  setSettings({ ...settings, days: result.days })
                  setNotice('自动备份将保留最近 ' + result.days + ' 天。')
                })
              }}>
                <label>保留 <input type="number" min="1" max="4294967295" required value={days}
                  onChange={e => { setDays(e.target.value); setError('') }}/> 天</label>
                <button disabled={String(settings.days) === days}>保存</button>
              </form>
            </div>
            <p>只清理过期的自动备份。手动备份始终保留，外链仅保存路径。</p>
            <div className="pref-actions">
              <button className="primary" onClick={() => run(() => backup())}><Icon id="download" size={15}/>立即备份</button>
              <button onClick={() => choose('backup')}>备份到其他目录</button>
            </div>
          </div>
          <div className="pref-group">
            <div className="pref-row"><strong>恢复工作区</strong>
              <button onClick={() => choose('restore')}>选择备份目录</button></div>
            <p>先校验完整备份并预览差异，确认后才会覆盖当前工作区。</p>
            {packages.length > 0 && <details>
              <summary>本地备份 · {packages.length} 份</summary>
              {packages.map(item => <div key={item.path} className="pref-row">
                <span title={item.path}>{stamp(item)}</span>
                <button onClick={() => run(() => preview(item.path))}>预览</button>
              </div>)}
            </details>}
          </div>
          </section>
          <section {...panel(0)}>
          <div className="pref-group">
            <strong>基线样式</strong>
            <p>首次排期自动保存为原始基线。改期后，灰色部分标出原计划。</p>
            <BaselineStyles preview />
          </div>
          <div className="pref-group">
            <div className="pref-row">
              <strong id="login-label">登录 Windows 时启动</strong>
              <button className="pref-switch" role="switch" aria-checked={settings.login} aria-labelledby="login-label"
                disabled={!settings.loginAvailable} onClick={() => run(async () => {
                  const result = await request<{ login: boolean }>('login', { enabled: !settings.login })
                  setSettings({ ...settings, login: result.login })
                })}/>
            </div>
            <p>{settings.loginAvailable ? '启动后在系统托盘运行。' : '临时运行版本不支持登录启动。'}</p>
          </div>
          <div className="pref-group">
            <div className="pref-row version"><div className="pref-brand"><img src={symbol} alt="" width={31} height={31}/><strong>AXIS</strong><span>v{settings.version}</span></div>
              <button onClick={() => run(async () => setNotice(String((await request('update.check')).message)))}>检查更新</button>
            </div>
          </div>
          <div className="pref-group pref-row">
            <p>关闭窗口后，AXIS 会留在系统托盘。</p>
            <button className="pref-exit" onClick={() => run(async () => {
              const response = await request('app.exit')
              if (response.requested !== true) throw new Error('暂时无法退出，请稍后重试。')
            })}>完全退出</button>
          </div>
          </section>
          <section {...panel(2)}><Access key={settings.root}/></section>
      </fieldset>}
      </div>
      {(busy || notice || error) && <div className="pref-result">
        <span role="status">{busy ? '正在处理…' : notice}</span>
        {error && <div role="alert">{error} <button onClick={() => run(load)}>重新读取设置</button></div>}
      </div>}
      {action && <div className="pref-foot">
        <button disabled={busy} onClick={cancel}>取消</button>
        <button className={moving ? 'primary' : 'destructive'} disabled={busy} onClick={confirm}>
          {moving ? '确认迁移' : '确认覆盖并恢复'}
        </button>
      </div>}
    </dialog>
  </>
}
