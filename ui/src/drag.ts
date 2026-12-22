import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as KeyEvent, type PointerEvent as Press } from 'react'
import {ease,reduced} from './Interaction'
import { call, type Data } from './bridge'
import { iso, serial } from './axis'
import type { Lane } from './TaskTree'

type Edge = 'body' | 'start' | 'end'
type Edit = { op: string; args: Data }
type Confirm = { edit: Edit; message: string; label: string }
type Stamp = { opId: string; revision: number }
type Segment = [string, string]
export type Motion = { start: string; end: string; dx: number; edge: Edge; x: number; y: number; detail?: string
  release?:{revision:number;remainder:number} }
const isText = (target: EventTarget | null) => target instanceof Element &&
  !!target.closest('input,textarea,select,[contenteditable],dialog[open]')

export function useSchedule(revision: number, selection: string[] = []) {
  const [question, ask] = useState<Confirm>()
  const [error, fail] = useState('')
  const [busy, setBusy] = useState(false)
  const locked = useRef(false)
  const history = useRef<{ undo: Stamp[]; redo: Stamp[] }>({ undo: [], redo: [] })

  async function save({ op, args }: Edit) {
    if (locked.current) return
    locked.current = true
    setBusy(true)
    fail('')
    try {
      const result = await call(op, args)
      if (result.code === 'CONFIRM_REQUIRED') {
        const dates = Object.keys(result.removedBlocks as Data ?? {}).join('、')
        ask({ edit: { op, args: { ...args, confirm:true } }, label:'确认调整',
          message:'改期会移除超出范围的时间块。' + dates })
        return
      }
      if (result.code) {
        fail(String(result.message ?? '改期未保存，请重新核对日期。'))
        return
      }
      if (!result.opId) return
      const state = history.current
      const stamp = {opId: String(result.opId), revision: Number(result.revision)}
      if (op === 'undo') {
        state.undo.pop()
        state.redo.push(stamp)
      } else {
        if (op === 'redo') state.redo.pop()
        else state.redo.length = 0
        state.undo.push(stamp)
      }
      return result
    } catch {
      fail('无法确认排期变更，请重新加载后核对。')
    } finally {
      locked.current = false
      setBusy(false)
    }
  }

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing || isText(e.target) || document.querySelector('dialog[open]') ||
          !(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== 'z') return
      const op = e.shiftKey ? 'redo' : 'undo'
      const stamp = history.current[op].at(-1)
      if (!stamp) return
      e.preventDefault()
      if (!e.repeat) void save({op,args:{opId:stamp.opId, revision:Math.max(revision, stamp.revision)}})
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [revision])

  function edit(row: Lane, edge: Edge, delta: number, dates: Segment): Edit {
    if (row.kind === 'milestone') return { op:'node.move', args:{ id:row.id, date:dates[1], revision } }
    if (edge !== 'body') return { op:'resize', args:{ id:row.id, edge, date:dates[edge === 'start' ? 0 : 1], revision } }
    const ids = selection.includes(row.id) ? selection : [row.id]
    return { op:'shift', args:{ids,days:delta,revision} }
  }
  function commit(row: Lane, next: Edit) {
    if (row.kind === 'milestone' && row.bind) {
      ask({ message:'此里程碑跟随任务日期。解除绑定后可独立移动，原任务保持不变。',
        label:'解除绑定并移动', edit:{op:next.op, args:{...next.args, detach:true}} })
    } else void save(next)
  }
  return { question, ask, busy, save, commit, edit, error, fail, revision }
}
type Schedule = ReturnType<typeof useSchedule> & { reorder?:(row:Lane,event:PointerEvent)=>void }
export const Scheduling = createContext<Schedule | null>(null)

type Grip = {
  row: Lane; step: number; span: Segment; model: Schedule
  show(motion?: Motion): void; stopped: { current: number }
}
const bindings = new WeakMap<Element,Grip>()
let abortGesture: (() => void) | undefined
function shifted([start,end]: Segment, edge: Edge, n: number): Segment {
  const a = serial(start), b = serial(end)
  if (edge === 'start') return [iso(Math.min(a+n,b)),end]
  if (edge === 'end') return [start,iso(Math.max(a,b+n))]
  return [iso(a+n),iso(b+n)]
}

