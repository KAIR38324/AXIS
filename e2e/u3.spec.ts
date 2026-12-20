import { test, expect } from './fixtures'

test.use({ timezoneId: 'America/New_York' })

test('u3', async ({ page, w }) => {
  await w.open('leap')
  const grid = page.getByTestId('axis')
  await grid.hover()
  await page.keyboard.down('Control')
  await page.mouse.wheel(0, -120)
  await page.keyboard.up('Control')
  await expect(grid).toHaveAttribute('data-anchor', '2028-02-29')
  const cell = page.getByTestId('day-2028-02-29')
  const box = (await grid.boundingBox())!
  await expect.poll(async () => {
    const day = (await cell.boundingBox())!
    return Math.abs(day.x + day.width / 2 - box.x - box.width / 2)
  }).toBeLessThan(1)
})

test('u3 cross year', async ({ page, w }) => {
  await page.setViewportSize({ width: 985, height: 889 })
  await w.open('gantt')
  const head = page.getByTestId('fixed-head')
  const width = (await head.boundingBox())!.width
  await page.getByRole('button', { name: '属性' }).click()
  await page.getByRole('button', { name: '偏差' }).click()
  await page.keyboard.press('Escape')
  expect((await head.boundingBox())!.width).toBeLessThan(width)
  await page.getByRole('button', { name: '选择日期' }).click()
  await page.getByLabel('跳转日期').fill('2027-01-04', { timeout: 4000 })
  await page.getByRole('button', { name: '跳转' }).click()
  const day = page.getByTestId('day-2026-12-31')
  const before = (await day.boundingBox())!
  await day.hover()
  await page.keyboard.down('Control')
  await page.mouse.wheel(0, -120)
  await page.keyboard.up('Control')
  await expect(page.getByTestId('axis')).toHaveAttribute('data-anchor', '2026-12-31')
  const after = (await day.boundingBox())!
  expect(after.width).toBeGreaterThan(before.width)
  expect(Math.abs(after.x + after.width / 2 - before.x - before.width / 2)).toBeLessThan(1)
  const bar = page.getByTestId('bar-X')
  await expect(bar).toHaveAttribute('data-end', '2026-12-31')
  await expect(bar).toBeInViewport()
})

test('u3 five scales, calendar and today', async ({ page, w }, info) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await w.open('gantt')
  const grid = page.getByTestId('axis')
  const date = page.getByLabel('跳转日期')
  for (const width of [985, 1440]) {
    await page.setViewportSize({ width, height: width === 985 ? 889 : 900 })
    await page.getByRole('button', { name: '选择日期' }).click()
    await date.fill('2026-12-19')
    await page.getByRole('button', { name: '跳转' }).click()
    await expect(page.getByTestId('day-2026-12-21')).toHaveAttribute('data-available', '300')
    await expect(page.getByTestId('day-2026-12-26')).toHaveAttribute('data-work', 'true')
    await page.mouse.move(2, 2)
    await page.screenshot({ path: info.outputPath('u3-' + width + '.png') })
    await page.getByRole('button', { name: '今天', exact: true }).click()
    const sheet = page.getByRole('grid')
    await sheet.evaluate(el => { el.scrollTop = 100 })
    const y = await sheet.evaluate(el => el.scrollTop)
    for (const scale of ['日', '月', '季度', '年', '周']) {
      await page.getByLabel('时间尺度').selectOption(scale)
      const line = (await page.getByTestId('today-line').boundingBox())!
      const box = (await grid.boundingBox())!
      expect(Math.abs(line.x - box.x - box.width / 2)).toBeLessThan(1)
      expect(await sheet.evaluate(el => el.scrollTop)).toBe(y)
    }
    await sheet.evaluate(el => { el.scrollTop = 0; el.scrollLeft += 48 })
    const box = (await grid.boundingBox())!
    await expect.poll(async () => (await page.getByTestId('today-line').boundingBox())!.x)
      .toBeCloseTo(box.x + box.width / 2 - 48, 0)
  }
})

