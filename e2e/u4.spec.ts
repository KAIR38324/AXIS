import { expect, test } from './fixtures'

test.use({ viewport: { width: 985, height: 889 } })

test('u4', async ({ page, w }) => {
  await w.open('month')
  const one = page.getByTestId('bar-ONE')
  await expect(one.locator('[data-edge]')).toHaveCount(0)
  const frame = page.getByTestId('baseline-T2')
  await expect(frame.locator('rect')).toHaveCSS('stroke-dasharray', '3px, 4px')
  await expect(frame).toHaveCSS('height', '25px')
  await expect(frame).toHaveCSS('pointer-events', 'none')
  await expect(one).toHaveCSS('width', '13px')
  await expect(one).toHaveCSS('height', '21px')
  await expect(page.getByTestId('bar-T2').locator('[data-edge]')).toHaveCount(2)
  await expect(page.getByTestId('row-T2')).toContainText('+1 天')
  await expect(page.getByTestId('row-DONE')).toContainText('+4 天')
  await page.getByRole('button', { name: '属性' }).click()
  await page.getByRole('button', { name: '实际差值' }).click()
  await expect(page.getByTestId('row-DONE')).toContainText('+3 天')
  const shifted = await w.call('shift', { ids: ['T2'], days: 3 })
  await expect(page.getByTestId('row-T2')).toContainText('+4 天')
  expect(await w.call('compare', { id: 'T2' })).toMatchObject({ delta: 4, baseline: { end: '2026-12-05' } })
  await w.call('undo', { opId: shifted.opId })
  await expect(page.getByTestId('row-T2')).toContainText('+1 天')
})

test('u4 appearance and comparison', async ({ page, w }) => {
  await w.open('gantt')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('设置').click()
  await button('实线框').click()
  await button('关闭设置').click()
  await w.open('gantt')
  const frame = page.getByTestId('baseline-T2')
  await expect(frame.locator('rect')).toHaveCSS('stroke-dasharray', 'none')
  await button('对比基线').click()
  await expect(button('实线框')).toHaveAttribute('aria-pressed', 'true')
  await button('下方灰条').click()
  await expect(frame).toHaveCSS('height', '3px')
  await expect(page.getByTestId('legend-base')).toHaveCSS('height', '3px')
  await button('隐藏基线').click()
  await expect(frame).toHaveCount(0)
  await expect(page.getByTestId('legend-base')).toHaveCount(0)
  await expect(page.getByTestId('row-T2')).toContainText('+1 天')
  expect((await w.call('compare', { id: 'T2' })).delta).toBe(1)
})

test('u4 waits for the saved version before allowing another freeze', async ({ page, w }) => {
  await w.open('mixTree')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('对比基线').click()
  await page.getByLabel('对比项目').selectOption('B')
  await button('冻结原始基线').click()
  await page.evaluate(() => {
    const host = window as unknown as { axisDispatch(req: { op: string }): Promise<unknown> }
    const send = host.axisDispatch
    host.axisDispatch = async req => {
      const reply = await send(req)
      if (req.op === 'view.read') {
        host.axisDispatch = send
        await new Promise<void>(resolve => {
          window.addEventListener('release-view', () => resolve(), { once: true })
          document.body.dataset.delayed = 'true'
        })
      }
      return reply
    }
  })
  await button('确认冻结').click()
  await expect(page.locator('body')).toHaveAttribute('data-delayed', 'true')
  await expect(button('确认冻结')).toHaveCount(0)
  await expect(button('冻结原始基线')).toHaveCount(0)
  await page.getByLabel('对比项目').selectOption('A')
  await expect(button('补录单项')).toBeDisabled()
  await page.evaluate(() => window.dispatchEvent(new Event('release-view')))
  await expect(button('补录单项')).toBeEnabled()
})

test('u4 freeze, supplement once and compare named snapshots per project', async ({ page, w }) => {
  await w.open('mixTree')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const project = page.getByLabel('对比项目')
  await button('对比基线').click()
  await project.selectOption('B')
  await button('冻结原始基线').click()
  await button('确认冻结').click()
  await expect(button('冻结原始基线')).toHaveCount(0)
  await expect.poll(async () => (await w.call('compare', { id: 'B-task' })).delta).toBe(0)
  await project.selectOption('A')
  await button('补录单项').click()
  await page.getByLabel('补录对象').selectOption('N')
  await button('确认补录').click()
  await expect.poll(async () => (await w.call('compare', { id: 'N' })).delta).toBe(0)
  expect((await w.call('compare', { id: 'N' })).baseline).toMatchObject({ origin: 'ui', supplement: true })
  expect((await w.call('supplement', { id: 'N' })).code).toBe('ALREADY_FROZEN')
  expect((await w.call('compare', { id: 'N', base: 'B1' })).baseline).toBeNull()
  for (const id of ['B','A']) {
    await project.selectOption(id)
    await button('冻结当前快照').click()
    await page.getByLabel('快照名称').fill('设计评审')
    await button('确认冻结').click()
    await expect(button('设计评审')).toBeVisible()
    await button('设计评审').click()
  }
  await expect(page.getByTestId('row-T2')).not.toContainText('+1 天')
  await expect(page.getByTestId('baseline-T2')).toHaveCount(0)
  await button('原始基线').click()
  await expect(page.getByTestId('row-T2')).toContainText('+1 天')
  await project.selectOption('B')
  await expect(button('设计评审')).toHaveAttribute('aria-pressed','true')
  expect((await w.call('compare', { id: 'T2' })).delta).toBe(1)
})

