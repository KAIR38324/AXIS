import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'

export async function connectMcp(exe, profile, grant) {
  const child=spawn(exe,['--mcp'],{cwd:profile,windowsHide:true,stdio:['pipe','pipe','ignore'],
    env:{...process.env,LOCALAPPDATA:profile,AXIS_CHANNEL:grant.channel,AXIS_TOKEN:grant.token}})
  const lines=createInterface({input:child.stdout})[Symbol.asyncIterator]()
  let id=0
  async function rpc(method,params) {
    child.stdin.write(JSON.stringify({jsonrpc:'2.0',method,id:++id,params})+'\n')
    const timer=setTimeout(()=>child.kill(),12000)
    try{
      const line=await lines.next()
      if(line.done)throw new Error('MCP channel closed')
      const reply=JSON.parse(line.value)
      if(reply.id!==id || reply.error)throw new Error('MCP error '+reply.error?.code)
      return reply.result
    } finally {clearTimeout(timer)}
  }
  const stop=()=>{ if(child.exitCode===null)child.stdin.end() }
  try {
    await rpc('initialize',{protocolVersion:'2025-06-18',capabilities:{},clientInfo:{name:'axis-qa',version:'1'}})
    child.stdin.write(JSON.stringify({jsonrpc:'2.0',method:'notifications/initialized'})+'\n')
    return {child,stop,ask:async(name,args)=>(await rpc('tools/call',{name,arguments:args})).structuredContent}
  }catch(e){stop();throw e}
}
