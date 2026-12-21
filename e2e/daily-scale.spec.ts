import { test, expect } from './fixtures'
test('deep outline keeps siblings and focus while typing, switching days, and reopening', async ({ w, page }) => {
  test.setTimeout(65000)
  await page.setViewportSize({ width: 985, height: 889 })
  await w.open('today')
  const date = '2026-12-21',
    project = ''
  const rows = Array.from({ length: 336 }, (_, i) => ({
    id: 'deep' + i,
    depth: i % 14,
    kind: i % 14 === 0 ? 'todo' : i % 2 ? 'number' : 'note',
    text: '核对第' + i + '份 **文档**',
  }))
  const result = await w.call('outline.save', { date, project, rows })
  expect(result.code).toBeUndefined()
  const target = page.locator('.jot textarea').nth(153)
  await expect(target).toHaveValue(rows[153].text)
  await target.focus()
  await page.keyboard.press('End')
  await target.evaluate((el) => {
    const samples: number[] = []
    Object.assign(window, { samples })
    el.addEventListener(
      'input',
      () => {
        const t = performance.now()
        requestAnimationFrame(() => samples.push(performance.now() - t))
      },
      { capture: true },
    )
  })
  const suffix = '-abcdefghijklmno'
  await page.keyboard.type(suffix)
  await expect(target).toBeFocused()
  await expect(target).toHaveValue(rows[153].text + suffix)
  const samples = await page.evaluate(async () => {
    await new Promise(requestAnimationFrame)
    return (window as Window & { samples?: number[] }).samples!.sort((a, b) => a - b)
  })
  console.log('input-to-raf-ms', JSON.stringify(samples.map((s) => +s.toFixed(1))))
  expect(samples).toHaveLength(suffix.length)
  // Broad responsiveness guard, not an FPS claim. Check the median to tolerate CI scheduling noise.
  expect.soft(samples[Math.floor(samples.length / 2)]).toBeLessThan(50)
  await page.getByLabel('后一天', { exact: true }).click()
  await expect(page.getByLabel('清单日期')).toHaveValue('2026-12-22')
  await page.getByLabel('前一天', { exact: true }).click()
  await expect(target).toHaveValue(rows[153].text + suffix)
  const after = ((await w.call('outline.get', { date, project })).groups as { rows: typeof rows }[])[0].rows
  expect(after.map(({ id, text, depth }) => [id, text, depth])).toEqual(
    rows.map(({ id, text, depth }, i) => [id, text + (i === 153 ? suffix : ''), depth]),
  )
  await page.setViewportSize({ width: 390, height: 780 })
  expect(await page.locator('.pageBody').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
})
