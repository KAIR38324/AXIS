import { test, expect } from './fixtures'

test('daily outline persists nested Markdown and reflects calendar and external edits', async ({
  page,
  w,
}, info) => {
  await w.open('today')
  await expect(page.getByRole('button', { name: '每日大纲' })).toBeVisible({ timeout: 3000 })
  await page.getByRole('button', { name: '写下想法或待办…' }).click()
  await page.keyboard.type('- [ ] ')
  await page.keyboard.insertText('追报价')
  await page.keyboard.press('Enter')
  await page.keyboard.press('Tab')
  await page.keyboard.insertText('确认 **到货日期**')
  await page.keyboard.press('Escape')
  await expect(page.getByText('到货日期', { exact: true })).toBeVisible()
  await expect
    .poll(async () => JSON.stringify((await w.call('outline.get', { date: '2026-12-21', project: '' })).groups))
    .toContain('到货日期')
  await w.open('today')
  await page.getByRole('button', { name: '折叠 追报价' }).click()
  await expect(page.getByText('到货日期', { exact: true })).toBeHidden()
  await page.getByRole('button', { name: '展开 追报价' }).click()
  await page.getByRole('checkbox', { name: '当日完成 追报价', exact: true }).check()
  const get = () => w.call('outline.get', { date: '2026-12-21', project: '' })
  await expect.poll(async () => JSON.stringify((await get()).groups)).toContain('"done":true')
  const groups = (await get()).groups as Array<{ rows: { text: string; depth: number }[] }>
  expect(groups[0].rows[1].depth).toBe(1)
  groups[0].rows[0].text = '助手已更新'
  expect(
    (await w.call('outline.save', { date: '2026-12-21', project: '', rows: groups[0].rows })).code,
  ).toBeUndefined()
  await expect(page.getByRole('textbox', { name: '大纲行 助手已更新', exact: true })).toHaveValue('助手已更新')
  await page.getByRole('button', { name: '更多 助手已更新' }).click()
  await page.getByRole('button', { name: '转为项目任务' }).click()
  await page.locator('.transfer .matches button').first().click()
  await expect(page.getByLabel('项目任务 助手已更新', { exact: true })).toBeVisible()
  await expect(page.getByText('到货日期', { exact: true })).toBeVisible()
  await page.screenshot({ path: info.outputPath('outline.png') })
})

test('unestimated across days and monthly check stays on its own day', async ({ page, w }, info) => {
  await w.open('today')
  const task = await w.call('task.create', {
    parent: 'A',
    name: '跨日无估时',
    start: '2026-12-20',
    end: '2026-12-22',
  })
  const line = page.getByTestId('hours-' + task.id)
  await expect(line).toHaveText('未估时')
  const total = await page.getByTestId('planned').innerText()
  await page.getByRole('button', { name: '月历', exact: true }).click()
  await page.screenshot({ path: info.outputPath('month.png') })
  for (const date of ['20', '21', '22']) {
    const cell = page.locator('.cell[data-date="2026-12-' + date + '"]')
    const child = cell.getByRole('checkbox', { name: '当日完成 跨日无估时' })
    if (!(await child.count())) {
      await cell.locator('.rest').click()
      const more = page.getByRole('dialog')
      await expect(more.getByText('跨日无估时')).toBeVisible()
      if (date === '21') await more.getByRole('checkbox', { name: '当日完成 跨日无估时' }).click()
      await page.keyboard.press('Escape')
    } else if (date === '21') await child.click()
    else await expect(child).not.toBeChecked()
  }
  await page.getByRole('button', { name: '每日大纲' }).click()
  await expect(page.getByTestId('daily-' + task.id)).toBeChecked()
  await expect(page.getByTestId('planned')).toHaveText(total!)
  await page.getByRole('button', { name: '后一天' }).click()
  await expect(page.getByTestId('daily-' + task.id)).not.toBeChecked()
  await page.getByRole('button', { name: '后一天' }).click()
  await expect(line).toHaveCount(0)
})