test('u4 representative stages and milestone geometry', async ({ page, w }, info) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await w.open('gantt')
  async function create(op: string, args: Record<string, unknown>) {
    const result = await w.call(op, args)
    expect(result.code, op + JSON.stringify(result)).toBeUndefined()
    return String(result.id)
  }
  const project = await create('project.create', { name: '样机交付演练', icon: 'launch' })
  const date = (n: number) => '2026-12-' + String(n).padStart(2,'0')
  async function task(parent: string, name: string, start: number, end: number, done = false) {
    const id = await create('task.create', { parent, name })
    await create('resize', { id, start: date(start), end: date(end) })
    if (done) await create('complete', { id })
    return id
  }
  const plan = await create('stage.create', { project, name: '需求与选型' })
  await task(plan, '需求确认', 1, 2, true)
  const device = await task(plan, '设备选型', 3, 5)
  await task(plan, '供应商确认', 6, 7, true)
  const review = await create('node.create', { parent: plan, name: '方案评审', date: date(8) })
  const design = await create('stage.create', { project, name: '设计与装配' })
  const model = await create('task.create', { parent: design, name: '结构设计' })
  await task(model, '结构图纸', 10, 11, true)
  await task(model, '装配检查', 12, 14)
  await create('override.parent', { id: model, progress: 90 })
  await task(design, '材料到货', 11, 11, true)
  const circuit = await task(design, '通电验证', 13, 14)
  const delivery = await create('node.create', { parent: design, name: '样机完成', date: date(19) })
  const testing = await create('stage.create', { project, name: '测试与交付' })
  const perf = await task(testing, '性能测试', 21, 23)
  await task(testing, '资料核对', 22, 24)
  await create('freeze', { project })
  await create('shift', { ids: [device], days: 1 })
  await create('shift', { ids: [perf], days: -1 })
  await create('shift', { ids: [circuit], days: 4 })
  await create('node.move', { id: review, date: date(10) })
  await create('complete', { id: device })
  const extra = await task(testing, '交付复查', 24, 26)
  await page.getByRole('button', { name: '样机交付演练' }).click()
  const el = (id: string) => page.getByTestId(id)
  await expect(el('row-' + design)).toContainText('50%')
  // The three stage headings are not work items. Nested tasks and nodes count.
  await expect(page.locator('.axis-footer')).toContainText('13 项任务')
  await expect(el('row-'+design).locator('small').first()).toHaveText('6')
  // Measure the actual CSS on completed, remaining and in-progress segments.
  for (const [id,phase,track,fill] of [
    [device,0,'rgb(215, 208, 253)','rgb(147, 134, 248)'],
    [model,1,'rgb(172, 237, 226)','rgb(22, 170, 153)'],
    [perf,2,'rgb(195, 220, 255)','rgb(71, 135, 242)'],
  ] as const) {
    await expect(el('row-'+id)).toHaveAttribute('data-phase',String(phase))
    await expect(el('bar-'+id)).toHaveCSS('background-color',track)
    await expect(el('bar-'+id).locator('.plan-fill')).toHaveCSS('background-color',fill)
  }
  await expect(el('bar-' + model)).toContainText('90%')
  await expect(el('bar-' + review)).toHaveCSS('width', '22px')
  await expect(el('bar-' + review).locator('[data-edge]')).toHaveCount(0)
  await expect(el('baseline-' + review)).toBeVisible()
  await expect(el('baseline-' + delivery)).toHaveCount(0)
  await expect(el('row-' + extra)).toContainText('无基线')
  await expect(el('row-' + perf)).toContainText('−1 天')
  await expect(el('row-' + circuit).locator('.plan-join')).toBeVisible()
  await expect(el('row-' + device).locator('.plan-join')).toHaveCount(0)
  await page.mouse.move(1, 1)
  for (const width of [1440, 985]) {
    await page.setViewportSize({ width, height: width === 985 ? 889 : 900 })
    await expect(el('fixed-head')).toHaveCSS('width', width === 985 ? '322px' : '358px')
    if (width === 985) {
      await page.getByTestId('axis').press('-')
      await page.getByRole('button', { name: '选择日期' }).click()
      await page.getByLabel('跳转日期').fill(date(10))
      await page.getByRole('button', { name: '跳转' }).click()
      await expect(el('bar-' + device)).toBeInViewport()
      await page.mouse.move(1, 1)
    }
    await page.screenshot({ path: info.outputPath('u4-' + width + '.png') })
  }
  await page.getByRole('button', { name: '对比基线' }).click()
  await expect(page.getByRole('button', { name: '虚线框' })).toHaveAttribute('aria-pressed','true')
  await page.mouse.move(1, 1)
  await page.screenshot({ path: info.outputPath('u4-menu.png'), animations: 'disabled' })
  await page.keyboard.press('Escape')
  await create('value.set', { id: device, field: 'manualColor', value: '#fcfcfc' })
  const fill = el('bar-' + device).locator('.plan-fill')
  await expect(fill).toHaveCSS('background-color', 'rgb(252, 252, 252)')
  await create('value.set', { id: device, field: 'manualColor', value: null })
  await expect(fill).not.toHaveCSS('background-color', 'rgb(252, 252, 252)')
  await create('override.parent', { id: model, progress: 65 })
  await expect(el('row-' + model)).toContainText('65%')
  await expect(el('bar-' + model)).not.toContainText('65%')
})
