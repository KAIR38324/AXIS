import { useEffect, useState, type FormEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { call, subscribe, type Data } from './bridge'
import symbol from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-symbol.svg'
import wordmark from '../../docs/superpowers/specs/assets/axis-ui-v1/axis-wordmark.svg'
import './main.css'
import { Preferences } from './Preferences'

function checked(data: Data) {
  if (data.code) throw new Error(String(data.message ?? '无法访问此项目'))
  return data
}

function Projects() {
  const [projects, setProjects] = useState<Data[]>([])
  const [revision, setRevision] = useState<number>()
  const [name, setName] = useState('')
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [reload, setReload] = useState(0)

  useEffect(() => {
    let version = 0
    async function refresh() {
      const current = ++version
      try {
        const view = checked(await call('view.read', { kind: 'table' }))
        const rows = await Promise.all((view.projects as string[]).map(id => call('get', { id }).then(checked)))
        if (version === current) {
          setProjects(rows)
          setRevision(view.revision as number)
        }
      } catch {
        if (version === current) setError('无法读取本地项目，请重新加载。')
      }
    }
    const unsubscribe = subscribe(refresh)
    void refresh()
    return () => { ++version; unsubscribe() }
  }, [reload])

  const dirty = name.trim().length > 0
  useEffect(() => {
    // New projects require explicit submission. Only send the draft flag to the host.
    void call('ui.draft', { dirty }).then(checked).catch(() => {
      setError('无法同步输入状态，请先处理项目名称再退出。')
    })
  }, [dirty])

  async function create(event: FormEvent) {
    event.preventDefault()
    if (!name.trim() || saving || revision === undefined) return
    setSaving(true)
    setError('')
    try {
      checked(await call('project.create', { name: name.trim(), revision }))
      setName('')
    } catch (e) {
      setError(e instanceof Error ? e.message : '未能保存，项目名称已保留。')
    } finally {
      setSaving(false)
    }
  }

  return <main data-axis-ready="">
    <header>
      <img src={symbol} width="35" height="35" alt="" />
      <img src={wordmark} width="61" height="19" alt="AXIS" />
      <span>本地工作区</span>
      <Preferences />
    </header>
    <section>
      <h1>我的项目</h1>
      <form onSubmit={create}>
        <input data-axis-draft="" aria-label="项目名称" placeholder="输入项目名称" value={name} disabled={saving}
               onChange={e => setName(e.target.value)} />
        <button disabled={!name.trim() || saving || revision === undefined}>{saving ? '保存中…' : '新建项目'}</button>
      </form>
      {error && <p role="alert">{error} <button onClick={() => { setError(''); setReload(n => n + 1) }}>重新加载</button></p>}
      {revision === undefined ? !error && <p>正在读取本地项目…</p>
        : projects.length === 0 ? <p>还没有项目，输入名称创建第一个项目。</p>
        : <ul>{projects.map(row => <li key={String(row.id)}>{String(row.name)}</li>)}</ul>}
    </section>
  </main>
}

createRoot(document.getElementById('root')!).render(<Projects />)