test('project creation, renaming, zero override, cross-day personal undo and redo', async ({ page, w }, info) => {
  await w.open('today')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('添加待办').first().click()
  const modal = page.getByRole('dialog')
  await modal.getByLabel('待办名称').fill('项目排版')
  await modal.getByLabel('所属项目').selectOption({ label: 'A' })
  await modal.getByLabel('预计投入').fill('75')
  await modal.getByRole('button', { name: '添加待办' }).click()
  const task = page.getByRole('textbox', { name: '项目任务 项目排版', exact: true })
  await expect(task).toHaveValue('项目排版')
  const row = page.locator('.row.linked').filter({ has: task })
  await expect(row.locator('.estimate')).toHaveText('1 小时 15 分')
  const id = (await row.locator('.estimate').getAttribute('data-testid'))!.slice(6)
  await task.fill('项目排版和校对')
  await expect.poll(async () => (await w.call('get', { id })).name).toBe('项目排版和校对')
  await page.getByTestId('hours-' + id).click()
  await modal.getByLabel('当日投入（分钟）').fill('0')
  await modal.getByText('保存分配').click()
  await expect(page.getByTestId('hours-' + id)).toHaveCount(0)
  await button('写下想法或待办…').click()
  await page.keyboard.insertText('明天复核')
  await button('更多 明天复核').click()
  await button('转为待办').click()
  await button('更多 明天复核').click()
  await button('也安排到次日').click()
  await expect(page.getByRole('menu')).toHaveCount(0)
  await button('后一天').click()
  const note = page.getByLabel('大纲行 明天复核', { exact: true })
  await expect(note).toBeVisible()
  await button('撤销 Ctrl Z').click()
  await expect(note).toHaveCount(0)
  await button('重做 Ctrl Y').click()
  await expect(note).toBeVisible()
  await page.setViewportSize({ width: 985, height: 889 })
  await page.screenshot({ path: info.outputPath('tomorrow.png'), animations: 'disabled' })
})

test('a queued outline save never overwrites an external update in the same group', async ({ page, w }) => {
  await w.open('today')
  const base = { date: '2026-12-21', project: '' }
  const save = (text: string) =>
    w.call('outline.save', { ...base, rows: [{ id: 'one', text, kind: 'note', depth: 0 }] })
  await save('原始记录')
  const input = page.locator('.jot textarea')
  await expect(input).toHaveValue('原始记录')
  await input.fill('本地修改')
  await save('助手修改')
  await expect(page.getByRole('alert')).toContainText('其他客户端')
  await expect(input).toHaveValue('本地修改')
  expect(JSON.stringify((await w.call('outline.get', base)).groups)).toContain('助手修改')
  await page.getByText('放弃本地修改').click()
  await expect(input).toHaveValue('助手修改')
})

test('personal timer works without creating a project task, month opens the correct date', async ({
  page,
  w,
}, info) => {
  await w.open('today')
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('添加待办').first().click()
  const modal = page.getByRole('dialog')
  await modal.getByLabel('待办名称').fill('看样稿')
  await modal.getByLabel('预计投入').fill('15')
  await modal.getByRole('button', { name: '添加待办' }).click()
  await button('开始计时 看样稿').click({ timeout: 3000 })
  await expect(button('停止计时 看样稿')).toHaveAttribute('aria-pressed', 'true')
  await button('停止计时 看样稿').click()
  await expect(button('开始计时 看样稿')).toBeVisible()
  const total = await page.getByTestId('planned').textContent()
  await button('月历').click()
  const cell = page.locator('.cell[data-date="2026-12-21"]')
  await cell.locator('.rest').click()
  await expect(modal.getByText('看样稿')).toBeVisible()
  await modal.getByText('看样稿').click()
  await expect(page.getByTestId('planned')).toHaveText(total!)
  await expect(page.getByLabel('大纲行 看样稿')).toBeVisible()
  await page.setViewportSize({ width: 1120, height: 760 })
  await page.waitForTimeout(250)
  await page.screenshot({ path: info.outputPath('personal.png') })
})
