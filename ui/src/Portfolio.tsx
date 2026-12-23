import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactElement } from 'react'
import { iso, serial, today } from './axis'
import {cell,groupedRows,type Bucket,type Column,type Layout} from './Table'
import type {Field} from './Properties'
import type {Project} from './TaskTree'
import { Timeline, runway, useTimeline } from './Timeline'
import { Scheduling, useSchedule } from './drag'
import { BatchBar, Multi, useHierarchy, useSelection, type NewItem } from './Selection'
import { emptyLane } from './Timeline'
import type { Data } from './bridge'
import { Icon, Mark, StageFolder } from './Marks'
import {ease,reduced} from './Interaction'
import { Deviation } from './PlanBar'
import { relationText, route, useDependencies } from './Dependencies'
import {useTaskColumn} from './TaskColumn'
import { defaultOpen, delta, progress, visibleRows, type Lane, type Task } from './TaskTree'

export const columns = [
  { name: '负责人', width: 53 }, { name: '结束日', width: 53 }, { name: '偏差', width: 58 },
  { name: '开始日', width: 66 }, { name: '完成度', width: 66 }, { name: '实际差值', width: 76 },
]

type Sheet = {
  sourceRows:Task[]; parents?:Map<string,string>; restore():void
  visibility:import('./visibility').Visibility
  openHide(target:import('./VisibilityControls').HideTarget):void
  hideItem(id:string,branch:boolean):void
  moveProject(id:string,target:string,after:boolean):void
  pending:boolean
  fields:Column[]; projects:Project[]; definitions:Field[]; buckets?:Bucket[]; layout:Layout
  inspect(id:string):void; links:boolean; revealLinks():void
  timeTools: React.RefObject<HTMLDivElement | null>; revision: number
  rows: Task[]; groups: Task[]; kind: string; label: string; preference: string; filtered: boolean
  selected: string; visible: boolean[]; select(id: string): void; toggleColumns(): void
  focusTarget?: { id: string; date?: string }; consumeFocus(): void; density: number
  newItem(seed?:NewItem):void
}

function preferences(key: string) {
  try {
    return new Map<string, boolean>(JSON.parse(localStorage.getItem(key) ?? '[]'))
  } catch {
    return new Map<string, boolean>()
  }
}

