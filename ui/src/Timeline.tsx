import { useEffect, useLayoutEffect, useRef, useState, type ReactElement, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import { call, type Data } from './bridge'
import { createAxis, iso, scaleOf, scales, serial, today, type Position, type Scale } from './axis'
import { PlanBar } from './PlanBar'
import {ease,reduced,menuMotion} from './Interaction'
import type { Lane } from './TaskTree'
import type { NewItem } from './Selection'

type Day = { work: boolean; available: number | null }
type Options = {
  scale?:string
  sheet: RefObject<HTMLDivElement | null>; tools: RefObject<HTMLDivElement | null>
  revision: number; width: number; height: number; fixed: number; loose: number; start?: string
}

const middle = 32000
export const runway = middle * 2

export function useTimeline({ sheet, tools, revision, width, height, fixed, loose, start,scale }: Options) {
  const [now, setNow] = useState(today)
  const [offset, setOffset] = useState(0)
  const [position, setPosition] = useState<Position>(() => ({
    origin: start ? serial(start) - 2 : serial(now) - 7, step: scales[scale as Scale]??scales.周,
  }))
  const previousWidth = useRef(0)
  // Only the distance travelled through the loose fields is bounded. The
  // calendar has a separate origin, so recycling its runway never loses fields.
  const [hidden, setHidden] = useState(0)
  const covered = Math.min(hidden, loose)
  const header = useRef<HTMLDivElement>(null)
  const viewport = Math.max(1, width - fixed - loose + covered)
  const scroll = offset - covered
  const axis = createAxis(position, scroll, setPosition)
  const { step, left, dayAt } = axis
  const pivot=useRef(0)
  const zoomAt=(x:number,ratio:number)=>{pivot.current=x;axis.zoomAt(x,ratio)}
  const lastStep=useRef(step)
  const [pulse,highlight]=useState(0)
  useLayoutEffect(()=>{
    const ratio=lastStep.current/step
    lastStep.current=step
    if(ratio===1 || reduced() || !sheet.current)return
    const nodes=sheet.current.querySelectorAll<HTMLElement>('.tick,.today,.mile-guide,[data-plan],.plan-label,.plan-base,.plan-join,.plan-old-node,.axis-marker')
    nodes.forEach(el=>{
      const headerItem=el.matches('.tick,.today,.mile-guide')
      const x=parseFloat(el.style.left)-(headerItem?0:scroll)
      const width=parseFloat(el.style.width)||0
      if(!Number.isFinite(x) || x+width<0 || x>viewport)return
      let shift=(x+width/2-pivot.current)*(ratio-1)
      let scale=width && !el.matches('.tick,.plan-node')?ratio:1
      for(const anim of el.getAnimations())if(anim.id==='zoom'){
        const weight=1-Number(anim.effect?.getComputedTiming().progress??1)
        const from=(anim.effect as KeyframeEffect).getKeyframes()[0]
        shift+=parseFloat(String(from.translate))*weight
        scale*=1+(parseFloat(String(from.scale))-1)*weight
        anim.cancel()
      }
      el.animate([{translate:shift+'px',scale:scale+' 1'},{translate:'0px',scale:'1 1'}],{duration:220,easing:ease}).id='zoom'
    })
  },[step])
  useLayoutEffect(()=>{
    if(!pulse || reduced())return
    const pill=header.current?.querySelector<HTMLElement>('.today')
    if(!pill)return
    const a=pill.animate([{scale:1},{scale:1.24,offset:.36},{scale:1}],{duration:360,easing:ease})
    const b=pill.querySelector('i')?.animate([{backgroundColor:'#5b57e938'},{backgroundColor:'transparent'}],{duration:600,easing:ease})
    return ()=>{a.cancel();b?.cancel()}
  },[pulse])
  const center = viewport / 2

  useLayoutEffect(() => {
    if (!tools?.current || !width) return
    const el = sheet.current!
    const old = previousWidth.current
    const size = Math.max(1, width - fixed - loose)
    previousWidth.current = size
    if (!old) {
      el.scrollLeft = middle
      setOffset(el.scrollLeft)
      setPosition(p => ({ ...p, origin: p.origin - middle / p.step }))
    } else {
      // On resize reveal the fields and preserve the visible calendar center.
      const shift = (old - size - hidden) / 2
      setHidden(0)
      setPosition(p => ({ ...p, origin: p.origin + shift / p.step }))
    }
  }, [width, fixed, loose, tools])

  function pan(el: HTMLDivElement) {
    let x = el.scrollLeft
    if(x===offset)return
    setHidden(Math.min(loose, Math.max(0, covered + x - offset)))
    if (x > runway - 4096 || x < 4096) {
      const delta = x - middle
      el.scrollLeft = x = middle
      setPosition(p => ({ ...p, origin: p.origin + delta / p.step }))
    }
    setOffset(x)
  }

  useLayoutEffect(() => {
    const el = sheet.current!
    if (!tools?.current) return
    function wheel(e: WheelEvent) {
      if (!e.ctrlKey || !header.current) return
      const rect = header.current.getBoundingClientRect()
      if (e.clientX < rect.left || e.clientX >= rect.right) return
      e.preventDefault()
      const x = e.clientX - rect.left
      pivot.current=x
      const ratio = Math.exp(-e.deltaY * (e.deltaMode ? .06 : .002))
      const actual = el.scrollLeft - covered
      setPosition(p => {
        let next = p
        createAxis(p, actual, value => { next = value }).zoomAt(x, ratio)
        return next
      })
    }
    el.addEventListener('wheel', wheel, { passive: false })
    const timer = setInterval(() => setNow(today()), 30000)
    return () => { el.removeEventListener('wheel', wheel); clearInterval(timer) }
  }, [sheet, covered, tools])

  const first = Math.floor(axis.point(0))
  const last = Math.floor(axis.point(viewport))
  const [calendar, setCalendar] = useState<{ start: number; days: Day[] }>()
  const from = Math.floor(first / 14) * 14
  const count = Math.min(366, Math.ceil(viewport / step / 14) * 14 + 28)
  const detailed = step >= 10
  useEffect(() => {
    if (!tools?.current || !detailed || !width) return
    let live = true
    call('day', { date: iso(from), count }).then(result => {
      if (live) setCalendar({ start: from, days: result.days as Day[] })
    }).catch(() => { if (live) setCalendar(undefined) })
    return () => { live = false }
  }, [from, count, detailed, revision, tools, !!width])

  function jump(date: string) {
    if (!date || date.length !== 10) return
    if(date===now)highlight(n=>n+1)
    const el = sheet.current!
    el.scrollLeft = middle + loose
    setHidden(loose)
    setOffset(el.scrollLeft)
    setPosition({ step, origin: serial(date) + .5 - (middle + (width - fixed) / 2) / step })
  }
  return { header, tools, first, last, viewport, height, step, left, scroll, pan,
    calendar, detailed, dayAt, zoomAt, center, now, jump, anchor: position.anchor }
}
export type Grid = ReturnType<typeof useTimeline>

export function emptyLane(e:React.PointerEvent<HTMLDivElement>,grid:Grid,row:Lane,create:(seed:NewItem)=>void) {
  const lane: HTMLDivElement = e.currentTarget
  const head = grid.header.current
  if (!head || !e.isPrimary || e.button !== 0 || e.target !== lane) return
  const origin = head.getBoundingClientRect().left
  const first = serial(grid.dayAt(e.clientX-origin))
  const token = new AbortController()
  const signal = token.signal
  let interval: HTMLSpanElement | undefined
  let last = first
  lane.setPointerCapture(e.pointerId)
  function cancel() {
    token.abort()
    interval?.remove()
    if (lane.hasPointerCapture(e.pointerId)) lane.releasePointerCapture(e.pointerId)
  }
  lane.addEventListener('pointermove',event=>{
    if (event.pointerId!==e.pointerId || Math.abs(event.clientX-e.clientX)<4 && !interval) return
    if (!interval) {
      interval = document.createElement('span')
      interval.className='schedule-landing'
      lane.append(interval)
    }
    last=serial(grid.dayAt(event.clientX-origin))
    interval.style.left=grid.scroll+grid.left(Math.min(first,last))+2+'px'
    interval.style.width=Math.max(1,(Math.abs(last-first)+1)*grid.step-4)+'px'
  },{signal})
  lane.addEventListener('pointerup',event=>{
    if(event.pointerId!==e.pointerId) return
    cancel()
    if (interval) create({project:row.project,parent:['stage','project'].includes(row.kind)?row.id:row.parent,
      start:iso(Math.min(last,first)),end:iso(Math.max(last,first))})
  },{signal})
  window.addEventListener('keydown',event=>{
    if(event.key==='Escape'){event.stopImmediatePropagation();cancel()}
  },{signal,capture:true})
  lane.addEventListener('lostpointercapture',cancel,{signal})
  lane.addEventListener('pointercancel',cancel,{signal})
  window.addEventListener('blur',cancel,{signal})
}

function Controls({ grid }: { grid: Grid }) {
  const { step, jump, dayAt, center, now, zoomAt } = grid
  const scale = scaleOf(step)
  const [editing, setEditing] = useState(false)
  const date = dayAt(center)
  const period = [...new Set([iso(grid.first).slice(0, 7), iso(grid.last).slice(0, 7)])]
    .map(d => d.replace('-', ' 年 ') + ' 月').join(' – ')
  return <>
    <button className="time-period" title={period} aria-label="选择日期" aria-expanded={editing}
      onClick={() => setEditing(!editing)}>{period}</button>
    {editing && <form className="axis-menu date-picker" ref={menuMotion}
      onSubmit={e => {
        e.preventDefault()
        jump(String(new FormData(e.currentTarget).get('date')))
        setEditing(false)
      }}
      onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setEditing(false) }}>
      <input type="date" aria-label="跳转日期" autoFocus defaultValue={date}
        onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); setEditing(false) } }}
        name="date" required />
      <button>跳转</button>
    </form>}
    <button className="time-today" onClick={() => jump(now)}>今天</button>
    <div className="scale-buttons">{(['日', '周', '月'] as const).map(k =>
      <button key={k} aria-pressed={k === scale} onClick={() => zoomAt(center, scales[k] / step)}>{k}</button>)}</div>
    <label className="time-more" title="时间尺度">{['季度', '年'].includes(scale) ? scale : '···'}
    <select aria-label="时间尺度" value={scale}
      onChange={e => zoomAt(center, scales[e.target.value as Scale] / step)}>
      {Object.keys(scales).map(k => <option key={k}>{k}</option>)}
    </select></label>
  </>
}

