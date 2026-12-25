import { test,expect } from './fixtures'

test.beforeEach(async({page})=>{
  await page.setViewportSize({width:1280,height:800})
  await page.addInitScript(()=>{
    const animate=Element.prototype.animate
    Element.prototype.animate=function(frames,opts){
      const a=animate.call(this,frames,opts)
      const time=Number(a.effect!.getTiming().duration)
      const d=document.documentElement
      d.dataset.times=(d.dataset.times??'')+' '+time
      return a
    }
  })
})
test('hover waits, dragging suppresses ordinary tips, release stays at pointer until readback',async({page,w})=>{
  await w.open('gantt')
  const bar=page.getByTestId('bar-T2')
  await bar.hover()
  const hint=page.locator('.axis-hint')
  await page.waitForTimeout(100)
  await expect(hint).toHaveCount(0)
  await expect(hint).toContainText('设备选型',{timeout:1200})
  const box=(await bar.boundingBox())!
  const x=box.x+box.width/2, y=box.y+box.height/2
  const hold=w.hold('view.read')
  await page.mouse.down()
  await page.mouse.move(x+67,y,{steps:5})
  await expect(hint).toHaveCount(0)
  await expect(page.getByRole('tooltip')).toHaveCount(1)
  await page.mouse.up()
  try{
    await hold.pending
    await page.waitForTimeout(90)
    expect((await bar.boundingBox())!.x-box.x).toBeGreaterThan(60)
  }finally{hold.release()}
  await expect(bar).toHaveAttribute('data-end','2026-12-09')
  await expect(page.locator('html')).toHaveAttribute('data-times',/250/)
  await expect(page.locator('html')).toHaveAttribute('data-times',/165/)
  await page.mouse.move(1,1)
  await page.getByRole('button',{name:'密度'}).hover()
  await expect(hint).toContainText('密度',{timeout:1300})
})
test('keyboard search, modal tab cycle, layered escape and drawer return',async({page,w})=>{
  await w.open('gantt')
  const opener=page.getByRole('button',{name:'密度'})
  await opener.focus()
  await page.keyboard.press('/')
  const search=page.getByLabel('搜索所有记录')
  await expect(search).toBeFocused({timeout:1500})
  const modal=page.locator('dialog[open]').last()
  expect(await modal.evaluate(el=>getComputedStyle(el).animationDuration)).toBe('0.2s')
  await search.fill('设备选型')
  await expect(page.getByTestId('search-T2')).toBeVisible()
  await search.press('Enter')
  await expect(page.getByRole('dialog',{name:'任务详情'})).toBeVisible()
  if(await page.locator('.details.full-page').count()){
    await page.keyboard.press('Escape')
    await expect(page.locator('.details:not(.full-page)')).toBeVisible()
  }
  await page.keyboard.press('Escape')
  await expect(search).toBeFocused()
  await expect(page.locator('html')).toHaveAttribute('data-times',/145/)
  await page.keyboard.press('Escape')
  await expect(page.locator('.axis-item[aria-selected=true]')).toBeFocused()
  await opener.focus()
  await page.keyboard.press('Control+k')
  await expect(search).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(opener).toBeFocused()
  await opener.press('Enter')
  await page.keyboard.press('ArrowDown')
  await expect(page.locator('.axis-menu button').first()).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(opener).toBeFocused()
  await opener.press('Enter')
  await expect(page.locator('.axis-menu')).toHaveCount(1)
  await page.keyboard.press('Escape')
  await page.keyboard.press('n')
  const create=page.getByRole('dialog',{name:'新建任务'})
  await expect(create).toBeVisible()
  const first=create.locator('button:enabled,input:enabled,select:enabled').first()
  await first.focus()
  await page.keyboard.press('Shift+Tab')
  expect(await create.evaluate(d=>d.contains(document.activeElement))).toBeTruthy()
  await page.keyboard.press('Escape')
  await expect(create).toHaveCount(0)
})
test('Ctrl+Enter saves the active detail without completing the task',async({page,w})=>{
  await w.open('gantt')
  await page.getByTestId('row-T2').locator('.task-name').click()
  const title=page.getByRole('textbox',{name:'标题',exact:true})
  await title.fill('设备选型 · 内审')
  await title.press('Control+Enter')
  await expect(page.getByTestId('row-T2')).toContainText('设备选型 · 内审',{timeout:2000})
  expect((await w.call('get',{id:'T2'})).completed).not.toBe(true)
})

