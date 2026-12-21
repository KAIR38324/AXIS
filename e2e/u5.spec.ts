import { test, expect } from './fixtures'

test('a parent preview reflects fixed dates and late replies never reopen a gesture', async ({page,w}) => {
  await w.open('gantt')
  const box = (await page.getByTestId('bar-P').boundingBox())!
  const x = box.x+box.width/2, y = box.y+box.height/2
  const tip = page.getByRole('tooltip')
  await page.mouse.move(x,y)
  await page.mouse.down()
  await page.mouse.move(x+72,y)
  await expect(tip).toContainText('固定')
  await expect(tip).toContainText('12/10')
  const gate = w.hold('preview')
  try {
    await page.mouse.move(x-48,y)
    await gate.pending
    await page.keyboard.press('Escape')
  } finally { gate.release() }
  await page.mouse.up()
  expect((await w.call('get',{id:'T2'})).end).toBe('2026-12-06')
  await expect(tip).toHaveCount(0)
})

test('a second drag that returns to the original cell releases without a write', async ({page,w}) => {
  await w.open('gantt')
  const original = await w.call('get',{id:'T2'})
  const box = (await page.getByTestId('bar-T2').boundingBox())!
  await page.mouse.move(box.x+14,box.y+8)
  await page.mouse.down()
  await page.mouse.move(box.x+62,box.y+8)
  await page.mouse.move(box.x+15,box.y+8)
  await page.mouse.up()
  expect((await w.call('get',{id:'T2'})).revision).toBe(original.revision)
  await expect(page.getByRole('tooltip')).toHaveCount(0)
})

test('a completed bar explains its lock, and a change task brings the project below 100%',async({page,w})=>{
  await w.open('gantt')
  const done=page.getByTestId('bar-DONE')
  await expect(done).toHaveAttribute('aria-disabled','true')
  await done.hover()
  await expect(page.getByRole('tooltip')).toContainText('排期已锁定',{timeout:2400})
  const project=await w.call('project.create',{name:'样机复核'})
  const task=async(name:string)=>w.call('task.create',{parent:project.id,name,start:'2026-12-12',end:'2026-12-15'})
  for(let i=0;i<4;i++) {
    const item=await task('初版 '+i)
    await w.call('complete',{id:item.id})
  }
  const progress=async()=>(await w.call('rollup',{id:project.id})).progress
  expect(await progress()).toBe(100)
  await task('变更复核')
  expect(await progress()).toBe(80)
})

test('u5 move, reverse, cancel, undo and redo', async ({ page, w }) => {
  await w.open('gantt')
  await expect(page.getByTestId('bar-T2')).toBeVisible()
  expect(await w.drag('T2',3,'reverse-cancel')).toMatchObject({tips:1,writes:0})
  await expect(page.getByRole('tooltip')).toHaveCount(0)
  expect(await w.drag('T2',3,'drop')).toMatchObject({tips:1,writes:1,delta:4,end:'2026-12-09'})
  const task = () => w.call('get', {id:'T2'})
  await page.keyboard.press('Control+z')
  await expect.poll(task).toMatchObject({end:'2026-12-06'})
  await page.keyboard.press('Control+Shift+z')
  await expect.poll(task).toMatchObject({end:'2026-12-09'})
  await expect(page.getByTestId('row-T2')).toContainText('+4 天')
})

