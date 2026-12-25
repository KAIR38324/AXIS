import {QuickDate} from './QuickDate'
import {useEffect,useState,type ReactElement,type FormEvent} from 'react'
import {request,SheetDialog} from './Calendar'
import {subscribe,type Data} from './bridge'
import {Icon} from './Marks'
import './properties.css'

type Option={id:string;name:string;color?:string;archived?:boolean}
export type Field={id:string;name:string;type:string;inherit?:boolean;options:Option[];project?:string}
type Value={source?:string;raw?:unknown;value?:unknown}
const types:Record<string,string>={text:'文本',number:'数字',percent:'百分比',single:'单选',multi:'多选',date:'日期',checkbox:'勾选',member:'成员',link:'链接',attachment:'附件'}
const blank:Field={id:'',name:'',type:'text',options:[]}
const palette=['#5851e4','#149b89','#df8029','#387bda','#b1539e','#707792']
export function useFields(projects:string[]){
  const [defs,set]=useState<Field[]>([])
  const signature=JSON.stringify(projects)
  useEffect(()=>{
    let token=0
    async function load(){
      const stamp=++token
      try{
        const lists=await Promise.all(projects.map(project=>request('field.list',{project})))
        const fields=lists.flatMap(d=>d.fields as Field[])
        if(stamp===token)set([...new Map(fields.map(f=>[f.id,f])).values()])
      }catch{if(stamp===token)set([])}
    }
    void load();const off=subscribe(load)
    return ()=>{++token;off()}
  },[signature])
  return defs
}
export function FieldForm({field=blank,project,close}:{field?:Field;project:string;close:()=>void}){
  const [kind,type]=useState(field.type)
  const [options,edit]=useState(field.options.filter(o=>!o.archived))
  const [error,fail]=useState('')
  const [busy,wait]=useState(false)
  const [preview,check]=useState<Data>()
  const choice=kind==='single'||kind==='multi'
  async function submit(e:FormEvent<HTMLFormElement>){
    e.preventDefault()
    const data=new FormData(e.currentTarget)
    const common={name:String(data.get('name')).trim(),inherit:data.has('inherit'),options:choice?options:[]}
    wait(true);fail('')
    try{
      if(!field.id)await request('field.define',{...common,type:kind,...(data.has('global')?{}:{project})})
      else if(kind===field.type)await request('field.edit',{field:field.id,...common})
      else{
        const result=await request('field.convert',{field:field.id,type:kind,options:common.options,...(preview?{confirm:preview.preview}:{})})
        if(!preview){check(result);return}
      }
      close()
    }catch(e){fail((e as Error).message);check(undefined)}finally{wait(false)}
  }
  return <SheetDialog title="字段设置" close={close} busy={busy}>
    <form onSubmit={submit}>
      <div className="personal-line">
        <label>字段名称<input required name="name" autoFocus defaultValue={field.name} disabled={kind!==field.type&&!!field.id}/></label>
        <label>字段类型<select value={kind} onChange={e=>{type(e.target.value);check(undefined)}}>
          {Object.entries(types).map(([id,title])=><option key={id} value={id}>{title}</option>)}
        </select></label>
      </div>
      {!field.id&&<label className="switch-field"><input name="global" type="checkbox"/>所有项目可用</label>}
      <label className="switch-field"><input type="checkbox" name="inherit" defaultChecked={field.inherit} disabled={!!field.id&&kind!==field.type}/>允许继承</label>
      {choice&&<>
        {options.map((o,i)=><div key={o.id} className="personal-line">
          <input aria-label={'选项颜色 '+(i+1)} type="color" value={o.color??palette[i%6]} onChange={e=>{
            edit(options.map(x=>x===o?{...o,color:e.target.value}:x));check(undefined)
          }}/>
          <input required aria-label={'选项名称 '+(i+1)} value={o.name} onChange={e=>{
            edit(options.map(x=>x===o?{...o,name:e.target.value}:x));check(undefined)
          }}/>
          <button type="button" aria-label="移除选项" onClick={()=>{edit(options.filter(x=>x!==o));check(undefined)}}><Icon id="close"/></button>
        </div>)}
        <button type="button" onClick={()=>{edit([...options,{id:crypto.randomUUID(),name:'',color:palette[options.length%6]}]);check(undefined)}}>＋ 新增选项</button>
      </>}
      {preview&&<p>涉及 {(preview.affected as string[]).length} 条，无法转换 {(preview.invalid as string[]).length} 条。</p>}
      {error&&<p role="alert">{error}</p>}
      <div className="form-actions">
        {field.id&&<button type="button" onClick={async()=>{try{await request('field.archive',{field:field.id});close()}catch(e){fail((e as Error).message)}}}>归档字段</button>}
        <button type="button" onClick={close}>取消</button>
        <button className="primary" disabled={busy||!!(preview?.invalid as string[]|undefined)?.length}>
          {field.id&&kind!==field.type?(preview?'确认转换':'预览转换'):'保存字段'}</button>
      </div>
    </form>
  </SheetDialog>
}
function Input({def,raw,files,set}:{def:Field;raw:unknown;files:Data[];set:(value:unknown)=>void}){
  const type=def.type,label=def.name
  const options=def.options.filter(o=>!o.archived)
  if(type==='single'||type==='attachment')return <select aria-label={label} value={String(raw??'')} onChange={e=>set(e.target.value||null)}>
    <option value="">未设置</option>
    {type==='single'?options.map(o=><option key={o.id} value={o.id}>{o.name}</option>):
      files.map(f=><option key={String(f.ref)} value={String(f.ref)}>{String(f.name)}</option>)}
  </select>
  if(type==='multi'){
    const selected=(raw??[]) as string[]
    return <div>{options.map(o=><button key={o.id} aria-pressed={selected.includes(o.id)}
      onClick={()=>set(selected.includes(o.id)?selected.filter(id=>id!==o.id):[...selected,o.id])}>{o.name}</button>)}</div>
  }
  if(type==='checkbox')return <input aria-label={label} type="checkbox" checked={raw===true} ref={el=>{if(el)el.indeterminate=raw==null}} onChange={e=>set(e.target.checked)}/>
  if(type==='date')return <QuickDate compact label={label} start="" end="" value={String(raw??'')} change={v=>set(v||null)}/>
  const numeric=type==='percent'||type==='number'
  const value=type==='link'?(raw as Data)?.url:raw
  return <input aria-label={label} type={numeric?'number':type==='link'?'url':'text'}
    min={type==='percent'?0:undefined} max={type==='percent'?100:undefined} step={numeric?'any':undefined} key={String(value)}
    defaultValue={String(value??'')} placeholder="未设置" onBlur={e=>{
      const text=e.target.value
      if(text===String(value??''))return
      if(!e.target.validity.valid){e.target.reportValidity();return}
      set(text===''?null:numeric?+text:type==='link'?{url:text}:text)
    }}/>
}
export function Properties({id,project,kind='task',match,stage,dirty}:{stage?:(field:string,args:Data)=>void;dirty?:boolean;id:string;project?:string;kind?:string;match?:string}):ReactElement{
  const defs=useFields([project??id])
  const [editing,edit]=useState<Field>()
  const [values,show]=useState<Record<string,Value>>({})
  const [files,list]=useState<Data[]>([])
  const [note,say]=useState('')
  const [error,fail]=useState('')
  useEffect(()=>{
    let live=true
    const fields=['priority','manualColor',...defs.map(d=>d.id)]
    void Promise.all(fields.map(async field=>[field,await request('value.get',{id,field})]))
      .then(data=>{if(live)show(Object.fromEntries(data))}).catch(e=>{if(live)fail(e.message)})
    if(defs.some(d=>d.type==='attachment'))void request('attachment.list',{id}).then(r=>{if(live)list(r.items as Data[])}).catch(e=>fail(e.message))
    return ()=>{live=false}
  },[id,defs])
  async function save(field:string,args:Data){
    fail('')
    if(stage){
      stage(field,args)
      show(old=>({...old,[field]:{raw:args.value,value:args.value,source:args.value==null?undefined:id}}))
      return
    }
    try{await request('value.set',{id,field,...args})}catch(e){fail((e as Error).message)}
  }
  return <section className="properties">
    <div className="day-title"><h2>属性</h2><button disabled={dirty} onClick={()=>edit(blank)}>＋ <span>添加属性</span></button></div>
    {defs.map(f=>{
      const v=values[f.id]
      return <div className="property" key={f.id} data-match={match===f.id?'':undefined}
        ref={el=>{if(el&&match===f.id)el.scrollIntoView({block:'nearest'})}}>
        <button disabled={dirty} title="编辑字段" onClick={()=>edit(f)}>{f.name}</button>
        {v&&<Input def={f} raw={v.raw} files={files} set={value=>void save(f.id,{value})}/>}
        <div>{f.inherit&&<button title={v?.source??''} onClick={()=>void save(f.id,{inherit:true})}>{v?.source&&v.source!==id?'已继承':'继承'}</button>}
          <button onClick={()=>void save(f.id,{value:null})}>清空</button></div>
      </div>
    })}
    <div className="property"><span>条目颜色</span><input aria-label="指定颜色" type="color" value={String(values.manualColor?.raw??'#5b57e9')}
      onChange={e=>void save('manualColor',{value:e.target.value})}/><button onClick={()=>void save('manualColor',{value:null})}>跟随视图</button></div>
    {kind==='task'&&<div className="property"><span>优先级来源</span>
      <span>{values.priority?.source===id?'本项':values.priority?.source?'继承 · '+values.priority.value:'未设置'}</span>
      <div><button onClick={()=>void save('priority',{inherit:true})}>继承</button><button onClick={()=>void save('priority',{value:null})}>清空</button></div></div>}
    {kind!=='milestone'&&<button className="template-save" disabled={dirty} onClick={()=>void request('template.save',{source:id}).then(()=>say('模板已保存')).catch(e=>fail(e.message))}>保存为模板</button>}
    <small role="status">{note}</small>{error&&<p role="alert">{error}</p>}
    {editing&&<FieldForm project={project??id} field={editing} close={()=>edit(undefined)}/>}
  </section>
}