export function beginDrag(e: PointerEvent, id: string, edge: Edge): void {
  const bar = (e.target as Element).closest<HTMLElement>('[data-plan]')
  const grip = bar && bindings.get(bar)
  if (!bar || !grip || grip.row.id !== id || !e.isPrimary || e.button !== 0 || grip.model.busy) return
  abortGesture?.()
  for(const a of bar.getAnimations())if(a.id==='drop')a.cancel()
  const { row, step, span, model, show } = grip
  const { pointerId, clientX } = e
  const rect = bar.getBoundingClientRect()
  bar.setPointerCapture(pointerId)
  const controller = new AbortController()
  const signal = controller.signal
  let active = false, day = Number.NaN
  let preview: Motion | undefined
  let change: Edit | undefined

  function move(event: PointerEvent) {
    if (event.pointerId !== pointerId) return
    const dx = event.clientX - clientX
    const dy = event.clientY - e.clientY
    if (!active && edge==='body' && model.reorder && Math.abs(dy)>=6 && Math.abs(dy)>Math.abs(dx)) {
      cancel()
      grip!.stopped.current=performance.now()+250
      model.reorder(row,event)
      return
    }
    if (bar!.getAttribute('aria-disabled')==='true')return
    if (!active && (Math.abs(dx) < Math.max(4,step * .16) ||
      (edge==='body' && Math.abs(dy)>Math.abs(dx)))) return
    active = true
    const n = Math.sign(dx) * Math.round(Math.abs(dx / step))
    const next = shifted(span, edge, n)
    const distance = edge === 'body' ? dx : edge === 'start' ?
      Math.min(dx,rect.width-1) : Math.max(dx,1-rect.width)
    if (n !== day) {
      day = n
      change = next[0] === span[0] && next[1] === span[1] ? undefined : model.edit(row,edge,n,next)
      preview = {start:next[0],end:next[1],edge,dx:distance,x:event.clientX,y:rect.top}
      // Only expanded operations need the core's fixed items and aggregate range.
      if (change?.op === 'shift' && (row.count || row.kind !== 'task' || (change.args.ids as string[]).length > 1)) {
        const current = change
        void call('preview',{...change.args,action:'shift'}).then(result => {
          if (signal.aborted || current !== change || !preview || result.code) return
          const range = (result.ranges as Record<string,Segment> | undefined)?.[id]
          preview = { ...preview, start:range?.[0] ?? preview.start,end:range?.[1] ?? preview.end,
            detail:'移动 ' + result.moved + ' 项 · 固定 ' + result.fixed + ' 项' }
          show(preview)
        }).catch(() => { if (!signal.aborted && current === change) cancel() })
      }
    }
    preview = { ...preview!, dx:distance, x:event.clientX }
    show(preview)
  }
  function finish(commit: boolean) {
    if (signal.aborted) return
    controller.abort()
    abortGesture = undefined
    if (bar!.hasPointerCapture(pointerId)) bar!.releasePointerCapture(pointerId)
    if (!active) return
    grip!.stopped.current = performance.now() + 150
    if(commit && change && preview){
      // Keep the snapped geometry until the host publishes the new schedule.
      const dx=(edge==='end'?serial(preview.end)-serial(span[1]):serial(preview.start)-serial(span[0]))*step
      show({...preview,dx,release:{revision:model.revision,remainder:preview.dx-dx}})
      model.commit(row, change)
    }else show()
  }
  function cancel() { finish(false) }
  abortGesture = cancel
  bar.addEventListener('pointermove',move,{signal})
  bar.addEventListener('pointerup',event => {
    if (event.pointerId === pointerId) { move(event); finish(true) }
  },{signal})
  bar.addEventListener('pointercancel',cancel,{signal})
  bar.addEventListener('lostpointercapture',cancel,{signal})
  window.addEventListener('blur',cancel,{signal})
  window.addEventListener('keydown',event => {
    if (event.key !== 'Escape') return
    event.stopImmediatePropagation()
    event.preventDefault()
    cancel()
  },{signal,capture:true})
}

export function useDrag(row: Lane, step: number, start?: string, end?: string) {
  const model = useContext(Scheduling)!
  const [preview,show] = useState<Motion>()
  const elementRef=useRef<HTMLElement|null>(null)
  const release=preview?.release
  const settled=release && (release.revision!==model.revision || !!model.question || !!model.error)
  const motion=settled?undefined:preview
  useLayoutEffect(()=>{
    if(settled)show(undefined)
  },[settled])
  useLayoutEffect(()=>{
    const bar=elementRef.current
    if(!bar || !release || !preview || reduced())return
    const dx=release.remainder
    const body=preview.edge==='body'
    const scale=body?1:Math.max(.05,1+(preview.edge==='start'?-dx:dx)/Math.max(1,bar.offsetWidth))
    const align=bar.animate([{transform:'translateX('+(body?dx:dx/2)+'px) scaleX('+scale+')'},{transform:'none'}],{duration:165,easing:ease})
    const settle=bar.animate([{scale:'1 1.19'},{scale:'1 .96',offset:.6},{scale:'1 1'}],{duration:250,easing:ease})
    align.id=settle.id='drop'
  },[release])
  const stopped = useRef(0)
  const span: Segment = [start ?? end!,end ?? start!]
  const fixed = row.kind === 'task' && (row.completed || row.progress === 100 || row.status === 'done')
  const canResize = row.kind === 'task' && !row.summary?.hasTaskChildren && !fixed
  const props = {
    ref: (element: HTMLElement | null) => {
      elementRef.current=element
      if (element) bindings.set(element, {row,step,span,model,show,stopped})
    },
    'data-plan':row.id, 'aria-disabled':fixed ? true : undefined,
    onPointerDown: (e: Press<HTMLElement>) => {
      if (fixed && !model.reorder) return
      const edge = (e.target as HTMLElement).dataset.edge
      beginDrag(e.nativeEvent,row.id,edge === 'l' ? 'start' : edge === 'r' ? 'end' : 'body')
    },
    onClick: (e: React.MouseEvent) => {
      if (performance.now() < stopped.current) { e.stopPropagation(); e.preventDefault() }
    },
    onKeyDown: (e: KeyEvent) => {
      if (fixed || e.altKey || e.ctrlKey || e.metaKey || !['ArrowLeft','ArrowRight'].includes(e.key)) return
      e.preventDefault()
      if (e.shiftKey && !canResize) return
      const edge = e.shiftKey ? 'end' : 'body'
      const n = e.key === 'ArrowRight' ? 1 : -1
      const dates = shifted(span,edge,n)
      if (dates[0] !== span[0] || dates[1] !== span[1]) model.commit(row,model.edit(row,edge,n,dates))
    },
  }
  return { motion, props, canResize }
}
