import {useEffect,useRef,useState,type PointerEvent} from 'react'
import {Mark,marks} from './Marks'
import {request,SheetDialog} from './Calendar'
import type {Project} from './TaskTree'

const names=['启航','工作灯','档案','花期','星环','创作','新芽','目标','寄送','咖啡','游戏','方向']
type Crop={image:ImageBitmap;zoom:number;x:number;y:number}
function dimensions({image,zoom,x,y}:Crop){
  const ratio=1.92*zoom/Math.min(image.width,image.height)
  const w=image.width*ratio,h=image.height*ratio
  const limit=(pos:number,size:number)=>Math.min((size-192)/2,Math.max((192-size)/2,pos))
  return {w,h,x:limit(x,w),y:limit(y,h)}
}
export function ProjectIcon({icon,select,disabled=false,initial='launch'}:{
  icon:string;select:(icon:string)=>void;disabled?:boolean;initial?:string
}){
  const [crop,edit]=useState<Crop>()
  const [error,fail]=useState('')
  const canvas=useRef<HTMLCanvasElement>(null)
  const file=useRef<HTMLInputElement>(null)
  const dragging=useRef({x:0,y:0})
  useEffect(()=>()=>crop?.image.close(),[crop?.image])
  useEffect(()=>{
    const dialog=file.current?.closest('dialog')
    const reset=()=>{edit(undefined);fail('')}
    dialog?.addEventListener('close',reset)
    return ()=>dialog?.removeEventListener('close',reset)
  },[])
  useEffect(()=>{
    if(!canvas.current||!crop)return
    const ctx=canvas.current.getContext('2d')!
    const {w,h,x,y}=dimensions(crop)
    ctx.clearRect(0,0,192,192)
    ctx.imageSmoothingQuality='high'
    ctx.drawImage(crop.image,(192-w)/2+x,(192-h)/2+y,w,h)
  },[crop])
  async function pick(input:HTMLInputElement){
    const source=input.files?.[0];input.value=''
    if(!source)return
    try{
      if(!['image/png','image/jpeg','image/webp'].includes(source.type))throw Error()
      const image=await createImageBitmap(source)
      edit({image,zoom:100,x:0,y:0});fail('')
    }catch{fail('图片读取失败，请选择 PNG、JPG 或 WebP。')}
  }
  function pan(dx:number,dy:number){
    if(!crop)return
    const {x,y}=dimensions({...crop,x:crop.x+dx,y:crop.y+dy})
    edit({...crop,x,y})
  }
  const pos=(e:PointerEvent)=>({x:e.clientX,y:e.clientY})
  return <fieldset className="project-icon" disabled={disabled}>
    {crop?<div className="crop">
      <canvas ref={canvas} width={192} height={192} tabIndex={0} aria-label="移动裁切区域"
        onPointerDown={e=>{dragging.current=pos(e);e.currentTarget.setPointerCapture(e.pointerId)}}
        onPointerMove={e=>{if(!e.currentTarget.hasPointerCapture(e.pointerId))return
          pan(e.clientX-dragging.current.x,e.clientY-dragging.current.y);dragging.current=pos(e)}}
        onKeyDown={e=>{if(!e.key.startsWith('Arrow'))return;e.preventDefault()
          pan(e.key==='ArrowLeft'?-4:e.key==='ArrowRight'?4:0,e.key==='ArrowUp'?-4:e.key==='ArrowDown'?4:0)}}/>
      <label>缩放 {crop.zoom}%<input aria-label="图标缩放" type="range" min={100} max={300} value={crop.zoom}
        onChange={e=>{const zoom=+e.target.value;const {x,y}=dimensions({...crop,zoom});edit({...crop,zoom,x,y})}}/></label>
      <button type="button" onClick={()=>edit(undefined)}>取消裁切</button>
      <button type="button" onClick={()=>{select(canvas.current!.toDataURL('image/webp',.92));edit(undefined)}}>应用裁切</button>
    </div>:<>
      <div className="presets">{marks.map((id,i)=>
        <button type="button" key={id} aria-pressed={id===icon} aria-label={names[i]} title={names[i]}
          onClick={()=>select(id)}><Mark id={id} size={32}/></button>)}</div>
      <input type="file" hidden ref={file} accept="image/png,image/jpeg,image/webp" onChange={e=>void pick(e.target)}/>
      <button type="button" onClick={()=>file.current?.click()}>上传图片</button>
      <button type="button" onClick={()=>select(initial)}>恢复默认</button>
    </>}
    {error&&<p role="alert">{error}</p>}
  </fieldset>
}
export function ProjectSettings({project,initial,revision,close,inspect}:{project:Project;initial:string;revision?:number;close:()=>void;inspect:()=>void}){
  const [icon,select]=useState(project.icon)
  const [error,fail]=useState('')
  const [busy,wait]=useState(false)
  const [base]=useState(revision)
  return <SheetDialog title="项目属性" close={close} busy={busy}>
    <form onSubmit={async e=>{
      e.preventDefault()
      if(busy||e.currentTarget.querySelector('canvas'))return
      const form=new FormData(e.currentTarget)
      const priority=form.get('priority')
      wait(true)
      try{await request('project.edit',{id:project.id,name:String(form.get('name')).trim(),icon,...(priority?{priority}:{}),revision:base});close()}
      catch(e){fail((e as Error).message);wait(false)}
    }}>
      <div className="personal-line"><Mark id={icon} size={46}/>
        <label>项目名称<input required name="name" defaultValue={project.name}/></label>
        <label>优先级<select name="priority" defaultValue={project.priority??''}>
          <option disabled value="">未指定</option><option value="high">高</option><option value="medium">中</option><option value="low">低</option>
        </select></label></div>
      <ProjectIcon icon={icon} select={select} disabled={busy} initial={initial}/>
      {error&&<p role="alert">{error}</p>}
      <div className="form-actions"><button type="button" onClick={inspect}>更多属性</button>
        <button type="button" onClick={close}>取消</button><button className="primary" disabled={busy}>保存项目</button></div>
    </form>
  </SheetDialog>
}