test('one persistent tooltip, exact threshold and pointer cancellation', async ({ page, w }, info) => {
  for (const width of [1440, 985]) {
    await page.setViewportSize({ width, height: width === 985 ? 889 : 900 })
    await page.emulateMedia({reducedMotion:width === 985 ? 'reduce' : 'no-preference'})
    await w.open('gantt')
    const bar = page.getByTestId('bar-T2')
    const box = (await bar.boundingBox())!
    const step = Number(await page.getByTestId('axis').getAttribute('data-day-width'))
    const x = box.x + box.width / 2, y = box.y + box.height / 2
    const tip = page.getByRole('tooltip')
    await page.mouse.move(x,y)
    await page.mouse.down()
    await page.mouse.move(x + .12*step, y)
    await expect(tip).toHaveCount(0)
    await page.mouse.move(x + .25*step,y)
    await expect(tip).toHaveCount(1)
    const original = await tip.elementHandle()
    for (const delta of [1, 3, -1, 0, 3]) {
      await page.mouse.move(x + step * delta,y,{steps:4})
      await expect(tip).toHaveCount(1)
      expect(await tip.evaluate((el,first)=>el===first,original)).toBe(true)
      await expect(tip).toContainText('12/0' + (6 + delta))
      expect(Math.abs((await bar.boundingBox())!.x - box.x - step*delta)).toBeLessThan(1)
    }
    await expect(tip).toContainText('+4 天')
    await expect(tip).toContainText('3 天')
    await expect(page.getByTestId('row-T2')).toContainText('+1 天')
    expect(await tip.evaluate(el => el.getAnimations().length)).toBe(0)
    await page.screenshot({path:info.outputPath('u5-'+width+'.png')})
    await bar.dispatchEvent('pointercancel', {pointerId:1})
    await page.mouse.up()
    await expect(tip).toHaveCount(0)
    expect((await w.call('get',{id:'T2'})).end).toBe('2026-12-06')
  }
})

test('real handles, keyboard dates and focus, failed write rollback', async ({page,w})=>{
  await w.open('gantt')
  const bar = page.getByTestId('bar-T2')
  const task = () => w.call('get',{id:'T2'})
  const step = Number(await page.getByTestId('axis').getAttribute('data-day-width'))
  for (const edge of ['l','r']) {
    const handle = bar.locator('[data-edge='+edge+']')
    await expect(handle).toHaveCSS('width','7px')
    const box = (await handle.boundingBox())!
    await page.mouse.move(box.x+3, box.y+8)
    await page.mouse.down()
    await page.mouse.move(box.x+3 + step*(edge==='l'?-1:1), box.y+8)
    await page.mouse.up()
    await expect(bar).toHaveAttribute('aria-label',new RegExp(edge==='l'?'12-03':'12-07'))
  }
  await expect.poll(task).toMatchObject({start:'2026-12-03',end:'2026-12-07'})
  await bar.press('Shift+ArrowLeft')
  await expect(bar).toHaveAttribute('data-end','2026-12-06')
  await bar.press('ArrowRight')
  await expect(bar).toHaveAttribute('data-end','2026-12-07')
  await expect(bar).toBeFocused()
  await page.evaluate(()=>{
    const ipc = window as unknown as {axisDispatch(r:{op:string}): Promise<unknown>}
    const send = ipc.axisDispatch
    ipc.axisDispatch = async r => {
      if (r.op === 'shift') throw new Error('test offline')
      return send(r)
    }
  })
  expect(await w.drag('T2',2,'drop')).toMatchObject({writes:0,end:'2026-12-07'})
  await expect(page.getByRole('alert')).toBeVisible()
  await expect(page.getByRole('tooltip')).toHaveCount(0)
})

test('short bar can move, bound milestone requires confirmation', async ({ page, w }) => {
  await w.open('month')
  await expect(page.getByTestId('bar-ONE').locator('[data-edge]')).toHaveCount(0)
  expect(await w.drag('ONE',1,'drop')).toMatchObject({tips:1,writes:1})
  const before = await w.call('get',{id:'MB'})
  await page.getByTestId('bar-MB').press('ArrowRight')
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('解除绑定')
  await dialog.getByText('取消').click()
  expect((await w.call('get',{id:'MB'})).bind).toBe(before.bind)
  await page.getByTestId('bar-MB').press('ArrowRight')
  await dialog.getByRole('button',{name:'解除绑定并移动'}).click()
  await expect.poll(async ()=>(await w.call('get',{id:'MB'})).end).toBe('2026-12-07')
  expect((await w.call('get',{id:'T2'})).end).toBe('2026-12-06')
})
