import { test, expect } from './fixtures'

test('changing a portfolio filter keeps the grid anchored when expanding the next row',async({page,w})=>{
  await w.open('mixTree')
  const grid=page.getByRole('grid')
  const origin=await grid.evaluate(el=>[el.scrollLeft,el.scrollTop])
  await page.getByTestId('fold-D3').click()
  await expect(page.getByTestId('row-D4')).toBeVisible()
  expect(await grid.evaluate(el=>[el.scrollLeft,el.scrollTop])).toEqual(origin)
  await expect(page.getByTestId('fold-P')).toBeInViewport()
})

test('slow project changes block the previous workspace and expose a retry on failure',async({page,w})=>{
  await w.open('gantt')
  await expect(page.getByTestId('row-T2')).toBeVisible()
  const gate=w.hold('view.read')
  try{
    await page.getByRole('button',{name:'B独有',exact:true}).click()
    await gate.pending
    await expect(page.locator('.axis-work')).toHaveAttribute('aria-busy','true')
    await expect(page.getByRole('grid')).toHaveCount(0)
    await page.keyboard.press('n')
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await expect(page.locator('[data-switch-placeholder]')).toBeVisible()
    await expect(page.getByTestId('row-T2')).toHaveCount(0)
  }finally{gate.release()}
  await expect(page.getByTestId('row-B-task')).toBeVisible()
  await page.evaluate(()=>{
    const ipc=(window as unknown as {__TAURI_INTERNALS__:{invoke:(cmd:string,args:{req?:{op:string}})=>Promise<unknown>}}).__TAURI_INTERNALS__
    const original=ipc.invoke
    ipc.invoke=async(cmd,args)=>{
      if(args?.req?.op==='view.read'){
        ipc.invoke=original
        throw new Error('test read failure')
      }
      return original.call(ipc,cmd,args)
    }
  })
  await page.getByRole('button',{name:'A',exact:true}).click()
  await expect(page.getByRole('alert')).toContainText('无法读取本地项目')
  await expect(page.getByTestId('row-B-task')).toHaveCount(0)
  await page.getByRole('button',{name:'重新加载'}).click()
  await expect(page.getByTestId('row-T2')).toBeVisible()
})

for (const reducedMotion of ['no-preference','reduce'] as const) {
  test('navigation keeps a complete frame and honours '+reducedMotion,async({page,w})=>{
    await page.setViewportSize({width:985,height:889})
    await page.emulateMedia({reducedMotion})
    await w.open('gantt')
    await expect(page.getByTestId('row-T2')).toBeVisible()
    await page.evaluate(()=>{
      const body=document.body
      body.dataset.blank='0'
      body.dataset.frames='0'
      const sample=()=>{
        const sheet=document.querySelector('.axis-work .axis-sheet [data-task],.axis-work .day-scroll,.axis-work [data-switch-placeholder]')
        if(!sheet) body.dataset.blank=String(Number(body.dataset.blank)+1)
        body.dataset.frames=String(Number(body.dataset.frames)+1)
        requestAnimationFrame(sample)
      }
      requestAnimationFrame(sample)
      const animate=Element.prototype.animate
      Element.prototype.animate=function(frames,options){
        if(this.matches('.axis-sheet, .personal, .nav-glide, .rail-glide') && typeof options==='object'){
          body.dataset.motion=(body.dataset.motion??'')+' '+this.classList[0]+':'+options.duration
        }
        return animate.call(this,frames,options)
      }
    })
    const nav=(name:string)=>page.getByRole('button',{name,exact:true})
    const gate=w.hold('view.read')
    try{
      await nav('任务表格').click()
      await gate.pending
      await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))))
      expect(await page.locator('body').getAttribute('data-blank')).toBe('0')
      await expect(nav('任务表格')).toHaveAttribute('aria-pressed','true')
    }finally{gate.release()}
    await expect(page.getByRole('grid',{name:'任务表格'})).toBeVisible()
    await nav('里程碑').click()
    await expect(page.getByRole('grid',{name:'里程碑'})).toBeVisible()
    await nav('我的一天').click()
    await expect(page.getByTestId('planned')).toBeVisible()
    await nav('甘特图').click()
    await expect(page.getByRole('grid',{name:'甘特图'})).toBeVisible()
    await nav('B独有').click()
    await expect(page.getByTestId('row-B-task')).toBeVisible()
    await nav('A').click()
    await expect(page.getByTestId('row-T2')).toBeVisible()
    const state=await page.evaluate(()=>({...document.body.dataset}))
    expect(Number(state.frames)).toBeGreaterThan(3)
    expect(state.blank).toBe('0')
    if(reducedMotion==='reduce')expect(state.motion).toBeUndefined()
    else for(const step of ['nav-glide:210','axis-sheet:210','personal:210','rail-glide:220'])expect(state.motion).toContain(step)
  })
}
test('rapid navigation supersedes stale reads and never changes the current selection back',async({page,w})=>{
  await w.open('gantt')
  await expect(page.getByTestId('row-T2')).toBeVisible()
  const gate=w.hold('view.read')
  try{
    await page.getByRole('button',{name:'任务表格',exact:true}).click()
    await gate.pending
    await page.getByRole('button',{name:'里程碑',exact:true}).click()
    await page.getByRole('button',{name:'甘特图',exact:true}).click()
  }finally{gate.release()}
  await expect(page.getByRole('grid',{name:'甘特图'})).toBeVisible()
  await expect(page.getByTestId('row-T2')).toBeVisible()
  await expect(page.locator('.axis-views .nav-glide')).toHaveCount(1)
  await expect(page.locator('.axis-work[inert]')).toHaveCount(0)
})
