import { test, expect } from './fixtures'
const date = '2026-12-21'
const note = (id: string, text: string, depth = 0) => ({ id, text, depth, kind: 'note' })
const second = (month: boolean) => ({ date: month ? '2026-12-22' : date, project: 'B' })
type Gate = {
  axisDispatch: (q: { op: string; args: { project?: string } }) => Promise<unknown>
  release?: () => void
  waiting?: number
}
for (const month of [false, true])
  test(
    'a rebased save must not overwrite a newer group via ' + (month ? 'calendar' : 'day'),
    async ({ page, w }) => {
      await w.open('today')
      const a = { date, project: 'A' }
      const b = second(month)
      const base = { ...note('b', '日程复核'), kind: 'todo' }
      await w.call('outline.save', { ...a, rows: [note('a', '任务原稿')] })
      await w.call('outline.save', { ...b, rows: [base] })
      const input = page.getByLabel('大纲行 任务原稿')
      await expect(input).toBeVisible()
      // Hold the first send, then the response to its retry. The second
      // project receives an external edit between these two barriers.
      await page.evaluate(() => {
        const h = window as unknown as Gate
        const dispatch = h.axisDispatch
        let attempts = 0
        const pause = (waiting: number) =>
          new Promise<void>((resolve) => {
            h.release = resolve
            h.waiting = waiting
          })
        h.axisDispatch = async (req) => {
          if (req.op !== 'outline.save' || req.args.project !== 'A') return dispatch(req)
          const n = ++attempts
          if (n === 1) await pause(1)
          const result = await dispatch(req)
          if (n === 2) await pause(2)
          return result
        }
      })
      const release = () => page.evaluate(() => (window as unknown as Gate).release!())
      const waiting = () => page.evaluate(() => (window as unknown as Gate).waiting)
      await input.fill('保留编辑A')
      await expect.poll(waiting).toBe(1)
      await w.call('outline.save', { ...b, rows: [base, note('new', '助手新增')] })
      await release()
      await expect.poll(waiting).toBe(2)
      if (month) {
        await page.getByRole('button', { name: '月历', exact: true }).click()
        const cell = page.locator('[data-date="2026-12-22"]')
        const box = page.getByRole('checkbox', { name: '当日完成 日程复核' })
        if (!(await box.isVisible())) await cell.locator('.rest').click()
        await box.click()
        if (await page.getByRole('dialog').isVisible()) await page.keyboard.press('Escape')
      } else await page.getByLabel('大纲行 日程复核').fill('保留编辑B')
      await release()
      await expect.soft(page.locator('.saveError')).toContainText('其他客户端', { timeout: 2800 })
      expect(JSON.stringify((await w.call('outline.get', a)).groups)).toContain('保留编辑A')
      expect(JSON.stringify((await w.call('outline.get', b)).groups)).toContain('助手新增')
      if (!month) await expect(page.getByLabel('大纲行 保留编辑B')).toBeVisible()
    },
  )

test('outdenting a subtree leaves later siblings with their original parent', async ({ page, w }) => {
  await w.open('today')
  const scope = { date, project: '' }
  await w.call('outline.save', {
    ...scope,
    rows: [
      note('p', '父项'),
      note('a', '提升项', 1),
      note('c', '原子项', 2),
      note('b', '其他同级', 1),
      note('z', '尾部'),
    ],
  })
  const input = page.getByLabel('大纲行 提升项')
  await input.focus()
  await page.keyboard.press('Shift+Tab')
  await expect
    .poll(
      async () => {
        const result = await w.call('outline.get', scope)
        const rows = (result.groups as { rows: ReturnType<typeof note>[] }[])[0].rows
        return rows.map((r) => r.id + r.depth)
      },
      { timeout: 1900 },
    )
    .toEqual(['p0', 'b1', 'a0', 'c1', 'z0'])
  await expect(input).toBeFocused()
  await page.getByLabel('折叠 提升项').click()
  await expect(page.getByLabel('大纲行 其他同级')).toBeVisible()
  await expect(page.getByLabel('大纲行 原子项')).toHaveCount(0)
})