test('closing a drawer slides its original content right without copying task data',async({page,w},info)=>{
  await w.open('gantt')
  const opener=page.getByTestId('row-T2').locator('.task-name')
  await opener.click()
  await expect(page.getByLabel('追加记录')).toBeVisible()
  const dialog=page.getByRole('dialog',{name:'任务详情'})
  await expect(dialog.getByRole('button',{name:'取消',exact:true})).toBeVisible()
  await dialog.screenshot({path:info.outputPath('drawer.png'),animations:'disabled'})
  const sample=await dialog.evaluate(el=>{
    const before=el.getBoundingClientRect().x
    el.querySelector<HTMLButtonElement>('footer .detail-close')!.click()
    const anim=el.getAnimations().find(a=>a.id==='drawer-out')
    if(!anim)return null
    anim.pause()
    anim.currentTime=Number(anim.effect!.getTiming().duration)/2
    const offset=el.getBoundingClientRect().x-before
    const inert=el.inert
    const copies=document.querySelectorAll('.details,[data-exiting]').length
    anim.finish()
    return {inert,offset,copies}
  })
  expect(sample?.offset).toBeGreaterThan(20)
  expect(sample?.copies).toBe(1)
  expect(sample?.inert).toBe(true)
  await expect(dialog).toHaveCount(0)
  await expect(page.locator('[data-exiting]')).toHaveCount(0)
  await expect(opener).toBeFocused()
})

test('backdrop click slides the drawer out but a drag from inside never dismisses it',async({page,w})=>{
  await w.open('gantt')
  const opener=page.getByTestId('row-T2').locator('.task-name')
  await opener.click()
  const d=page.getByRole('dialog',{name:'任务详情'})
  const title=d.getByLabel('标题',{exact:true})
  await expect(title).toBeVisible()
  await title.hover()
  await page.mouse.down()
  await page.mouse.move(60,180,{steps:5})
  await page.mouse.up()
  await expect(d).toBeVisible()
  await expect(d).not.toHaveAttribute('data-closing','')
  await d.getByLabel('追加记录').fill('待确认')
  await page.mouse.click(60,180)
  await d.getByRole('button',{name:'继续编辑'}).click({timeout:2000})
  await expect(d.getByLabel('追加记录')).toHaveValue('待确认')
  await d.getByLabel('追加记录').fill('')
  await title.fill('更新设备选型')
  await d.evaluate(el=>{
    const observer=new MutationObserver(()=>{
      if(el.hasAttribute('data-closing')){
        observer.disconnect()
        document.body.dataset.drawerAnimation=el.getAnimations().map(a=>a.id).join(',')
      }
    })
    observer.observe(el,{attributeFilter:['data-closing']})
  })
  await page.mouse.click(60,180)
  await d.getByRole('button',{name:'放弃并关闭'}).click()
  await expect(page.locator('dialog.details')).toHaveCount(0,{timeout:3500})
  await expect(page.locator('body')).toHaveAttribute('data-drawer-animation',/drawer-out/)
  await expect(opener).toBeFocused()
  await expect(opener).not.toContainText('更新设备选型')
})

test('drawer close protects drafts and respects reduced motion',async({page,w})=>{
  await page.emulateMedia({reducedMotion:'reduce'})
  await w.open('gantt')
  const opener=page.getByTestId('row-T2').locator('.task-name')
  await opener.click()
  const d=page.getByRole('dialog',{name:'任务详情'})
  await d.getByLabel('追加记录').fill('未提交')
  await d.getByRole('button',{name:'取消',exact:true}).click()
  await d.getByRole('button',{name:'继续编辑'}).click()
  await expect(d.getByLabel('追加记录')).toHaveValue('未提交')
  await d.getByLabel('关闭详情').click()
  await d.getByRole('button',{name:'放弃并关闭'}).click()
  await expect(opener).toBeFocused()
  await opener.click()
  await expect(d.getByLabel('追加记录')).toHaveValue('')
  await page.keyboard.press('Escape')
  await expect(d).toHaveCount(0)
  await expect(page.locator('[data-exiting]')).toHaveCount(0)
})