test('u3 civil days across DST', async ({ page, w }) => {
  await w.open('gantt')
  await page.getByRole('button', { name: '选择日期' }).click()
  await page.getByLabel('跳转日期').fill('2028-03-12')
  await page.getByRole('button', { name: '跳转' }).click()
  const days = ['11', '12', '13']
  const before = await Promise.all(days.map(d => page.getByTestId('day-2028-03-' + d).boundingBox()))
  expect(before[2]!.x - before[0]!.x).toBe(48)
  await page.getByTestId('axis').press('+')
  await expect(page.getByTestId('axis')).toHaveAttribute('data-anchor', '2028-03-12')
})

test('u3 narrow fields scroll away and earlier dates remain reachable', async ({ page, w }) => {
  await w.open('gantt')
  await page.setViewportSize({ width: 500, height: 800 })
  const grid = page.getByRole('grid')
  const axis = page.getByTestId('axis')
  const fixed = page.getByTestId('fixed-head')
  const owner = page.getByRole('columnheader', { name: '负责人' })
  await expect(fixed).toHaveCSS('width', '136px')
  const right = await fixed.evaluate(el => el.getBoundingClientRect().right)
  const ownerX = () => owner.evaluate(el => el.getBoundingClientRect().x)
  await expect.poll(ownerX).toBeGreaterThanOrEqual(right)
  await expect(owner).toBeInViewport()
  await grid.evaluate(el => { el.scrollLeft += 200 })
  await expect.poll(ownerX).toBeLessThan(right - 50)
  await expect.poll(async () => (await axis.boundingBox())!.x).toBeCloseTo(right)
  await grid.evaluate(el => { el.scrollLeft = 0 })
  await expect.poll(async () => grid.evaluate(el => el.scrollLeft)).toBeGreaterThan(100)
  await expect.poll(ownerX).toBeGreaterThanOrEqual(right)
  const first = () => axis.locator('[data-testid^=day-]').first().getAttribute('data-testid')
  const before = await first()
  await grid.evaluate(el => { el.scrollLeft -= 48 })
  await expect.poll(async () => Date.parse((await first())!.slice(4)))
    .toBe(Date.parse(before!.slice(4)) - 2 * 86400000)
})

test('u3 phone keeps the calendar visible while browsing all fields', async ({ page, w }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await w.open('gantt')
  await page.getByRole('button', { name: '显示列' }).click()
  for (const name of ['开始日', '完成度']) await page.getByRole('button', { name }).click()
  await page.getByRole('button', { name: '显示列' }).click()
  const grid = page.getByRole('grid')
  const axis = page.getByTestId('axis')
  await expect(axis).toBeInViewport({ ratio: 1 })
  expect((await axis.boundingBox())!.width).toBeGreaterThanOrEqual(96)
  const first = () => axis.locator('[data-testid^=day-]').first().getAttribute('data-testid')
  const before = await first()
  const fields = page.getByRole('region', { name: '任务字段' })
  for (const name of ['负责人', '结束日', '偏差', '开始日', '完成度']) {
    const field = fields.getByRole('columnheader', { name })
    await field.scrollIntoViewIfNeeded()
    await expect(field).toBeInViewport({ ratio: 1 })
    const i = await field.evaluate(el => [...el.parentElement!.children].indexOf(el))
    const value = page.getByTestId('row-T2').getByRole('gridcell').nth(i + 1)
    await expect.poll(async () => (await value.boundingBox())!.x).toBeCloseTo((await field.boundingBox())!.x)
    expect(await first()).toBe(before)
  }
  await grid.evaluate(el => { el.scrollLeft -= 72 })
  await expect.poll(async () => Date.parse((await first())!.slice(4)))
    .toBe(Date.parse(before!.slice(4)) - 3 * 86400000)
  await expect(axis).toBeInViewport({ ratio: 1 })
  await expect(fields.getByRole('columnheader', { name: '完成度' })).toBeInViewport({ ratio: 1 })
})
