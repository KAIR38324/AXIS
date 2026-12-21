import {test,expect} from './fixtures'

test('daily check leaves progress alone, completion removes only future time and reopen restores once',async({page,w},info)=>{
  await w.open('today')
  await page.getByTestId('daily-E').click()
  await expect(page.getByTestId('daily-E')).toBeChecked()
  expect(await w.call('get',{id:'E'})).toMatchObject({progress:0})
  await page.getByTestId('daily-E').locator('..').getByRole('button').click()
  const drawer=page.getByRole('dialog',{name:'任务详情'})
  await expect(drawer).toBeVisible()
  await drawer.getByLabel('追加记录').fill('供应商复核通过')
  await drawer.getByText('写入日志').click()
  await expect(drawer.getByText('供应商复核通过')).toBeVisible()
  await page.getByTestId('complete-E').click()
  await expect(page.getByTestId('reopen-E')).toBeVisible()
  expect(await w.call('daily',{id:'E',date:'2026-12-22'})).toMatchObject({min:0})
  await drawer.getByLabel('标题').scrollIntoViewIfNeeded()
  await page.screenshot({path:info.outputPath('w2-detail.png'),animations:'disabled'})
  await page.getByTestId('reopen-E').click()
  await expect(page.getByTestId('complete-E')).toBeVisible()
  expect(await w.call('daily',{id:'E',date:'2026-12-22'})).toMatchObject({min:80})
  await page.keyboard.press('Escape')
  await expect(drawer).toBeHidden()
  await expect(page.getByTestId('daily-E')).toBeChecked()
  await expect(page.getByLabel('清单日期')).toHaveValue('2026-12-21')
})

test('edit without implicit actual date, record dependency and follow it across projects',async({page,w})=>{
  await w.open('gantt')
  const name=page.getByTestId('row-E').locator('.task-name')
  await name.click()
  const d=page.getByRole('dialog')
  await d.getByLabel('完成百分比').fill('100')
  await d.getByLabel('完成百分比').press('Tab')
  await expect.poll(async()=>(await w.call('get',{id:'E'})).progress).toBe(100)
  expect((await w.call('get',{id:'E'})).actualEnd).toBeFalsy()
  await d.getByLabel('选择依赖任务').selectOption('B-task')
  await expect(d.getByTestId('jump-B-task')).toBeVisible()
  expect((await w.call('get',{id:'E'})).end).toBe('2026-12-23')
  await d.getByTestId('jump-B-task').click()
  await expect(d.getByLabel('标题')).toHaveValue(String((await w.call('get',{id:'B-task'})).name))
  await page.keyboard.press('Escape')
  await expect(name).toBeFocused()
})

test('bound milestone follows edge, records actual date and detaches independently',async({page,w})=>{
  await w.open('gantt')
  await page.getByTestId('row-MF').locator('.task-name').click()
  const d=page.getByRole('dialog')
  await d.getByLabel('绑定到任务').selectOption('E')
  await expect.poll(async()=>(await w.call('get',{id:'MF'})).end).toBe('2026-12-23')
  await d.getByLabel('实际完成日期').fill('2026-12-24')
  await d.getByLabel('实际完成日期').blur()
  await expect.poll(async()=>(await w.call('get',{id:'MF'})).actualEnd).toBe('2026-12-24')
  await d.getByText('解除绑定').click()
  await expect(d.getByLabel('绑定到任务')).toHaveValue('')
  expect((await w.call('get',{id:'MF'})).end).toBe('2026-12-23')
})

test('dependencies connect visible bars by request only, independent of schedule',async({page,w})=>{
  await w.open('gantt')
  const result=await w.call('dependency.set',{id:'E',target:'ONE'})
  expect(result.code).toBeUndefined()
  const links=page.getByTestId('dependency-links')
  await expect(links).toHaveCount(0)
  await page.getByRole('button',{name:'密度'}).click()
  await page.getByText('依赖连线').click()
  await expect(links.locator('path[data-from="ONE"][data-to="E"]')).toHaveCount(1)
})

test('only a dependency whose successor starts before its predecessor ends turns red',async({page,w})=>{
  await w.open('gantt')
  // N starts on the 22nd. E finishes on the 23rd and ONE on the 21st.
  for(const target of ['E','ONE']){
    expect((await w.call('dependency.set',{id:'N',target})).code).toBeUndefined()
  }
  await page.getByRole('button',{name:'密度'}).click()
  await page.getByText('依赖连线').click()
  const line=(from:string)=>page.locator(`path[data-from="${from}"][data-to="N"]`)
  const normal='rgb(133, 141, 169)'
  const red='rgb(203, 63, 69)'
  async function expectEdge(from:string,color:string){
    const path=line(from)
    await expect(path).toHaveAttribute('stroke-dasharray','4 4')
    await expect(path).toHaveCSS('stroke',color)
    await expect(path.locator('..').locator('path:not([data-from])')).toHaveCSS('stroke',color)
  }
  await expectEdge('E',red)
  await expectEdge('ONE',normal)
  expect((await w.call('shift',{ids:['E'],days:-1})).code).toBeUndefined()
  await expectEdge('E',normal) // Same day is allowed.
  expect((await w.call('shift',{ids:['N'],days:-1})).code).toBeUndefined()
  await expectEdge('E',red)
  await expectEdge('ONE',normal)
})
