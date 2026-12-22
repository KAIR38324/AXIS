import {useRef, useState} from 'react'
import {Icon} from './Marks'

const preference = 'axis:gantt:task-pane-width'
function savedWidth(fields:number) {
  try {
    const width = Number(localStorage.getItem(preference))
    if (Number.isFinite(width) && width >= 124) return width
    const legacy=Number(localStorage.getItem('axis:gantt:task-name-width'))
    if (Number.isFinite(legacy) && legacy>=124) return legacy+fields
  } catch { /* The automatic width also works without local storage. */ }
}

export function useTaskColumn(available:number, viewportHeight:number, gantt:boolean, toggleColumns:()=>void, fields:number) {
  const [width, setWidth] = useState(()=>savedWidth(fields))
  const [collapsed, collapse] = useState(false)
  const [preview, resize] = useState<number>()
  const drag = useRef<{id:number; x:number; width:number}|undefined>(undefined)
  const auto = available < 550 ? 136 : available < 790 ? 150 : available < 980 ? 161 : available < 1120 ? 172 : 186
  const max = Math.max(124, Math.min(680+fields, available-96))
  const min = Math.min(max,124+Math.min(84,fields))
  const clamp = (n:number) => Math.min(max, Math.max(min, Math.round(n)))
  const folded = gantt && collapsed
  const pane = clamp(preview ?? width ?? auto+fields)
  const name = !gantt ? auto : folded ? 34 : Math.min(pane, Math.max(
    width==null && preview==null ? auto : 124, pane-fields))

  function save(n?:number) {
    const next=n==null?undefined:clamp(n)
    setWidth(next)
    try {
      localStorage.removeItem('axis:gantt:task-name-width')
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
  </>
  const divider=(edge:number)=>gantt && !folded && <div role="separator" aria-label="任务信息区宽度" aria-orientation="vertical"
      className="axis-split" style={{height:viewportHeight,left:edge-5,width:10,right:'auto'}} tabIndex={0}
      aria-valuemin={min} aria-valuemax={max} aria-valuenow={pane}
      title="拖动调整任务信息区宽度，双击恢复默认"
      onPointerDown={e=>{
        if(!e.isPrimary||e.button!==0)return
        e.preventDefault()
        e.currentTarget.focus({preventScroll:true})
        e.currentTarget.setPointerCapture(e.pointerId)
        drag.current={id:e.pointerId,x:e.clientX,width:edge}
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
        } else if(e.key==='ArrowRight'||e.key==='ArrowLeft')save(pane+(e.key==='ArrowRight'?10:-10))
        else if(e.key==='Home')save()
        else return
        e.preventDefault()
        e.stopPropagation()
      }}/>
  return {name,folded,header,divider,pane}
}
