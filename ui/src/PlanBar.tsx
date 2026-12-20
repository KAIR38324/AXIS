import type { CSSProperties, ReactElement } from 'react'
import type { Data } from './bridge'
import { serial } from './axis'
import { Icon } from './Marks'
import type { Grid } from './Timeline'
import { progress, type Lane, type Task } from './TaskTree'
import { useAppearance } from './Baselines'

export function Deviation({ days }: { days?: number }): ReactElement {
  if (!days) return <>{days == null ? '—' : '0'}</>
  return <span className={days > 0 ? 'late' : 'early'}>{days > 0 ? '+' : '−'}{Math.abs(days)} 天</span>
}

// Assign stage colors before filtering or folding, in project tree order.
export function colorStages(rows: Task[]) {
  const phases = new Map<string, number>()
  const next = new Map<string, number>()
  for (const row of rows) {
    let phase = phases.get(row.parent ?? '') ?? 0
    if (row.kind === 'stage') {
      phase = next.get(row.project) ?? 0
      next.set(row.project, phase + 1)
    }
    phases.set(row.id, phase)
    row.phase = phase % 3
    row.paint = manualStyle(row.color)
  }
}

function manualStyle(color: unknown): CSSProperties | undefined {
  if (typeof color !== 'string' || !CSS.supports('color', color)) return
  // Normalize CSS named colors and short hex before choosing a contrasting label.
  const ctx = document.createElement('canvas').getContext('2d')!
  ctx.fillStyle = color
  const [r, g, b] = ctx.fillStyle.slice(1).match(/../g)!.map(c => parseInt(c,16))
  const light = r * .299 + g * .587 + b * .114 > 158
  return { '--tone': color, '--past': color, '--ink': light ? '#20243a' : 'white',
    '--tint': 'color-mix(in srgb, var(--tone) 36%,white)' } as CSSProperties
}

type Span = { start?: string; end?: string }
export function coordinates(grid: Grid, span: Span, node: boolean) {
  if (!span.start && !span.end) return
  const start = serial(span.start ?? span.end!)
  const days = serial(span.end ?? span.start!) - start + 1
  const width = node ? 22 : Math.max(1, days * grid.step - 4)
  const left = grid.scroll + grid.left(start + days / 2) - width / 2
  return { left, width, right: left + width, days }
}

export function PlanBar({ item }: { item: Data }): ReactElement {
  const { row, grid } = item as { row: Lane; grid: Grid }
  const { style, hidden } = useAppearance()
  const node = row.kind === 'milestone'
  const group = row.kind === 'stage' || row.kind === 'project'
  const [start, end] = row.summary?.range ?? [row.start, row.end]
  const bar = coordinates(grid, { start, end }, node)
  const base = !hidden && row.baseline ? coordinates(grid, row.baseline, node) : undefined
  const same = base && bar && base.left === bar.left && base.width === bar.width
  const below = style === 'line' && !node
  const percent = progress(row)
  const inside = bar && bar.days >= 3 && percent >= 70 && percent < 100
  const join = bar && base && !same && !below && (node || bar.right <= base.left || base.right <= bar.left)
  const from = join ? Math.min(bar.right, base.right) - (node ? 4 : 0) : 0
  const to = join ? Math.max(bar.left, base.left) + (node ? 4 : 0) : 0
  const test = 'bar-' + row.id
  const title = [row.name, start, end !== start && end, !node && percent + '%'].filter(Boolean).join('  ')
  const empty = <span className="time-none" style={{ left: grid.scroll + 12 }}>待排期</span>
  if (group) return bar ? <span className="plan-bracket" data-testid={test} title={title}
    style={{ left: bar.left, width: bar.width }} /> : empty

  const outside = percent > 0 && percent < 100 && !inside ? percent + '%' : ''
  const missing = row.count && !row.expanded && outside ? '无基线 · ' + outside : '无基线'
  const label = node ? <>{row.name || row.id}{!!row.delta && <Deviation days={row.delta} />}</> :
    !hidden && !base ? missing : outside
  const left = bar && Math.min(bar.left, base?.left ?? bar.left)
  const right = bar && Math.max(bar.right, base?.right ?? bar.right)
  const before = right && left && right + (node ? 110 : 55) > grid.scroll + grid.viewport &&
    left > grid.scroll + 55 && left < grid.scroll + grid.viewport
  return <>
    {join && to > from && <i className="plan-join" style={{ left: from, width: to - from }} />}
    {base && (!same || below) && (node ?
      <span className="plan-old-node" style={{ left: base.left }} data-testid={'baseline-' + row.id}><i /></span> :
      <svg className={'plan-base ' + style} data-testid={'baseline-' + row.id}
        aria-hidden="true" style={{ left: base.left, width: base.width }}>
        <rect x=".5" y=".5" rx="6.5" />
      </svg>)}
    {bar ? <>
      <button className={node ? 'plan-node' : 'plan-bar'} aria-label={title} title={title}
        data-testid={test} data-end={end} data-same={same} data-complete={percent === 100}
        style={{ left: bar.left, width: bar.width, ...row.paint }}>
        {node ? <i /> : <>
          <i className="plan-fill" style={{ width: percent + '%' }} />
          {percent === 100 ? <Icon id="check" size={14} /> : inside && <b style={{ width: percent + '%' }}>{percent}%</b>}
          {bar.width >= 24 && <><i data-edge="l" /><i data-edge="r" /></>}
        </>}
      </button>
      {label && <span className="plan-label" style={{ left: before ? left! - 8 : right! + 8,
        transform: before ? 'translateX(-100%)' : undefined }}>{label}</span>}
    </> : empty}
  </>
}
