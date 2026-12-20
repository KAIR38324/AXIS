import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { connectMcp } from './desktop.mjs'

const [exe,profile]=process.argv.slice(2)
const {grant,id}=JSON.parse(readFileSync(0,'utf8'))
const client=await connectMcp(exe,profile,grant)
try{
  const item=await client.ask('get',{id})
  assert.equal(item.id,id)
  const timer=await client.ask('timer_resumeCheck',{})
  assert.equal(timer.id,id)
  assert.equal(timer.state,'running')
  console.log(JSON.stringify({state:timer.state,read:item.id===id}))
}finally{client.stop()}