test('narrow project icon, switcher and daily navigation stay usable',async({page,w},info)=>{
  await page.setViewportSize({width:390,height:844})
  await w.open('gantt')
  const picker=page.getByRole('button',{name:'切换项目'})
  await expect(page.getByRole('button',{name:'编辑项目'}).locator('.project-art')).toBeVisible({timeout:1200})
  await picker.click()
  const menu=page.locator('.project-switch .axis-menu')
  await expect(menu.locator('.project-art').first()).toBeVisible()
  await expect(menu).toBeInViewport({ratio:1})
  await page.waitForTimeout(220)
  await expect(menu.locator('button').last()).toBeInViewport({ratio:1})
  await page.screenshot({path:info.outputPath('audit-390-switch.png')})
  await menu.getByRole('button',{name:'总览'}).click()
  await expect(picker).toHaveText('总览')
  await expect(page.getByTestId('project-A')).toBeVisible()
  await page.getByRole('button',{name:'展开侧栏'}).click()
  await page.getByRole('button',{name:'我的一天',exact:true}).click()
  await expect(page.getByLabel('清单日期')).toBeInViewport()
  await page.waitForTimeout(250)
  await page.screenshot({path:info.outputPath('audit-390-day.png')})
})
for(const reduce of [false,true])test('density, zoom and today respect motion preference '+reduce,async({page,w})=>{
  await page.emulateMedia({reducedMotion:reduce?'reduce':'no-preference'})
  await w.open('gantt')
  const root=page.locator('html')
  await page.getByRole('button',{name:'密度'}).click()
  await page.getByRole('button',{name:'紧凑',exact:true}).click()
  await expect(page.getByTestId('row-T2')).toHaveCSS('height','32px')
  await page.getByRole('button',{name:'月',exact:true}).click()
  await page.locator('.time-today').click()
  await expect(page.locator('.today')).toBeInViewport()
  const times=(await root.getAttribute('data-times')??'').split(' ').map(Number)
  for(const t of [200,220,360,600])expect(times.includes(t),'motion '+t).toBe(!reduce)
  await page.waitForTimeout(670)
  expect(await page.evaluate(()=>document.getAnimations().filter(a=>a.playState==='running').length)).toBe(0)
})

test('empty days explain allocation and in-bar progress is readable on all three phase fills',async({page,w})=>{
  await w.open('gantt')
  await expect(page.getByTestId('bar-T2')).toBeVisible()
  const ratios=await page.getByTestId('bar-T2').evaluate(bar=>{
    const row=bar.closest<HTMLElement>('[data-phase]')!
    const label=document.createElement('b')
    bar.append(label)
    function light(rgb:string){
      return rgb.match(/\d+/g)!.slice(0,3).map(v=>Number(v)/255)
        .map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4)
        .reduce((v,c,i)=>v+c*[.2126,.7152,.0722][i],0)
    }
    const result=[0,1,2].map(p=>{
      row.dataset.phase=String(p)
      const a=light(getComputedStyle(label).color)
      const fill=bar.querySelector<HTMLElement>('.plan-fill')!
      fill.style.transition='none'
      const b=light(getComputedStyle(fill).backgroundColor)
      return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)
    })
    label.remove()
    return result
  })
  console.log('phase label contrast',ratios)
  expect(Math.min(...ratios)).toBeGreaterThanOrEqual(4.5)
  await page.getByRole('button',{name:'我的一天'}).click()
  await page.getByLabel('清单日期').fill('2030-01-03')
  await expect(page.locator('.personal .empty')).toContainText('工时')
})
