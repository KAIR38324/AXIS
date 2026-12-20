import {useEffect,useRef,useState,type ReactElement,type KeyboardEvent,type ClipboardEvent} from 'react'
import {request} from './Calendar'
import type {Data} from './bridge'
import {attach,change,flush,acceptRevision,savedRevision,adoptCopy} from './SaveQueue'
import type {Task,Project} from './TaskTree'
import {Icon} from './Marks'
import './editor.css'

type Block=Data&{type:string;text?:string;checked?:boolean;target?:string;rows?:string[][];children?:Block[];name?:string}
type FileRef={ref:string;name:string;mode:string;available:boolean}
type Doc={blocks:Block[];revision:number;text:string}
type Props={id:string;projects?:Project[];navigate?:(id:string)=>void;back?:()=>void;match?:number}
const tools=[['heading','标题'],['paragraph','段落'],['list','列表'],['checkbox','清单'],['quote','引用'],['code','代码'],['table','表格'],['divider','分隔线']]
const md:Record<string,string>={'#':'heading','##':'heading','-':'list','*':'list','>':'quote','[]':'checkbox','- [ ]':'checkbox','```':'code','---':'divider'}
const empty=():Block=>({type:'paragraph',text:''})
const editable=(b:Block)=>!['table','divider','mention','image','attachment'].includes(b.type)
function fileData(file:File):Promise<string>{
  return new Promise((resolve,reject)=>{
    const reader=new FileReader()
    reader.onerror=()=>reject(new Error('文件读取失败'))
    reader.onload=()=>resolve(String(reader.result).split(',')[1])
    reader.readAsDataURL(file)
  })
}
function Picture({id,target,name}:{id:string;target:string;name:string}) {
  const [url,set]=useState('')
  useEffect(()=>{
    let live=true
    void request('attachment.image',{id,ref:target}).then(r=>{if(live)set(String(r.url))}).catch(()=>{})
    return ()=>{live=false}
  },[id,target])
  return url?<img src={url} alt={name}/>:<span>{name} · 暂无预览</span>
}
// Keep composition and selection in the browser. Only plain text enters
// editable nodes, never markup from a file, the clipboard or a saved record.
function Text({value,change,focus,keys,paste,first,tag='div'}:{
  value:string;change:(s:string)=>void;focus?:()=>void;keys?:(e:KeyboardEvent<HTMLElement>)=>void
  paste?:(e:ClipboardEvent<HTMLElement>)=>void;first?:boolean;tag?:'div'|'h2'|'blockquote'|'pre'|'td'
}){
  const Tag=tag
  return <Tag ref={(el:HTMLElement|null)=>{if(el&&el.innerText!==value&&document.activeElement!==el)el.innerText=value}}
    contentEditable="plaintext-only" suppressContentEditableWarning data-testid={first?'body':undefined}
    onFocus={focus} onKeyDown={keys} onPaste={paste} onInput={e=>change(e.currentTarget.innerText)}/>
}

