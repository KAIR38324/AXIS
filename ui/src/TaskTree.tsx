import type { CSSProperties } from 'react'
import type { Data } from './bridge'
import {Mark} from './Marks'

export type Project = { id: string; name: string; icon: string;priority?:string;projects?:string[] }
export type Scope = { projects: string[]; sets: string[] }
export type Task = Data & {
  id: string; name: string; project: string; kind: string; parent?: string; depth?: number
  phase?: number; paint?: CSSProperties; baseline?: { start?: string; end?: string }
  progress?: number; start?: string; end?: string; owner?: string; delta?: number; actualDelta?: number
  dependencies?: string[]
  predecessors?: {id:string;name:string}[]
  successors?: {id:string;name:string}[]
  summary?: { range?: [string, string]; progress: number | null; hasTaskChildren?: boolean; hasChildren?: boolean }
}
export type Lane = Task & {
  workCount?: number
  level: number; count: number; expanded: boolean; nodes: Map<string, Task[]>
}
export const isWorkItem = (row: Task) => row.kind === 'task' || row.kind === 'milestone'

export const progress = (row: Task) => row.summary?.progress ?? row.progress ?? 0

// Stages organize the matches but should not leave empty groups behind.
export function unfinishedRows(rows:Task[]) {
  const work = rows.filter(r=>r.kind==='task' ? !r.completed && progress(r)<100 :
    r.kind==='milestone' && !r.actualEnd)
  const byId = new Map(rows.map(r=>[r.id,r]))
  const keep = new Set<string>()
  for(const task of work) {
    let row:Task|undefined=task
    while(row && !keep.has(row.id)) {
      keep.add(row.id)
      row=row.parent?byId.get(row.parent):undefined
    }
  }
  return rows.filter(r=>keep.has(r.id))
}
export const delta = (row: Task) => row.delta
export const defaultOpen = (row: Task) => row.kind !== 'task' || (row.depth ?? 1) < 3

// F2 supplies depth-first order. All hidden descendants share their nearest
// visible ancestor, so a collapsed subtree costs one pass even at great depth.
export function visibleRows(view: Data, open: Set<string>, displayParents?:Map<string,string>, order?:Project[]): Lane[] {
  const rows = view.rows as Task[]
  const groups = view.partitions as Task[] ?? []
  const buckets = new Map<string, Task[]>()
  if(displayParents)for(const project of order??[])buckets.set(project.id,[])
  for (const group of groups) buckets.set(group.id, [group])
  const flat: Task[] = []
  for (const row of rows) (buckets.get(row.project) ?? flat).push(row)
  const lanes: Lane[] = []
  // Rows are in tree order. Count the work in each subtree before folding.
  // Direct child counts still control whether a disclosure button is needed.
  const totals = new Map<string,number>()
  for (let i=rows.length-1; i>=0; i--) {
    const row=rows[i]
    const parent=displayParents?.get(row.id) ?? row.parent ?? row.project
    totals.set(parent,(totals.get(parent) ?? 0)+(totals.get(row.id) ?? 0)+Number(isWorkItem(row)))
  }
  const owners = new Map<string, Lane>()
  function append(row: Task) {
    // Milestone-only views omit task and stage parents.
    const parentId = displayParents?.get(row.id) ?? (row.parent && owners.has(row.parent) ? row.parent : row.project)
    const parent = owners.get(parentId)
    if (parent) {
      if (parent.id === parentId) parent.count++
      if (!parent.expanded) {
        owners.set(row.id, parent)
        if (row.kind === 'milestone') {
          const day = row.end ?? '未排期'
          if (!parent.nodes.has(day)) parent.nodes.set(day, [])
          parent.nodes.get(day)!.push(row)
        }
        return
      }
    }
    const lane = { ...row, workCount:totals.get(row.id), level: parent && parent.kind !== 'project' ? parent.level + 1 : 0,
      count: 0, expanded: open.has(row.id), nodes: new Map<string, Task[]>() }
    owners.set(row.id, lane)
    lanes.push(lane)
  }
  for (const bucket of buckets.values()) bucket.forEach(append)
  flat.forEach(append)
  return lanes
}

export function ProjectPicker({ projects, sets, scope, apply }: {
  projects: Project[]; sets: Project[]; scope?: Scope; apply(scope?: Scope): void
}) {
  return <form className="axis-menu project-picker" onSubmit={event => {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    const projects = data.getAll('projects').map(String)
    const sets = data.getAll('sets').map(String)
    apply(data.has('all') || !(sets.length || projects.length) ? undefined : { projects, sets })
  }}>
    <label><input type="checkbox" name="all" defaultChecked={!scope}
      onChange={event => {
        if (event.target.checked) for (const item of event.target.form!.querySelectorAll<HTMLInputElement>('input:not([name=all])')) item.checked = false
      }} />全选项目</label>
    {(['sets', 'projects'] as const).map(key => <fieldset key={key}>
      <legend>{key === 'sets' ? '项目集' : '项目'}</legend>
      {(key === 'sets' ? sets : projects).map(p => <label key={p.id}>
        <input type="checkbox" name={key} value={p.id} defaultChecked={scope?.[key].includes(p.id)}
          onChange={event => { event.target.form!.querySelector<HTMLInputElement>('[name=all]')!.checked = false }} />
          {key==='projects'&&<Mark id={p.icon} size={18}/>}{p.name || p.id}
      </label>)}
    </fieldset>)}
    <button type="submit">应用组合</button>
  </form>
}
