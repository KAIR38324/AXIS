import {useRef, useState} from 'react'
import {Icon} from './Marks'

const preference = 'axis:gantt:task-name-width'
function savedWidth() {
  try {
    const width = Number(localStorage.getItem(preference))
    if (Number.isFinite(width) && width >= 124) return width
  } catch { /* The automatic width also works without local storage. */ }
}

export function useTaskColumn(available:number, viewportHeight:number, gantt:boolean, toggleColumns:()=>void) {
  const [width, setWidth] = useState(savedWidth)
  const [collapsed, collapse] = useState(false)
  const [preview, resize] = useState<number>()
  const drag = useRef<{id:number; x:number; width:number}|undefined>(undefined)
  const auto = available < 550 ? 136 : available < 790 ? 150 : available < 980 ? 161 : available < 1120 ? 172 : 186
  const max = Math.max(124, Math.min(680, Math.floor(available * .58)))
  const clamp = (n:number) => Math.min(max, Math.max(124, Math.round(n)))
  const folded = gantt && collapsed
  const name = !gantt ? auto : folded ? 34 : clamp(preview ?? width ?? auto)

  function save(n?:number) {
    const next=n==null?undefined:clamp(n)
    setWidth(next)
    try {
      if(next==null)localStorage.removeItem(preference)
      else localStorage.setItem(preference,String(next))
    } catch { /* Keep the value for this view. */ }
  }
  function cancel() {
    drag.current=undefined
    resize(undefined)
  }
  const action=folded?'展开任务栏':'收起任务栏'
  const header=<>
    {gantt && <button type="button" className="task-pane-toggle" title={action} aria-label={action}
      aria-expanded={!folded} onClick={()=>collapse(!folded)}><Icon id={folded?'right':'left'} size={15}/></button>}
    {!folded && <>任务名称<button aria-label="显示列" aria-haspopup="true" title="显示列" onClick={toggleColumns}><Icon id="columns" size={15}/></button></>}
    {/* Anchor to the sticky heading so the divider covers the visible rows, excluding the scrollbar. */}
    {gantt && !folded && <div role="separator" aria-label="任务名称列宽度" aria-orientation="vertical"
      className="axis-split" style={{height:viewportHeight}} tabIndex={0}
      aria-valuemin={124} aria-valuemax={max} aria-valuenow={name}
      title="拖动调整列宽，双击恢复默认"
      onPointerDown={e=>{
        if(!e.isPrimary||e.button!==0)return
        e.preventDefault()
        e.currentTarget.focus({preventScroll:true})
        e.currentTarget.setPointerCapture(e.pointerId)
        drag.current={id:e.pointerId,x:e.clientX,width:name}
      }}
      onPointerMove={e=>{
        const start=drag.current
        if(start?.id===e.pointerId)resize(clamp(start.width+e.clientX-start.x))
      }}
      onPointerUp={e=>{
        const start=drag.current
        if(start?.id!==e.pointerId)return
        if(start.x!==e.clientX)save(start.width+e.clientX-start.x)
        cancel()
        e.currentTarget.blur()
      }}
      onLostPointerCapture={cancel} onPointerCancel={cancel} onDoubleClick={()=>save()}
      onKeyDown={e=>{
        if(e.key==='Escape'&&drag.current){
          cancel()
          e.currentTarget.blur()
        } else if(e.key==='ArrowRight'||e.key==='ArrowLeft')save(name+(e.key==='ArrowRight'?10:-10))
        else if(e.key==='Home')save()
        else return
        e.preventDefault()
        e.stopPropagation()
      }}/>}
  </>
  return {name,folded,header}
}