export function Editor({id,projects=[],back,navigate,match}:Props):ReactElement{
  const [blocks,show]=useState<Block[]>([])
  const content=useRef<Block[]>([])
  const [files,list]=useState<FileRef[]>([])
  const [tree,load]=useState<Task[]>([])
  const [refs,refer]=useState<string[]>([])
  const [message,notify]=useState('正在打开…')
  const [error,fail]=useState('')
  const [latest,review]=useState<Doc>()
  const [mention,find]=useState<string>()
  const [action,link]=useState<string>()
  const [path,setPath]=useState('')
  const [working,wait]=useState(false)
  const [jump,search]=useState('')
  const [focusIndex,focus]=useState(-1)
  const selected=useRef(0)
  const sheet=useRef<HTMLDivElement>(null)
  const saved=(text:string,isError=false)=>{notify(isError?'尚未保存':text);fail(isError?text:'')}
  const draft=message==='保存中…'||message==='尚未保存'||working
  useEffect(()=>{
    let live=true,detach=()=>{}
    async function init(){
      const [doc,rows,from,attachments]=await Promise.all([request('document.get',{id}),request('tree.list'),
        request('reference.list',{id}),request('attachment.list',{id})])
      if(!live)return
      const b=doc.blocks as Block[]
      const initial=b.length?b:[empty()]
      content.current=initial;show(initial)
      load([...projects.map(p=>({...p,kind:'project',project:p.id})),...rows.rows as Task[]])
      refer(from.from as string[]);list(attachments.items as FileRef[])
      detach=attach(id,Number(doc.revision),saved);notify('已保存')
    }
    void init().catch(e=>fail(e.message))
    const settle=()=>{void flush(id).catch(()=>{})}
    window.addEventListener('blur',settle)
    document.addEventListener('visibilitychange',settle)
    return ()=>{live=false;detach();window.removeEventListener('blur',settle);document.removeEventListener('visibilitychange',settle)}
  },[id])
  useEffect(()=>{
    if(focusIndex<0)return
    const el=sheet.current?.querySelector<HTMLElement>('[data-block="'+focusIndex+'"] [contenteditable]')
    if(el){el.focus();const range=document.createRange();range.selectNodeContents(el);range.collapse(false)
      const sel=window.getSelection();sel?.removeAllRanges();sel?.addRange(range)}
    focus(-1)
  },[focusIndex,blocks])
  const title=(key:string)=>tree.find(t=>t.id===key)?.name??'引用不可用'
  function update(next:Block[],index?:number){
    if(!next.length)next=[empty()]
    content.current=next;show(next);change(id,next)
    if(index!=null){selected.current=index;focus(index)}
  }
  function patch(i:number,data:Data){update(content.current.map((b,k)=>i===k?{...b,...data}:b))}
  function insert(block:Block,force=false){
    const next=content.current.slice()
    let i=Math.min(selected.current,next.length-1)
    if(!force&&(next[i]?.text||next[i]?.children||next[i]?.type!=='paragraph'))i++
    next.splice(i,force||next[i]?.type==='paragraph'&&!next[i].text&&!next[i].children?1:0,block)
    if(!editable(block)&&i===next.length-1)next.push(empty())
    update(next,block.type==='divider'||block.type==='mention'||block.type==='image'?i+1:i)
  }
  function add(type:string){
    insert(type==='checkbox'?{type,checked:false}:type==='table'?{type,rows:[['',''],['','']]}:{type})
  }
  function remove(i:number){update(content.current.filter((_,k)=>k!==i),Math.max(i-1,0))}
  function keys(e:KeyboardEvent<HTMLElement>,i:number){
    if(e.nativeEvent.isComposing)return
    const b=content.current[i],text=e.currentTarget.innerText
    if(e.key==='@'){e.preventDefault();find('');return}
    if(e.key==='Backspace'&&!text&&!b.children&&content.current.length>1){e.preventDefault();remove(i);return}
    if((e.key==='Enter'||e.key===' ')&&b.type==='paragraph'){
      const token=Object.keys(md).find(k=>text===k||text.startsWith(k+' '))
      if(token){
        e.preventDefault()
        const type=md[token]
        insert({type,text:text.slice(token.length).trimStart(),...(type==='checkbox'?{checked:false}:{})},true)
        return
      }
    }
    if(e.key==='Enter'&&!e.shiftKey&&b.type!=='code'){
      e.preventDefault()
      const next=content.current.slice(),sel=window.getSelection()
      const cursor=sel?.anchorNode?.nodeType===Node.TEXT_NODE?sel.anchorOffset:text.length
      next[i]={...b,text:text.slice(0,cursor)}
      next.splice(i+1,0,{...empty(),text:text.slice(cursor)})
      update(next,i+1)
    }
  }
  async function go(target:string){
    if(working)return
    try{await flush(id);navigate?.(target)}catch{/* queue keeps the draft */}
  }
  async function reloadFiles(){
    const reply=await request('attachment.list',{id})
    list(reply.items as FileRef[])
  }
  async function fileOp(op:string,args:Data){
    await flush(id)
    const result=await request(op,{id,...args,revision:savedRevision(id)})
    acceptRevision(id,Number(result.revision))
    await reloadFiles()
    return result
  }
  async function process(action:()=>Promise<void>){
    if(working)return
    wait(true);fail('')
    try{await action()}catch(e){fail((e as Error).message)}finally{wait(false)}
  }
  function addFiles(items:File[]){
    void process(async()=>{
      for(const file of items){
        if(file.size>36*1024*1024)throw new Error('大文件请通过「选择文件」直接托管。')
        const name=file.name||'截图.png'
        const result=await fileOp('attachment.import',{name,bytes:await fileData(file)})
        if(/^image\/(png|webp|jpeg)$/.test(file.type))insert({type:'image',target:String(result.ref),name})
      }
    })
  }
  function paste(e:ClipboardEvent<HTMLElement>){
    if(e.clipboardData.files.length){e.preventDefault();addFiles(Array.from(e.clipboardData.files))}
  }
  function preview(b:Block,i:number):ReactElement {
    if(b.type==='mention'&&b.target)return <button key={i} className="mention" onClick={()=>void go(b.target!)}>@{title(b.target)}</button>
    if(b.type==='image'&&b.target)return <Picture key={i} id={id} name={b.name??'图片'} target={b.target}/>
    if(b.type==='attachment')return <span key={i}>{files.find(f=>f.ref===b.target)?.name??'附件不可用'}</span>
    return <span key={i}>{b.text??b.url as string}{b.children?.map(preview)}</span>
  }
  const active=tree.find(t=>t.id===id)
  const matches=(q:string)=>tree.filter(t=>!t.deleted&&!t.archived&&t.id!==id&&t.name.toLowerCase().includes(q.toLowerCase()))
  const name=(t:Task)=>t.kind==='project'?t.name:title(t.project)+' / '+t.name
  return <section className="editor" data-testid={'editor-'+id} data-importing={working?'':undefined}
    onDragOver={e=>{if(e.dataTransfer.types.includes('Files'))e.preventDefault()}}
    onDrop={e=>{e.preventDefault();if(e.dataTransfer.files.length)addFiles(Array.from(e.dataTransfer.files))}}
    onBlur={e=>{if((e.target as HTMLElement).isContentEditable)void flush(id).catch(()=>{})}}>
    {draft&&<input type="hidden" data-axis-draft="" value="正文"/>}
    <header><button onClick={back} disabled={working}>‹ 返回详情</button>
      <span>{active&&name(active)}</span><small aria-live="polite">{message}</small></header>
    {error&&<div role="alert">{error}
      <button onClick={()=>void flush(id).catch(()=>{})}>重试</button>
      {message==='尚未保存'&&<button onClick={()=>void request('document.get',{id}).then(r=>review(r as Doc)).catch(e=>fail(e.message))}>查看最新正文</button>}
      {latest&&<div><pre>{latest.text||'正文为空'}</pre><button onClick={()=>{
        acceptRevision(id,latest.revision);review(undefined);void flush(id).catch(()=>{})
      }}>保留我的版本</button>
        <button onClick={()=>void process(async()=>{
          await adoptCopy(id,latest.revision)
          content.current=latest.blocks.length?latest.blocks:[empty()]
          show(content.current);review(undefined);selected.current=0
        })}>采用最新正文</button></div>}
    </div>}
    {!!blocks.length&&<div className="page-layout">
      <nav><input type="search" aria-label="切换页面" value={jump} placeholder="切换页面" onChange={e=>search(e.target.value)}/>
        {matches(jump).slice(0,80).map(t=><button key={t.id} data-testid={'open-'+t.id} title={name(t)}
          onClick={()=>void go(t.id)}>{name(t)}</button>)}</nav>
      <main><div className="page-content" ref={sheet}>
        <h1>{active?.name}</h1>
        <div className="format-tools" role="toolbar" aria-label="正文工具">
          {tools.map(([key,label])=><button key={key} onClick={()=>add(key)}>{label}</button>)}
          <button aria-label="引用对象" onClick={()=>find('')}>@</button>
          {mention!=null&&<div className="mention-search">
            <input autoFocus aria-label="查找引用" placeholder="搜索标题" value={mention} onChange={e=>find(e.target.value)}
              onKeyDown={e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();find(undefined)}}}/>
            <button onClick={()=>find(undefined)}>取消</button>
            {matches(mention).slice(0,30).map(t=><button key={t.id} data-testid={'mention-'+t.id}
              onClick={()=>{insert({type:'mention',target:t.id});find(undefined)}}>{name(t)}</button>)}
          </div>}
        </div>
        <div className="body-blocks">
        {blocks.map((b,i)=><div key={i+'-'+b.type} data-block={i} data-match={match===i?'':undefined}
          ref={el=>{if(el&&match===i&&message==='已保存')el.scrollIntoView({block:'nearest'})}} className={'body-block '+b.type}>
          {b.type==='checkbox'&&<input aria-label="正文勾选" type="checkbox" checked={!!b.checked} onChange={e=>patch(i,{checked:e.target.checked})}/>}
          {b.type==='list'&&<span>•</span>}
          {b.type==='divider'?<hr/>:b.type==='table'?<div className="doc-table">
            <table><tbody>{b.rows?.map((cells,r)=><tr key={r}>{cells.map((text,c)=><Text key={c} tag="td" value={text}
              focus={()=>{selected.current=i}} change={v=>patch(i,{rows:b.rows!.map((row,k)=>k===r?row.map((s,j)=>j===c?v:s):row)})}/>)}</tr>)}</tbody></table>
            <button onClick={()=>patch(i,{rows:[...b.rows!,b.rows![0].map(()=>'')]})}>＋ 行</button>
            <button onClick={()=>patch(i,{rows:b.rows!.map(r=>[...r,''])})}>＋ 列</button>
          </div>:editable(b)?<>
            <Text tag={b.type==='heading'?'h2':b.type==='quote'?'blockquote':b.type==='code'?'pre':'div'}
              focus={()=>{selected.current=i}} keys={e=>keys(e,i)} value={b.text??''} paste={paste}
              first={i===blocks.findIndex(editable)} change={text=>patch(i,{text})}/>
            {b.children?.map(preview)}
          </>:preview(b,i)}
          <button aria-label={'删除内容块 '+(i+1)} className="remove-block" onClick={()=>remove(i)}><Icon id="close" size={13}/></button>
        </div>)}
        </div>
        <section className="editor-files">
          <h2>附件</h2>
          <button disabled={working} onClick={()=>void process(async()=>{
            const {path}=await request('file.pick')
            if(path)await fileOp('attachment.add',{path,mode:'managed'})
          })}>选择文件</button>
          <button onClick={()=>{link('');setPath('')}}>引用文件</button>
          <span>拖入文件或粘贴图片将托管到工作区</span>
          {action!=null&&<form onSubmit={e=>{e.preventDefault();void process(async()=>{
            if(action)await fileOp('attachment.relink',{ref:action,path})
            else await fileOp('attachment.add',{mode:'link',path})
            link(undefined)
          })}}>
            <input required aria-label="本地路径" placeholder="文件完整路径" value={path} onChange={e=>setPath(e.target.value)}/>
            <button type="button" onClick={()=>void process(async()=>{const r=await request('file.pick');if(r.path)setPath(String(r.path))})}>浏览</button>
            <button>确认引用</button><button type="button" onClick={()=>link(undefined)}>取消</button>
          </form>}
          {files.map(f=><div key={f.ref}><small>{f.mode==='managed'?'托管':'引用'}</small><span>{f.name}</span>
            {!f.available&&<small>文件缺失</small>}
            {f.mode==='link'&&<button onClick={()=>{link(f.ref);setPath('')}}>重新定位</button>}
            <button onClick={()=>void process(async()=>{await fileOp('attachment.remove',{ref:f.ref})})}>移除</button>
          </div>)}
        </section>
        {!!refs.length&&<section className="backlinks"><h2>反向引用</h2>{refs.map(key=>
          <button key={key} onClick={()=>void go(key)}>{title(key)}</button>)}</section>}
      </div></main>
    </div>}
  </section>
}
