import { useLayoutEffect, useRef, type CSSProperties, type ReactElement } from 'react'
import { createPortal } from 'react-dom'
import { useDrag, type Motion } from './drag'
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
  ctx.fillRect(0,0,1,1)
  const [r,g,b]=Array.from(ctx.getImageData(0,0,1,1).data,c=>c/255)
    .map(c=>c<=.04045?c/12.92:((c+.055)/1.055)**2.4)
  const lum=.2126*r+.7152*g+.0722*b
  return { '--tone': color, '--past': color, '--ink': lum>.179 ? '#000' : '#fff',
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

function DragTip({ motion, row }: { motion: Motion; row: Lane }) {
  const ref = useRef<HTMLDivElement>(null)
  const {start,end,x,y,detail} = motion
  const short = start.slice(0,4) === end.slice(0,4)
  const fmt = (date: string) => date.slice(short ? 5 : 0).replaceAll('-', '/')
  const days = row.kind === 'milestone' ? 0 : serial(end)-serial(start)+1
  useLayoutEffect(() => {
    const tip = ref.current!
    tip.style.left = Math.max(8,Math.min(x - tip.offsetWidth/2,innerWidth - tip.offsetWidth - 8)) + 'px'
    tip.style.top = (y - tip.offsetHeight - 10 >= 32 ? y - tip.offsetHeight - 10 : y + 26) + 'px'
  })
  return createPortal(<div className="schedule-tip" role="tooltip" ref={ref}>
    <b>{fmt(start)}{days > 1 && ' – ' + fmt(end)}</b>
    <span>{days} 天</span>
    {row.baseline?.end && <span>偏差 <Deviation days={serial(end)-serial(row.baseline.end)} /></span>}
    {detail && <small>{detail}</small>}
  </div>,document.body)
}

export function PlanBar({ item }: { item: Data }): ReactElement {
  const { row, grid } = item as { row: Lane; grid: Grid }
  const { style, hidden } = useAppearance()
  const node = row.kind === 'milestone'
  const group = row.kind === 'stage' || row.kind === 'project'
  const [start, end] = row.summary?.range ?? [row.start, row.end]
  const { motion, props, canResize } = useDrag(row,grid.step,start,end)
  const bar = coordinates(grid, { start, end }, node)
  const landing = motion && coordinates(grid, motion, node)
  if (motion && bar) {
    if (motion.edge !== 'end') bar.left += motion.dx
    if (motion.edge !== 'start') bar.right += motion.dx
    bar.width = bar.right - bar.left
  }
  const base = !hidden && row.baseline ? coordinates(grid, row.baseline, node) : undefined
  const same = !motion && base && bar && base.left === bar.left && base.width === bar.width
  const below = style === 'line' && !node
  const percent = progress(row)
  const inside = bar && bar.days >= 3 && percent >= 70 && percent < 100
  const join = bar && base && !same && !below && (node || bar.right <= base.left || base.right <= bar.left)
  const from = join ? Math.min(bar.right, base.right) - (node ? 4 : 0) : 0
  const to = join ? Math.max(bar.left, base.left) + (node ? 4 : 0) : 0
  const test = 'bar-' + row.id
  const title = [row.name, start, end !== start && end, !node && percent + '%'].filter(Boolean).join('  ')
  const hint = !props['aria-disabled'] ? title : title + '\n排期已锁定。仍可上下排序。' +
    (row.completed ? '在任务详情中重新打开后可拖动。' : '在任务详情中调低完成度后可拖动。')
  const empty = <span className="time-none" style={{ left: grid.scroll + 12 }}>待排期</span>
  const feedback = motion && !motion.release && landing && <>
    <span className={'schedule-landing' + (node ? ' node' : '')} style={{left:landing.left,width:landing.width}} />
    <DragTip motion={motion} row={row} />
  </>
  if (row.kind==='project' && bar) return <>{feedback}<button {...props} className="plan-bar project-span"
    aria-label={title} title={motion ? undefined : title} data-testid={test} data-dragging={!!motion}
    style={{left:bar.left,width:bar.width}}><i className="plan-fill" style={{width:percent+'%'}}/></button></>
  if (group) return bar ? <>{feedback}<button {...props} className="plan-bracket" data-testid={test}
    aria-label={title} title={motion ? undefined : title} style={{ left: bar.left, width: bar.width }} /></> : empty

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
      {feedback}
      <button {...props} className={node ? 'plan-node' : 'plan-bar'} aria-label={title} title={motion ? undefined : hint}
        data-dragging={!!motion}
        data-testid={test} data-end={end} data-same={same} data-complete={percent === 100}
        style={{ left: bar.left, width: bar.width, ...row.paint }}>
        {node ? <i /> : <>
          <i className="plan-fill" style={{ width: percent + '%' }} />
          {percent === 100 ? <Icon id="check" size={14} /> : inside && <b style={{ width: percent + '%' }}>{percent}%</b>}
          {canResize && (bar.width >= 24 || motion?.edge === 'start' || motion?.edge === 'end') &&
            <><i data-edge="l" /><i data-edge="r" /></>}
        </>}
      </button>
      {label && <span className="plan-label" style={{ left: before ? left! - 8 : right! + 8,
        transform: before ? 'translateX(-100%)' : undefined }}>{label}</span>}
    </> : empty}
  </>
}
