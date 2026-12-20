import {test,expect} from './fixtures'

test.use({blank:true})
test('switches reuse only an unchanged project catalog and still reflect new data',async({page,w})=>{
  await page.addInitScript(()=>{
    const api=window as unknown as {axisDispatch:(req:{op:string})=>Promise<unknown>}
    const send=api.axisDispatch
    api.axisDispatch=req=>{
      if(req.op==='tree.list')document.body.dataset.catalog=String(Number(document.body.dataset.catalog??0)+1)
      return send(req)
    }
  })
  await w.open('overview')
  await page.getByRole('button',{name:'导入示范项目'}).click()
  const rail=page.locator('.axis-rail')
  await expect(rail.getByRole('button',{name:'工作室改造'})).toBeVisible()
  const count=await page.locator('body').getAttribute('data-catalog')
  await rail.getByRole('button',{name:'工作室改造'}).click()
  await expect(page.locator('.axis-sheet.gantt .task-name').filter({hasText:'灯具安装'})).toBeVisible()
  await page.locator('[data-view=table]').click()
  await expect(page.locator('.axis-sheet.table')).toBeVisible()
  expect(await page.locator('body').getAttribute('data-catalog')).toBe(count)
  await w.call('project.create',{name:'增量项目'})
  await expect(rail.getByRole('button',{name:'增量项目'})).toBeVisible()
})

test('short scroll keeps the dependency layer aligned without per-pixel DOM rewrites',async({page,w})=>{
  await page.setViewportSize({width:1120,height:740})
  await w.open('overview')
  await page.getByRole('button',{name:'导入示范项目'}).click()
  await page.locator('.axis-rail').getByRole('button',{name:'样机交付演练',exact:true}).click()
  const grid=page.getByRole('grid')
  await expect(page.getByTestId('dependency-links')).toBeVisible()
  await page.waitForTimeout(260)
  const result=await grid.evaluate(async el=>{
    const links=el.querySelector<SVGSVGElement>('[data-testid=dependency-links]')!
    const step=()=>new Promise<number>(r=>requestAnimationFrame(r))
    let rewrites=0,blank=0
    const changes=new MutationObserver(list=>{rewrites+=list.filter(m=>m.target===links && m.attributeName==='style').length})
    changes.observe(links,{attributes:true})
    const times:number[]=[]
    let maxError=0
    for(let i=1;i<=60;i++){
      el.scrollTop=i*6
      times.push(await step())
      const rect=el.getBoundingClientRect()
      if(!el.querySelector('.axis-item[data-task]'))blank++
      const edge=links.querySelector<SVGPathElement>('[data-from][data-to]')
      if(!edge)continue
      const bar=el.querySelector('[data-plan="'+edge.dataset.to+'"]')
      if(!bar)continue
      const box=bar.getBoundingClientRect()
      if(box.bottom>rect.bottom || box.y<rect.top+63)continue
      const point=edge.getPointAtLength(edge.getTotalLength())
      const end=point.matrixTransform(edge.getScreenCTM()!)
      maxError=Math.max(maxError,Math.abs(box.y+box.height/2-end.y))
    }
    await step()
    changes.disconnect()
    const intervals=times.slice(1).map((t,i)=>t-times[i]).sort((a,b)=>a-b)
    return {rewrites,maxError,blank,top:el.scrollTop,rafP95:intervals[55]}
  })
  console.log('vertical DOM sample',JSON.stringify(result))
  expect(result.top).toBeGreaterThan(250)
  expect(result.blank).toBe(0)
  expect(result.rewrites).toBeLessThan(12)
  expect(result.maxError).toBeLessThan(1.1)
  await grid.evaluate(el=>{el.scrollTop=el.scrollHeight})
  await expect(grid.getByText('补充说明',{exact:true})).toBeInViewport()
})