function Header({ grid, guide }: { grid: Grid; guide?:string }) {
  const { step, first, last, detailed, calendar, now, left, viewport, scroll, height } = grid
  const ticks: ReactElement[] = []
  const groups: ReactElement[] = []
  const scale = scaleOf(step)
  const weekly = scale === '周'
  let begin = first
  for (let day = first; day <= last; day++) {
    const date = iso(day)
    const key = date.slice(0, detailed ? 7 : 4)
    const n = Number(date.slice(-2))
    const weekday = new Date(day * 86400000).getUTCDay()
    const quarterEnd = scale === '季度' && Number(date.slice(5, 7)) % 3 === 0 && iso(day + 1).endsWith('-01')
    if (day === last || (weekly ? weekday === 0 : !iso(day + 1).startsWith(key)) || quarterEnd) {
      const x = Math.max(0, left(begin))
      const width = Math.min(left(day + 1), viewport) - x
      let text = key.replace('-', ' 年 ') + (detailed ? ' 月' : ' 年')
      if (weekly) {
        // ISO week numbers belong to the year of this week's Thursday.
        const thursday = day + 4 - (weekday || 7)
        const year = iso(thursday).slice(0, 4)
        const week = 1 + Math.floor((thursday - serial(year + '-01-01')) / 7)
        text = 'W' + week + (width >= 124 ? '  ' + Number(iso(begin).slice(-2)) + ' – ' + n + ' 日' : '')
      } else if (scale === '季度') {
        text += ' Q' + Math.ceil(Number(date.slice(5, 7)) / 3)
      }
      groups.push(<b key={day} style={{ left: x, width }}>{width >= (weekly ? 39 : 92) ? text : ''}</b>)
      begin = day + 1
    }
    if (!detailed && n !== 1 && day !== first) continue
    const info = detailed && calendar ? calendar.days[day - calendar.start] : undefined
    const rest = info && (!info.work || info.available === 0)
    const remaining = detailed ? 1 : 33 - n - new Date((day - n + 32) * 86400000).getUTCDate()
    const width = remaining * step
    const label = detailed ? n : Number(date.slice(5, 7)) + '月'
    const show = detailed ? (step >= 16 || n % 2 === 1) && date !== now : width >= 26
    ticks.push(<span className={'tick' + (rest ? ' rest' : '')} key={date}
      data-testid={'day-' + date} data-work={info?.work} data-available={info?.available}
      title={date + (info ? !info.work ? ' 休息日' : info.available == null ? ' 工作日' : ' 可用 ' + info.available + ' 分钟' : '')}
      style={{ left: left(day), width }}>
      {show && label}
      <i style={{ height: height - 63 }} />
    </span>)
  }
  const x = left(serial(now) + .5)
  const mark = guide ? left(serial(guide)+.5) : -1
  return <div ref={grid.header} className="time-head" data-testid="axis" tabIndex={0}
    aria-label="时间轴" data-day-width={step} data-anchor={grid.anchor}
    style={{ left: scroll, width: viewport, clipPath: 'inset(0 0 -' + height + 'px)' }} onKeyDown={e => {
      if (['+', '=', '-'].includes(e.key)) {
        e.preventDefault()
        grid.zoomAt(grid.center, e.key === '-' ? .8 : 1.25)
      }
    }}>
    {grid.tools.current && createPortal(<Controls grid={grid} />, grid.tools.current)}
    {groups}{ticks}
    {mark>=0 && mark<viewport && <i key={guide} className="mile-guide" aria-hidden="true"
      data-testid="milestone-guide" style={{left:mark,height:height-63}}/>}
    {x >= 0 && x < viewport && <div className="today" style={{ left: x }} title={now}>
      {Number(now.slice(-2))}<i data-testid="today-line" style={{ height: height - 63 }} />
    </div>}
  </div>
}

export function Timeline({ view }: { view: Data }): ReactElement {
  const { grid, row, markers, guide } = view as { grid: Grid; guide?:string; row?: Lane; markers?: ReactElement[] }
  if (!row) return <Header grid={grid} guide={guide} />
  return <><PlanBar item={{ grid, row }} />{markers}</>
}