export function Portfolio({ view }: { view: Data }): ReactElement {
  const { rows, groups, kind, label, preference, filtered, pending, selected, fields, projects, definitions, buckets, layout, select,
    toggleColumns, focusTarget, consumeFocus, density, timeTools, revision, parents,sourceRows,hideItem,openHide,restore,visibility } = view as Sheet
  const isolated=visibility.isolate
  const expandTypes=!!visibility.excluded.length
  const scroll = useRef<HTMLDivElement>(null)
  const [choices, setChoices] = useState(() => preferences(preference))
  const [foldedFocus,foldFocus]=useState(false)
  useLayoutEffect(()=>foldFocus(false),[isolated])
  const [popup, setPopup] = useState('')
  const [target, setTarget] = useState('')
  const requestedDate = useRef<string | undefined>(undefined)
  const [width, setWidth] = useState(0)
  const [height, setHeight] = useState(0)
  const [top, setTop] = useState(0)
  const [line, setLine] = useState(41)
  const [group, setGroup] = useState(40)
  useLayoutEffect(() => {
    const el = scroll.current!
    const css = getComputedStyle(el)
    setLine(parseInt(css.getPropertyValue('--line')) + (kind === 'table' ? 4 : 0))
    setGroup(parseInt(css.getPropertyValue('--group')))
    const measure = () => { setWidth(el.clientWidth); setHeight(el.clientHeight) }
    const observer = new ResizeObserver(measure)
    observer.observe(el)
    measure()
    return () => observer.disconnect()
  }, [density, kind])

  const { lanes, offsets } = useMemo(() => {
    const open = new Set<string>()
    for (const row of [...groups, ...rows]) {
      const compact = !expandTypes && !isolated && !pending && kind==='gantt' && groups.length>1 && row.kind==='stage'
      if (filtered || (row.id===isolated ? !foldedFocus : choices.get(row.id) ?? (!compact && defaultOpen(row)))) open.add(row.id)
    }
    const lanes = buckets?.length ? groupedRows(buckets,rows,projects,definitions,choices,sourceRows) : visibleRows({ rows, partitions: groups }, open,parents,projects)
    const offsets = [0]
    for (const lane of lanes) offsets.push(offsets.at(-1)! + (isGroup(lane) ? group : line))
    return { lanes, offsets }
  }, [rows, groups, choices, filtered, pending, line, group,buckets,projects,definitions,kind,parents,sourceRows,isolated,foldedFocus,expandTypes])

  function remember(next: Map<string, boolean>) {
    setChoices(next)
    try { localStorage.setItem(preference, JSON.stringify([...next])) } catch { /* session only */ }
  }
  function locate(id: string) {
    const index = new Map([...groups, ...rows].map(row => [row.id, row]))
    let current = index.get(id)
    if (!current) return
    const next = new Map(choices)
    while (current.kind !== 'project') {
      const parent: Task | undefined = index.get(parents?.get(current.id) ?? current.parent ?? current.project) ?? index.get(current.project)
      if (!parent) break
      next.set(parent.id, true)
      current = parent
    }
    remember(next)
    setPopup('')
    select(id)
    setTarget(id)
  }
  useLayoutEffect(() => {
    if (!focusTarget || !width) return
    if (focusTarget.id) {
      if (!rows.some(r=>r.id===focusTarget.id) && !groups.some(r=>r.id===focusTarget.id)) return
      requestedDate.current = focusTarget.date
      locate(focusTarget.id)
    } else if (focusTarget.date && kind === 'gantt') grid.jump(focusTarget.date)
    consumeFocus()
  }, [focusTarget, rows, groups, width])
  useLayoutEffect(() => {
    if (!target) return
    const el = scroll.current!
    const index = lanes.findIndex(r => r.id === target)
    if (index >= 0) {
      el.scrollTop = offsets[index] - (height - 63 - line) / 2
      setTop(el.scrollTop)
      const row = el.querySelector<HTMLElement>('[data-task="' + CSS.escape(target) + '"]')
      if (!row) return
      const date = requestedDate.current ?? lanes[index].start ?? lanes[index].end
      requestedDate.current = undefined
      if (kind === 'gantt' && date) grid.jump(date)
      row.focus({ preventScroll: true })
    }
    setTarget('')
  }, [target, lanes, offsets, height, line, top])

  function position(y: number) {
    let low = 0, high = lanes.length
    while (low < high) {
      const mid = (low + high) >>> 1
      if (offsets[mid + 1] <= y) low = mid + 1
      else high = mid
    }
    return low
  }
  // Native scrolling owns the pixels. Move the rendered window only when
  // crossing a band of rows, keeping enough overscan for both directions.
  const unit=Math.min(line,group)
  const band=unit*3
  const compactList=height>=490 && offsets[lanes.length]<=height+unit*11
  const first=compactList?0:Math.max(0,position(top)-3)
  const last=compactList?lanes.length:Math.min(lanes.length,position(top+height)+5)
  function updateWindow(el:HTMLDivElement){
    const next=compactList?0:Math.floor(el.scrollTop/band)*band
    if(next!==top)setTop(next)
  }
  useLayoutEffect(()=>{if(scroll.current)updateWindow(scroll.current)},[compactList,band,height,offsets])
  const previousRows=useRef<{line:number;group:number;y:Map<string,number>}|undefined>(undefined)
  useLayoutEffect(()=>{
    const prev=previousRows.current
    const y=new Map(lanes.slice(first,Math.min(last,first+24)).map((r,i)=>[r.id,offsets[first+i]]))
    previousRows.current={line,group,y}
    if(!prev || reduced())return
    const resized=prev.line!==line || prev.group!==group
    if(!resized && !layout.sort?.length)return
    scroll.current?.querySelectorAll<HTMLElement>('.axis-item[data-task]').forEach((el,i)=>{
      if(i>=(resized?22:24))return
      const id=el.dataset.task!
      if(!y.has(id) || !prev.y.has(id))return
      let delta=prev.y.get(id)!-y.get(id)!
      if(!delta)return
      for(const a of el.getAnimations())if(a.id==='reorder'){
        delta+=parseFloat(getComputedStyle(el).translate.split(' ')[1])||0
        a.cancel()
      }
      el.animate([{translate:'0 '+delta+'px'},{translate:'0 0'}],{duration:resized?200:220,easing:ease}).id='reorder'
    })
  },[line,group,offsets,first,last,layout.sort])

  const gantt = kind === 'gantt'
  const attributes = fields.reduce((sum,c)=>c.visible?sum+c.width:sum,8)
  const {name,folded,header,divider,pane}=useTaskColumn(width,height,gantt,toggleColumns,attributes)
  const other = folded ? 0 : attributes
  const split = gantt && !folded && name + other > pane
  const all = !split && layout.frozen!==1 && name + other <= Math.max(180, Math.floor(width * .59))
  const fixed = all ? name + other : name
  const start = useMemo(() => {
    const first=rows.reduce<string | undefined>((min, row) => {
      const day = row.start ?? row.end
      return day && (!min || day < min) ? day : min
    }, undefined)
    const now=today()
    return groups.length && first && first<now && rows.some(r=>r.end && r.end>=now)
      ? iso(serial(now)-2) : first
  }, [rows,groups.length])
  // If the loose columns would cover the calendar, give them a separate
  // horizontal viewport. One native header scrollbar drives every virtual row.
  const fieldWidth = split ? pane - name : other
  const fieldScroll = useRef<HTMLDivElement>(null)
  const [fieldOffset, setFieldOffset] = useState(0)
  useLayoutEffect(() => {
    setFieldOffset(fieldScroll.current?.scrollLeft ?? 0)
  }, [split, fieldWidth, other])
  const grid = useTimeline({ sheet: scroll, tools: timeTools, revision, width, height,scale:layout.scale,
    fixed: split ? name + fieldWidth : fixed, loose: all || split ? 0 : other, start })
  const guide=useMemo(()=>{
    const node=lanes.find(item=>item.id===selected&&item.kind==='milestone')
    return node?.end ?? node?.start
  },[lanes,selected])
  function connections() {
    const index=new Map(lanes.map((t,i)=>[t.id,i]))
    const origin=offsets[first]
    const center=(i:number)=>(offsets[i]+offsets[i+1])/2-origin
    const lines=lanes.flatMap((t,i)=>{
      const start=t.summary?.range?.[0]??t.start
      if(!start||!Array.isArray(t.dependencies))return []
      return t.dependencies.map((id:string)=>{
        const j=index.get(id)
        if(j===undefined||Math.max(i,j)<first||Math.min(i,j)>=last)return null
        const end=lanes[j].summary?.range?.[1]??lanes[j].end
        if(!end)return null
        const x=grid.left(serial(end)+1), y=center(j)
        const a=grid.left(serial(start)), b=center(i), mid=y+Math.sign(b-y)*(offsets[j+1]-offsets[j])/2
        return <g key={id+'-'+t.id} stroke={start<end?'var(--red)':undefined}>
          <path data-from={id} data-to={t.id} strokeDasharray="4 4" d={route(x-2,y,a+2,b,mid)}/>
          <path d={'M'+(a-3)+' '+(b-3)+' l4 3 -4 3'}/>
        </g>
      })
    })
    return <svg data-testid="dependency-links" aria-hidden="true" width={grid.viewport} height={offsets[last]-origin}
      style={{position:'absolute',pointerEvents:'none',top:63+origin,left:name+fieldWidth+grid.scroll,zIndex:1}}
      fill="none" stroke="#858da9" strokeWidth={1.35} strokeLinecap="round" strokeLinejoin="round">{lines}</svg>
  }
  function fieldCells(row?: Task) {
    const diff = row && delta(row)
    const date = (value?: string) => value ? value.slice(5).replace('-', '/') : '—'
    const values = row && [row.owner, date(row.summary?.range?.[1] ?? row.end),
      <Deviation days={diff} />,
      date(row.summary?.range?.[0] ?? row.start), row.summary?.progress == null && row.progress == null ? '—' : progress(row) + '%',
      <Deviation days={row.actualDelta} />]
    const summary = gantt && row && isGroup(row) && all
    const cells = <div role="presentation" className="axis-values" draggable={row && hierarchy.draggable}
      style={{ width: other, marginLeft: split && row ? -fieldOffset : 0,
        ...(!all && gantt && !split ? { position: 'relative', left: grid.scroll, zIndex: 1 } : {}) }}>
      {summary ? <div className="phase-progress">
        {row.summary?.progress == null ? '—' : <><i><i style={{ width: progress(row) + '%' }} /></i>{progress(row)}%</>}
    </div> : fields.map(c => c.visible &&
      <div key={c.field} role={row ? 'gridcell' : 'columnheader'} style={{ width: c.width }} title={c.name}>
        {values && row ? c.index==null?cell(row,c,projects,sourceRows):values[c.index] ?? '—' : c.name}</div>)}
    </div>
    if (!split) return cells
    return <div className="axis-field-window" style={{ left: name, width: fieldWidth }}
      role={row ? 'presentation' : 'region'} aria-label={row ? undefined : '任务字段'}
      tabIndex={row ? undefined : 0} ref={row ? undefined : fieldScroll}
      onScroll={row ? undefined : e => setFieldOffset(e.currentTarget.scrollLeft)}>
      {cells}
    </div>
  }
  function isGroup(row: Task) {
    return row.kind === 'stage' || row.kind === 'project' || row.kind === 'bucket'
  }
  function markers(row: Lane) {
    return Array.from(row.nodes, ([day, items]) => {
      const key = row.id + '-' + day
      return <span className="axis-marker" key={day}
        style={gantt ? { position: 'absolute', left: grid.scroll + (day === '未排期' ? 16 : grid.left(serial(day) + .5)) } : undefined}>
        <button data-testid={'marker-' + key} aria-expanded={popup === key} onClick={e => {
          e.stopPropagation()
          if (items.length === 1) locate(items[0].id)
          else setPopup(popup === key ? '' : key)
        }}>
          <i className="diamond" />{day.slice(5) || day} · {items.length > 1 ? items.length : items[0].name || items[0].id}
        </button>
        {popup === key && <span className="axis-menu">
          {items.map(node => <button key={node.id} onClick={e => {
            e.stopPropagation()
            locate(node.id)
          }}>定位 {node.name || node.id}</button>)}
        </span>}
      </span>
    })
  }
  const multi = useSelection(lanes)
  const schedule = useSchedule(revision,multi.ids)
  const hierarchy = useHierarchy([...groups,...rows],revision,!!(layout.sort?.length||layout.group?.length),
    locate,(view as Sheet).moveProject,schedule)
  const stopReorder=useRef<()=>void>(undefined)
  useLayoutEffect(()=>()=>stopReorder.current?.(),[revision,kind])
  function reorder(node:Lane,event:PointerEvent) {
    const sheet=scroll.current
    if(!sheet)return
    stopReorder.current?.()
    const controller=new AbortController()
    const {signal}=controller
    const pointer=event.pointerId
    const rect=sheet.getBoundingClientRect()
    let x=event.clientX,y=event.clientY, frame=0
    const label=document.createElement('div')
    label.className='schedule-tip reorder-tip'
    label.textContent=node.name || node.id
    label.ariaHidden='true'
    function destination(){
      const offset=y-rect.top-63+sheet!.scrollTop
      const i=position(offset)
      if(!lanes[i] || y<rect.top+63 || y>rect.bottom)return
      return hierarchy.destination(node,lanes[i],(offset-offsets[i])/(offsets[i+1]-offsets[i]),false)
    }
    function paint(){
      cancelAnimationFrame(frame)
      const dy=y<rect.top+90 ? -10 : y>rect.bottom-28 ? 10 : 0
      if(dy && y>=rect.top && y<=rect.bottom){
        const last=sheet!.scrollTop
        sheet!.scrollTop+=dy
        if(last!==sheet!.scrollTop)frame=requestAnimationFrame(paint)
      }
      const drop=destination()
      hierarchy.show(drop)
      label.dataset.valid=String(!!drop)
      label.style.transform='translate3d('+Math.max(8,Math.min(x+14,innerWidth-label.offsetWidth-8))+'px,'+
        Math.min(y+14,innerHeight-48)+'px,0)'
    }
    function finish(commit:boolean){
      if(signal.aborted)return
      stopReorder.current=undefined
      controller.abort()
      label.remove()
      cancelAnimationFrame(frame)
      if(sheet!.hasPointerCapture(pointer))sheet!.releasePointerCapture(pointer)
      delete sheet!.dataset.reordering
      hierarchy.place(node,commit?destination():undefined)
    }
    if(event.type==='pointerup'){finish(true);return}
    sheet.setPointerCapture(pointer)
    stopReorder.current=()=>finish(false)
    document.body.appendChild(label)
    sheet.dataset.reordering=node.id
    sheet.addEventListener('pointermove',e=>{if(e.pointerId===pointer){x=e.clientX;y=e.clientY;paint()}},{signal})
    sheet.addEventListener('pointerup',e=>{if(e.pointerId===pointer){y=e.clientY;finish(true)}},{signal})
    sheet.addEventListener('lostpointercapture',e=>{if(e.target===sheet&&e.pointerId===pointer)finish(false)},{signal})
    sheet.addEventListener('pointercancel',()=>finish(false),{signal})
    window.addEventListener('blur',()=>finish(false),{signal})
    window.addEventListener('keydown',e=>{
      if(e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation();finish(false)}
    },{signal,capture:true})
    paint()
  }
  const create = (view as Sheet).newItem
  function dismissMilestone(item: Lane) {
    if (!gantt || item.kind !== 'milestone' || selected !== item.id) return false
    if (multi.ids.length === 1 && multi.ids[0] === item.id) multi.clear()
    setPopup('')
    select('')
    return true
  }
  function focusRow(item: Lane) {
    setPopup('')
    select(item.id)
    const date = item.end ?? item.start
    if (gantt && item.kind === 'milestone' && date) {
      const x = grid.left(serial(date) + .5)
      if (x < 0 || x >= grid.viewport) grid.jump(date)
    }
  }

  function render(row?: Lane) {
    if(row?.kind==='bucket')return <div key={row.id} role="row" className="axis-item axis-group">
      <div className="bucket-title" style={{paddingLeft:14+row.level*18}}>
        <button aria-expanded={row.expanded} onClick={()=>remember(new Map(choices).set(row.id,!row.expanded))}>
          <Icon id={row.expanded?'down':'right'} size={14}/>{row.name}</button><small>{row.count}</small>
      </div></div>
    const fields = folded ? null : fieldCells(row)
    const title = row?.name || row?.id
    const links = row && relationText(row)
    const structural = row && isGroup(row)
    const milestone = row?.kind === 'milestone'
    const range = row?.summary?.range ?? [row?.start, row?.end]
    const span = [...new Set(range.filter(Boolean))].join(' – ') || '未排期'
    const percent = row?.summary?.progress ?? row?.progress
    return <div role="row" key={row?String(row.groupKey??'')+row.id:'head'} data-task={row?.id} data-phase={row?.phase}
      {...(row && hierarchy.handles(row))}
      onContextMenu={gantt && row ? e=>{
        e.preventDefault()
        openHide({row,x:e.clientX,y:e.clientY})
      }:undefined}
      data-kind={row?.kind} data-summary={all && gantt && structural || undefined}
      data-testid={row && (row.kind === 'project' ? 'project-' : 'row-') + row.id}
      data-link-target={row && dependency.draw?.target===row.id || undefined}
      aria-selected={row && (multi.ids.includes(row.id) || row.id === selected)} tabIndex={row ? -1 : undefined}
      onClick={row ? () => { if (!dismissMilestone(row)) focusRow(row) } : undefined}
      className={row ? structural ? 'axis-item axis-group' : 'axis-item' : 'axis-head'}>
      <div role="presentation" data-testid={row ? undefined : 'fixed-head'} className="axis-fixed" style={{ width: fixed }}
        draggable={row && hierarchy.draggable}>
        <div className="axis-name" role={row ? 'gridcell' : 'columnheader'}
          style={{ width: name, paddingLeft: row && !folded ? (row.count && !filtered ? 5 : 30) + Math.min(4, row.level) * 12 : undefined }}>
          {!row ? header : folded ? <button className="task-dot" title={title} aria-label={title}
            onClick={()=> (view as Sheet).inspect(row.id)}>
            <Icon id={structural?'layers':milestone?'mile':progress(row)===100?'check':'run'} size={14}/>
          </button> : <>
            {row.count > 0 && !filtered ?
              <button className="axis-fold" data-testid={'fold-' + row.id} aria-expanded={row.expanded}
                aria-label={(row.expanded ? '折叠 ' : '展开 ') + title}
                onClick={e => {
                  e.stopPropagation()
                  setPopup('')
                  if(row.id===isolated)foldFocus(row.expanded)
                  else remember(new Map(choices).set(row.id, !row.expanded))
                }}><Icon id={row.expanded ? 'down' : 'right'} size={14} /></button> : null}
            <button className="row-select" data-testid={'select-'+row.id} aria-label={'选择 '+title}
              aria-pressed={multi.ids.includes(row.id)} onClick={e=>{
                if (!e.ctrlKey && !e.metaKey && !e.shiftKey && dismissMilestone(row)) {
                  e.stopPropagation()
                  return
                }
                const picked = multi.pick(row.id,e)
                if (milestone && picked) focusRow(row)
                else if (guide) select('')
              }}>
            {row.kind === 'stage' ? <StageFolder /> : structural ? <Mark id={String(row.icon??'folder')} size={19} /> :
              milestone ? <i data-testid={'node-' + row.id} className="diamond" /> :
              progress(row) === 100 ? <i className="done"><Icon id="check" size={12} /></i> :
              <i className="ring" style={{ '--progress': progress(row) + '%' } as CSSProperties} />}
            <i className="select-check"><Icon id="check" size={12}/></i>
            </button>
            <button className="task-name" aria-label={title} title={links?title+'\n'+relationText(row,true):title}
              onClick={()=> (view as Sheet).inspect(row.id)}>
              {links?<><span>{title}</span><span className="dep-summary">{links}</span></>:title}
            </button>
            {structural && <small>{row.workCount ?? row.count}</small>}
            {gantt && <button className="row-visibility" aria-label={row.kind==='stage'?'隐藏阶段和子项':'隐藏此条目'}
              title={row.kind==='stage'?'隐藏阶段和子项 · 右键查看更多':'隐藏此条目 · 右键查看更多'}
              onClick={e=>{e.stopPropagation();hideItem(row.id,row.kind==='stage')}}><Icon id="eyeOff" size={14}/></button>}
            {gantt && dependency.port(row,'row',grid)}
          </>}
        </div>
        {all && fields}
        {!row && divider(width-grid.viewport)}
      </div>
      {!all && fields}
      <div className="axis-range" role={row ? 'gridcell' : 'columnheader'}
        onPointerDown={gantt && row ? e=>emptyLane(e,grid,row,create) : undefined}>
          {gantt && row && dependency.port(row,'tail',grid)}
        {gantt ? <Timeline view={{ grid, row, guide:row ? undefined : guide, markers: row && markers(row) }} /> : row ? <>
          {span}
          {(structural || row.count > 0 && !row.expanded) && <span className="axis-total">
            {percent == null ? '—' : <><meter value={percent} max={100} />{percent}%</>}
          </span>}
          {markers(row)}
        </> : '计划日期'}
      </div>
    </div>
  }
  const dependency=useDependencies(scroll,lanes,revision,(view as Sheet).revealLinks,schedule.fail)
  return <Scheduling.Provider value={{...schedule,reorder:hierarchy.draggable?reorder:undefined}}><Multi.Provider value={multi}>
    {dependency.preview}
    {hierarchy.modal}
    {multi.ids.length>0 && <BatchBar ids={multi.ids}/>}
    {schedule.error && <div role="alert" className="schedule-error">{schedule.error}
      <button onClick={() => schedule.fail('')}>关闭</button></div>}
    {schedule.question && <dialog className="schedule-dialog" ref={el => { if (el && !el.open) el.showModal() }}
      onCancel={() => schedule.ask(undefined)}>
      <h3>确认改期</h3><p>{schedule.question.message}</p>
      <div className="form-actions"><button autoFocus onClick={() => schedule.ask(undefined)}>取消</button>
        <button className="primary" onClick={() => {
          void schedule.save(schedule.question!.edit)
          schedule.ask(undefined)
        }}>{schedule.question.label}</button></div>
    </dialog>}
    <div ref={scroll} className={'axis-sheet ' + kind} data-connecting={!!dependency.draw || undefined} role="grid" aria-label={label}
    data-folded-tasks={folded||undefined}
    data-schedule-busy={schedule.busy || undefined}
    onScroll={e => {
        updateWindow(e.currentTarget)
      if (gantt) grid.pan(e.currentTarget)
    }}
    onKeyDown={e => { if (e.key === 'Escape') {
      if (popup) setPopup('')
      else if (multi.ids.length) { multi.clear(); if (guide) select('') }
      else return
      e.stopPropagation()
    } }}>
      <div className="axis-lanes" style={gantt ? { width: runway + name + fieldWidth,position:'relative' } : undefined}>
      {render()}
        {gantt && (view as Sheet).links && connections()}
      <div style={{ height: offsets[first] }} />
      {lanes.slice(first, last).map(render)}
      <div style={{ height: offsets.at(-1)! - offsets[last] }} />
    </div>
    <div data-testid="empty-row" className="empty-row" onDoubleClick={()=>create()}>
      <button aria-label="在空行新建" onClick={()=>create()}><Icon id="add" size={14}/>新建任务</button>
    </div>
      {!lanes.length && <p className="empty">{parents?<>没有符合显示设置的条目 <button onClick={restore}>恢复全部</button></>:
        filtered?'暂无匹配任务':pending?'没有未完成的任务':'还没有任务'}</p>}
  </div></Multi.Provider></Scheduling.Provider>
}
