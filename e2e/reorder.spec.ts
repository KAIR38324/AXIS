import { test, expect } from './fixtures'

test('vertical bar movement reorders whole rows without changing dates', async ({page,w})=>{
  await page.setViewportSize({width:1440,height:960})
  await w.open('gantt')
  const row=(id:string)=>page.getByTestId('row-'+id)
  const before=await w.call('get',{id:'T2'})
  const bar=await page.getByTestId('bar-T2').boundingBox()
  const dest=await row('DONE').boundingBox()
  const x=bar!.x+bar!.width/2
  await page.mouse.move(x,bar!.y+bar!.height/2)
  await page.mouse.down()
  await page.mouse.move(x+4,dest!.y+dest!.height-6,{steps:6})
  await page.mouse.up()
  const below=async()=>(await row('T2').boundingBox())!.y>(await row('DONE').boundingBox())!.y
  await expect.poll(below).toBe(true)
  expect(await w.call('get',{id:'T2'})).toMatchObject({start:before.start,end:before.end,parent:before.parent})
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await row('T2').locator('.axis-values').dragTo(row('DONE').locator('.axis-values'),{targetPosition:{x:20,y:3}})
  await expect.poll(below).toBe(false)
  await page.keyboard.press('Control+z')
  await expect.poll(below).toBe(true)
})

test('moving a stage preserves its nested tasks and milestone when filtered',async({page,w})=>{
  await page.setViewportSize({width:1440,height:1120})
  await w.open('overview')
  const stage=async(name:string)=>String((await w.call('stage.create',{project:'A',name})).id)
  const a=await stage('计划确认'), b=await stage('验证交付')
  await w.call('tree.move',{id:'T2',parent:a})
  await w.call('tree.move',{id:'MB',parent:a})
  await w.call('task.create',{parent:b,name:'记录'})
  await page.getByRole('button',{name:'仅看未完成'}).click()
  const row=(id:string)=>page.getByTestId('row-'+id)
  const before=await w.call('get',{id:'T2'})
  await row(b).locator('.task-name').dragTo(row(a).locator('.task-name'),{targetPosition:{x:10,y:3}})
  await expect.poll(async()=>(await row(b).boundingBox())!.y<(await row(a).boundingBox())!.y).toBe(true)
  expect((await w.call('get',{id:'MB'})).parent).toBe(a)
  expect(await w.call('get',{id:'T2'})).toMatchObject({parent:a,start:before.start,end:before.end})
})

test('vertical drag cancels on Escape without changing or opening a task',async({page,w})=>{
  await w.open('gantt')
  const bar=(await page.getByTestId('bar-T2').boundingBox())!
  const x=bar.x+bar.width/2, y=bar.y+bar.height/2
  await page.mouse.move(x,y)
  await page.mouse.down()
  await page.mouse.move(x,y+58,{steps:6})
  await expect(page.locator('.axis-sheet')).toHaveAttribute('data-reordering','T2')
  await page.keyboard.press('Escape')
  await page.mouse.up()
  await expect(page.locator('[data-reordering],[data-placement],dialog[open]')).toHaveCount(0)
  await expect(page.getByTestId('bar-T2')).toHaveAttribute('data-end','2026-12-06')
})

test('overview project order survives reopening',async({page,w})=>{
  await page.setViewportSize({width:1440,height:1050})
  await w.open('mixTree')
  const a=page.getByTestId('project-A').locator('.task-name')
  const b=page.getByTestId('project-B').locator('.task-name')
  const above=async()=>(await b.boundingBox())!.y<(await a.boundingBox())!.y
  await b.dragTo(a,{targetPosition:{x:8,y:3}})
  await expect.poll(above).toBe(true)
  await w.open('mixTree')
  await expect.poll(above).toBe(true)
})
