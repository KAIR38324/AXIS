import type {Data} from './bridge'
import {request} from './Calendar'

type State={revision:number;pending?:Data[];writing?:Promise<void>;timer?:number;notify:(message:string,error?:boolean)=>void}
const queues=new Map<string,State>()
export function attach(id:string,revision:number,notify:State['notify']){
  const state:State={revision,notify}
  queues.set(id,state)
  return ()=>{if(queues.get(id)===state&&!state.pending&&!state.writing)queues.delete(id)}
}
export function change(id:string,blocks:Data[]){
  const state=queues.get(id)!
  state.pending=blocks
  state.notify('保存中…')
  clearTimeout(state.timer)
  state.timer=window.setTimeout(()=>{void flush(id).catch(()=>{})},250)
}
export function savedRevision(id:string){return queues.get(id)!.revision}
export function acceptRevision(id:string,n:number){queues.get(id)!.revision=n}
export async function adoptCopy(id:string,revision:number){
  const state=queues.get(id)!
  clearTimeout(state.timer)
  if(state.writing)await state.writing.catch(()=>{})
  await request('document.discard',{id,revision})
  state.pending=undefined
  state.revision=revision
  state.notify('已保存')
}

export function flush(id:string):Promise<void>{
  const state=queues.get(id)
  if(!state)return Promise.resolve()
  clearTimeout(state.timer)
  if(state.writing)return state.writing
  if(!state.pending)return Promise.resolve()
  async function drain(s:State){
    try{
      while(s.pending){
        const blocks=s.pending
        await request('document.stage',{id,version:1,blocks,revision:s.revision})
        if(s.pending!==blocks)continue
        const result=await request('document.flush')
        s.revision=Number(result.revision)
        if(s.pending===blocks)s.pending=undefined
      }
      s.notify('已保存')
    }catch(e){s.notify((e as Error).message,true);throw e}
    finally{s.writing=undefined}
  }
  state.writing=drain(state)
  return state.writing
}
