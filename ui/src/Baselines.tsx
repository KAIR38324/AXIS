import { createContext, useContext, useEffect, useState, type FormEvent, type ReactElement } from 'react'
import { call, subscribe } from './bridge'
import { Icon } from './Marks'
import type { Task } from './TaskTree'

const styles = { dash: '虚线框', solid: '实线框', line: '下方灰条' }
type Style = keyof typeof styles
type Version = { base: string; original: boolean; name: string }
export type Catalog = Record<string, Version[]>
export type Choices = Record<string, string>

export function useComparison() {
  const [style, setStyle] = useState<Style>(() => {
    try {
      const saved = localStorage.getItem('axis-baseline-style')
      if (saved === 'line' || saved === 'solid') return saved
    } catch { /* session only */ }
    return 'dash'
  })
  const [hidden, hide] = useState(false)
  const [bases, setBases] = useState<Choices>({})
  const [lastWrite, setLastWrite] = useState(0)
  useEffect(() => subscribe(event => {
    if (event.opId === 'restore' || event.opId === 'move') {
      setBases({})
      setLastWrite(0)
    }
  }), [])
  function change(next: Style) {
    setStyle(next)
    try { localStorage.setItem('axis-baseline-style', next) } catch { /* session only */ }
  }
  function compare(project: string, base?: string) {
    setBases(prev => {
      const next = { ...prev }
      if (base) next[project] = base
      else delete next[project]
      return next
    })
    hide(false)
  }
  return { style, hidden, change, hide, bases, compare, lastWrite, setLastWrite }
}

export const Appearance = createContext<ReturnType<typeof useComparison> | null>(null)
export const useAppearance = () => useContext(Appearance)!

export function BaselineStyles({preview=false}:{preview?:boolean}) {
  const { style, change } = useAppearance()
  return <div className="base-styles" role="group" aria-label="基线样式">
    {(Object.keys(styles) as Style[]).map(key => <button key={key} type="button"
      aria-pressed={key === style} onClick={() => change(key)}>
      {preview && <span className={'pref-sample '+key} aria-hidden="true"><i/><b/></span>}
      {styles[key]}</button>)}
  </div>
}

export function BaselineLegend({ label }: { label: string }) {
  const { style, hidden } = useAppearance()
  return <>
    <span className="plan-key"><i />当前计划</span>
    {!hidden && <span className="base-key"><svg className={'plan-base ' + style}
      data-testid="legend-base" aria-hidden="true"><rect x=".5" y=".5" rx="3" /></svg>{label}</span>}
  </>
}

type Props = {
  project: string; groups?: Task[]; rows?: Task[]; versions?: Catalog; revision?: number
  selected?: string
}

export function Baselines({ project, groups = [], rows = [], versions = {}, revision, selected }: Props): ReactElement {
  const [target, setTarget] = useState(rows.find(r => r.id === selected)?.project)
  const id = groups.find(g => g.id === target)?.id ?? groups[0]?.id ?? project
  const options = versions[id] ?? []
  const { hidden, bases, compare, hide, lastWrite, setLastWrite } = useAppearance()
  const refreshing = revision == null || revision < lastWrite
  const base = bases[id]
  const original = options.find(v => v.original)
  const missing = rows.filter(r => r.project === id && !r.baseline &&
    (r.kind === 'task' || r.kind === 'milestone') && (r.end || r.summary?.range?.[1]))
  const [action, setAction] = useState('')
  const [confirmedRevision, setRevision] = useState<number>()
  function begin(next: string) {
    setRevision(revision)
    setAction(next)
  }
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [name, setName] = useState('')
  const supplement = action === 'supplement'
  const snapshot = action === 'snapshot'
  const title = supplement ? '补录单项' : snapshot ? '冻结当前快照' : '冻结原始基线'
  async function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()
    if (busy || confirmedRevision == null) return
    setBusy(true)
    setError('')
    try {
      const result = await call(action, supplement ?
        { revision: confirmedRevision, base: original?.base, id: new FormData(e.currentTarget).get('item') } :
        { revision: confirmedRevision, project: id, name: snapshot ? name.trim() : '原始基线' })
      if (result.code) throw new Error(String(result.message ?? '保存失败'))
      // The write acknowledgment can arrive before the updated project catalog.
      setLastWrite(Number(result.revision))
      setAction('')
      setName('')
    } catch (err) {
      setError(err instanceof Error ? err.message : '保存失败，请重试。')
    } finally {
      setBusy(false)
    }
  }

  return <div className="axis-menu base-menu">
    <h3>对比基线</h3>
    {!!groups.length && <select aria-label="对比项目" value={id} disabled={!!action}
      onChange={e => setTarget(e.target.value)}>
      {groups.map(g => <option key={g.id} value={g.id}>{g.name}</option>)}
    </select>}
    {action ? <form onSubmit={save}>
      <h3>{title}</h3>
      {supplement ? <select aria-label="补录对象" name="item" defaultValue={selected} required>
        {missing.map(r => <option key={r.id} value={r.id}>{r.name} · {r.summary?.range?.[1] ?? r.end}</option>)}
      </select> : snapshot && <input placeholder="快照名称" aria-label="快照名称" autoFocus value={name}
        onChange={e => setName(e.target.value)} required />}
      <p>{supplement ? '只补录所选对象的当前日期，保留旧快照。' :
        snapshot ? '保存已排期任务和节点的当前日期，保留原始基线。' :
        '将项目当前排期记为原始基线，保存后不可覆盖。'}</p>
      {error && <p role="alert">{error} 请取消后重新核对。</p>}
      <div className="form-actions">
        <button type="button" disabled={busy} onClick={() => { setAction(''); setError('') }}>取消</button>
        <button className="primary" disabled={busy || (snapshot && !name.trim()) || (supplement && !missing.length)}>
          {supplement ? '确认补录' : '确认冻结'}
        </button>
      </div>
    </form> : <>
      <p>首次排期自动保存为原始基线。</p>
      {original && <button aria-pressed={!hidden && !base} onClick={() => compare(id)}>
        <Icon id="lock" size={15} />原始基线{!hidden && !base && <Icon id="check" />}</button>}
      {options.filter(v => !v.original).map(v =>
        <button key={v.base} title={v.name} aria-pressed={!hidden && base === v.base} onClick={() => compare(id, v.base)}>
          <Icon id="layers" size={15} /><em>{v.name}</em>{!hidden && base === v.base && <Icon id="check" />}
        </button>)}
      <button aria-pressed={hidden} onClick={() => hide(!hidden)}>
        <Icon id="eye" size={15} />隐藏基线{hidden && <Icon id="check" />}
      </button>
      <hr />
      <h3>基线样式</h3>
      <BaselineStyles />
      <hr />
      {refreshing && <p role="status">正在更新基线…</p>}
      {!original && !refreshing && <button onClick={() => begin('freeze')}><Icon id="lock" size={15} />冻结原始基线</button>}
      {original && !base && missing.length > 0 &&
        <button disabled={refreshing} onClick={() => begin('supplement')}><Icon id="add" size={15} />补录单项</button>}
      <button disabled={refreshing} onClick={() => begin('snapshot')}><Icon id="add" size={15} />冻结当前快照</button>
    </>}
  </div>
}
