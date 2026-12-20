import { test, expect } from './fixtures'

test('q2 reduced motion preserves the one-day bar and focus after committing',async({page,w})=>{
  await page.setViewportSize({width:985,height:889})
  await page.emulateMedia({reducedMotion:'reduce'})
  await w.open('month')
  const bar=page.getByTestId('bar-ONE')
  await bar.focus()
  const before=await bar.getAttribute('data-end')
  await page.keyboard.press('ArrowRight')
  await expect(bar).toHaveAttribute('data-end',new Date(Date.parse(before!)+86400000).toISOString().slice(0,10))
  await expect(bar).toBeFocused()
  await expect(bar).toBeInViewport()
})

test('q2 rendered text, active navigation and focus meet contrast targets',async({page,w})=>{
  await page.setViewportSize({width:985,height:889})
  await w.open('gantt')
  await expect(page.getByTestId('row-T2')).toBeVisible()
  await page.keyboard.press('Tab')
  await page.getByRole('button',{name:'甘特图',exact:true}).focus()
  const samples=await page.evaluate(()=>{
    function lum(rgb:string){
      return rgb.match(/\d+/g)!.slice(0,3).map(Number).map(v=>v/255)
        .map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4)
        .reduce((a,b,i)=>a+b*[.2126,.7152,.0722][i],0)
    }
    const pairs=[
      ['.axis-views h2','.axis-views h2','color'],
      ['.axis-profile small','.axis-profile small','color'],
      ['.axis-views [aria-pressed=true]','.nav-glide','color'],
      ['.axis-views :focus-visible','.axis-views','outlineColor'],
      ['.axis-top .primary','.axis-top .primary','color'],
      ['.task-name','.axis-item','color'],
    ] as const
    return pairs.map(([fg,bg,key])=>{
      const a=lum(getComputedStyle(document.querySelector(fg)!)[key])
      let layer=document.querySelector(bg)!
      while(layer.parentElement && getComputedStyle(layer).backgroundColor==='rgba(0, 0, 0, 0)')layer=layer.parentElement
      const b=lum(getComputedStyle(layer).backgroundColor)
      return {fg,key,ratio:(Math.max(a,b)+.05)/(Math.min(a,b)+.05)}
    })
  })
  console.log('contrast',samples.map(s=>s.fg+'='+s.ratio.toFixed(2)).join(' '))
  for(const sample of samples)expect.soft(sample.ratio,sample.fg).toBeGreaterThanOrEqual(sample.key==='color'?4.5:3)
})

test('q2 viewport matrix keeps all three densities aligned and sidebar reachable',async({page,w},info)=>{
  await w.open('gantt')
  await expect(page.getByTestId('row-T2')).toBeVisible()
  const grid=page.getByRole('grid')
  const head=page.getByTestId('fixed-head')
  const widths=[[1440,900],[1280,800],[985,889],[390,844],...[.8,1.25,1.5,2].map(z=>[Math.round(985/z),Math.round(889/z)])]
  for(const [width,height] of widths){
    await page.setViewportSize({width,height})
    if(width<=900){
      await page.getByRole('button',{name:'展开侧栏'}).click()
      await expect(page.getByTestId('side')).toBeVisible()
      await page.keyboard.press('Escape')
      await expect(page.getByTestId('side')).toBeHidden()
    }
    if(width>=985){
      for(const [name,h] of [['紧凑',32],['宽松',49],['标准',41]] as const){
        await page.getByRole('button',{name:'密度'}).click()
        await page.getByRole('button',{name,exact:true}).click()
        await expect(page.getByTestId('row-T2')).toHaveCSS('height',h+'px')
        await expect(page.getByTestId('fixed-head')).toBeInViewport({ratio:1})
      }
    }
    await expect(head).toBeInViewport()
    const x=await head.evaluate(el=>el.getBoundingClientRect().left)
    await grid.evaluate(el=>{el.scrollLeft+=48})
    await expect.poll(()=>head.evaluate(el=>el.getBoundingClientRect().left)).toBeCloseTo(x)
    expect(await page.evaluate(()=>document.documentElement.scrollWidth)).toBeLessThanOrEqual(width)
    await grid.evaluate(el=>{el.scrollLeft-=48})
    await page.screenshot({path:info.outputPath('q2-'+width+'.png')})
  }
})
