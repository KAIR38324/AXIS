import {test,expect} from './fixtures'

test('empty workspace stays empty until explicit demo import, one click only',async({page,w})=>{
  await page.addInitScript(()=>{
    const host=window as unknown as {axisDispatch:(req:{op:string})=>Promise<{data:unknown,events:unknown[]}>}
    const send=host.axisDispatch
    host.axisDispatch=async req=>{
      const result=await send(req)
      if(req.op==='tree.list'){
        const catalog=result.data as {projects:Array<{name:string}>}
        result.data={...catalog,projects:catalog.projects.filter(p=>p.name==='样机交付演练'),sets:[]}
      }
      return result
    }
  })
  await w.open('gantt')
  const entry=page.getByRole('button',{name:'导入示范项目',exact:true})
  await expect(entry).toBeVisible()
  await expect(page.getByRole('button',{name:'样机交付演练'})).toHaveCount(0)
  await entry.click()
  await expect(page.getByRole('button',{name:'样机交付演练'})).toHaveCount(1)
  await expect(page.locator('.axis-footer')).toContainText('20 项任务')
  await expect(page.locator('.axis-group')).toHaveCount(3)
  await expect(page.locator('[data-phase="1"] .plan-fill').first()).toBeVisible()
  await expect(page.getByTestId('dependency-links').locator('path[data-from]').first()).toHaveAttribute('stroke-dasharray','4 4')
  await expect(page.getByTestId('side')).toBeVisible()
  await page.reload()
  await expect(page.getByRole('button',{name:'样机交付演练'})).toHaveCount(1)
})
for (const origin of ['row','tail'])test('draw '+origin+' dependency, cancel, persist and show dashed arrow',async({page,w})=>{
  await page.setViewportSize({width:1440,height:900})
  await w.open('gantt')
  const row=page.getByTestId('row-T2')
  await expect(row).toBeVisible()
  const source=page.getByTestId('link-'+origin+'-T2')
  const target=page.getByTestId('bar-DONE')
  const read=()=>w.call('get',{id:'DONE'})
  const before=await read()
  for(const cancel of [true,false]){
    await row.locator('.task-name').hover()
    await source.hover()
    await page.mouse.down()
    const rect=(await target.boundingBox())!
    await page.mouse.move(rect.x+2,rect.y+rect.height/2,{steps:5})
    await expect(page.getByTestId('link-preview')).toBeVisible()
    if(cancel)await page.keyboard.press('Escape')
    await page.mouse.up()
    await expect(page.getByTestId('link-preview')).toHaveCount(0)
    if(cancel)expect((await read()).dependencies).toEqual(before.dependencies)
  }
  const path=page.locator('path[data-from="T2"][data-to="DONE"]')
  await expect(path).toHaveAttribute('stroke-dasharray','4 4')
  const changed=await read()
  expect(changed.dependencies).toContain('T2')
  expect(changed.end).toBe(before.end)
  await page.reload()
  await expect(path).toHaveCount(1)
})
