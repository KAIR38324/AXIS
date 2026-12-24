import { test, expect } from './fixtures'

const date = '2026-12-21'
const note = (id: string, text: string, depth = 0) => ({ id, kind: 'note', text, depth })
const todo = (id: string, text: string, min = 20) => ({ ...note(id, text), kind: 'todo', min, actual: 8 })
type Item = ReturnType<typeof note> & { min?: number; actual?: number }

test('a project scoped navigation opens that project for a single day and the whole month', async ({
  page,
  w,
}) => {
  await w.open('today')
  for (const project of ['A', 'B']) {
    await w.call('outline.save', { date, project, rows: [todo('note', '检查' + project)] })
  }
  const navigate = async (view: string, project?: string) => {
    await page.evaluate(
      (target) => {
        type Dispatch = (request: unknown) => Promise<{ events: unknown[] }>
        const host = window as unknown as { axisDispatch: Dispatch }
        const invoke = host.axisDispatch
        host.axisDispatch = async (req) => {
          host.axisDispatch = invoke
          const data = await invoke(req)
          data.events.push({ opId: 'navigate', target, ids: [], revision: 0 })
          return data
        }
      },
      { view, project, date },
    )
    await w.call('status', {})
  }
  await expect(page.getByLabel('大纲行 检查B')).toBeVisible()
  await navigate('day', 'B')
  await expect(page.getByLabel('大纲行 检查A')).toHaveCount(0)
  await expect(page.getByLabel('大纲行 检查B')).toBeVisible()
  await navigate('month', 'B')
  await expect(page.locator('.monthgrid')).toBeVisible()
  await expect(page.getByRole('checkbox', { name: '当日完成 检查A' })).toHaveCount(0)
  await expect(page.getByRole('checkbox', { name: '当日完成 检查B' })).toBeVisible()
  await navigate('day')
  await expect(page.getByLabel('大纲行 检查A')).toBeVisible()
})

test('rows with equal IDs in distinct groups keep editing and search focus in their own project', async ({
  page,
  w,
}) => {
  await w.open('today')
  for (const project of ['A', 'B']) {
    const rows = [note('shared', '计划' + project), note('second', '核对' + project)]
    expect((await w.call('outline.save', { date, project, rows })).code).toBeUndefined()
  }
  const cursor = page.getByLabel('大纲行 计划B', { exact: true })
  await cursor.focus()
  await cursor.press('End')
  await cursor.press('ArrowDown')
  await expect(page.getByLabel('大纲行 核对B', { exact: true })).toBeFocused()
  await page.keyboard.insertText('只编辑乙')
  await expect
    .poll(async () => JSON.stringify((await w.call('outline.get', { date, project: 'B' })).groups))
    .toContain('只编辑乙')
  expect(JSON.stringify((await w.call('outline.get', { date, project: 'A' })).groups)).not.toContain('只编辑乙')
  await page.keyboard.press('Control+k')
  await page.getByRole('dialog').getByRole('textbox').fill('计划B')
  await page.keyboard.press('Enter')
  await expect(page.locator('.row.found textarea')).toHaveValue('计划B')
})

test('open time form never writes by outdated index when a second client inserts before the row', async ({
  page,
  w,
}) => {
  await w.open('today')
  const rows = [todo('a', '初稿'), todo('b', '终稿', 30)]
  const save = (items: Item[]) => w.call('outline.save', { date, project: '', rows: items })
  await save(rows)
  await page.getByTitle('编辑工时 · 终稿', { exact: true }).click()
  const modal = page.getByRole('dialog', { name: '当天工时' })
  await modal.getByLabel('预计投入（小时）').fill('1.33')
  await save([note('new', '其他客户端新行'), ...rows])
  await expect(page.locator('.jot .write').first()).toHaveValue('其他客户端新行')
  await modal.getByRole('button', { name: '保存' }).click()
  const read = async () =>
    ((await w.call('outline.get', { date, project: '' })).groups as { rows: Item[] }[])[0].rows
  await expect.poll(async () => (await read()).map((x) => x.min ?? null)).toEqual([null, 20, 80])
})

test('conflicting edit leaves the form draft recoverable', async ({ page, w }) => {
  await w.open('today')
  const save = (text: string) => w.call('outline.save', { date, project: '', rows: [todo('x', text)] })
  await save('上一次')
  await page.getByTitle('编辑工时 · 上一次').click()
  const dialog = page.getByRole('dialog', { name: '当天工时' })
  const field = dialog.getByLabel('预计投入（小时）')
  await field.fill('0.75')
  await save('已在别处改名')
  await expect(page.locator('.jot .write')).toHaveValue('已在别处改名')
  await dialog.getByRole('button', { name: '保存' }).click()
  await expect(field).toHaveValue('0.75')
  await expect(dialog.getByRole('alert')).toBeVisible()
  const rows = ((await w.call('outline.get', { date, project: '' })).groups as { rows: Item[] }[])[0].rows
  expect(rows[0].min).toBe(20)
})

test('multiline paste keeps unselected text, identity, time and existing children', async ({ page, w }) => {
  await w.open('today')
  await w.call('outline.save', { date, project: '', rows: [todo('main', '前选择后'), note('child', '旧子项', 1)] })
  const input = page.getByLabel('大纲行 前选择后')
  await input.focus()
  await input.evaluate((el: HTMLTextAreaElement) => {
    el.setSelectionRange(1, 3)
    const data = new DataTransfer()
    data.setData('text/plain', '第一行\n  - 嵌套\n第二行')
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }))
  })
  await expect
    .poll(async () => JSON.stringify((await w.call('outline.get', { date, project: '' })).groups))
    .toContain('第二行后')
  const rows = ((await w.call('outline.get', { date, project: '' })).groups as { rows: Item[] }[])[0].rows
  expect(rows[0]).toMatchObject({ id: 'main', text: '前第一行', min: 20, actual: 8, kind: 'todo' })
  expect(rows.find((r) => r.id === 'child')).toMatchObject({ text: '旧子项', depth: 1 })
  expect(rows.find((r) => r.text === '嵌套')).toMatchObject({ kind: 'bullet', depth: 1 })
})

test('composition, fast typing, cross-month navigation and failed writes preserve the original draft', async ({
  page,
  w,
}) => {
  await w.open('today')
  await page.getByRole('button', { name: '写下想法或待办…' }).click()
  const line = page.locator('.jot .write').first()
  await line.evaluate((el: HTMLTextAreaElement) => {
    el.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }))
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', isComposing: true, bubbles: true }))
  })
  await page.keyboard.insertText('输入法候选')
  await expect(page.locator('.jot textarea')).toHaveCount(1)
  await page.waitForTimeout(380)
  expect(JSON.stringify((await w.call('outline.get', { date, project: '' })).groups)).not.toContain('输入法候选')
  await line.evaluate((el) =>
    el.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: '输入法候选' })),
  )
  await line.press('End')
  await page.keyboard.type('-0123456789')
  await expect
    .poll(async () => JSON.stringify((await w.call('outline.get', { date, project: '' })).groups))
    .toContain('输入法候选-0123456789')
  await page.evaluate(() => {
    const w = window as unknown as { axisDispatch: (req: { op: string }) => Promise<unknown> }
    const orig = w.axisDispatch
    w.axisDispatch = (req) =>
      req.op === 'outline.save'
        ? Promise.resolve({ data: { code: 'TEST', message: '写入失败' }, events: [] })
        : orig(req)
  })
  await line.fill('未保存的笔记')
  await page.getByLabel('清单日期').fill('2027-04-01')
  await expect(page.getByRole('alert')).toContainText('写入失败')
  await expect(page.getByLabel('清单日期')).toHaveValue(date)
  await expect(line).toHaveValue('未保存的笔记')
})

test('timer explains a remote deletion and can be released without trapping the user', async ({ page, w }) => {
  await w.open('today')
  const save = (rows: Item[]) => w.call('outline.save', { date, project: '', rows })
  await save([todo('timing', '通话')])
  await page.getByRole('button', { name: '开始计时 通话' }).click()
  await expect(page.locator('.ongoing')).toBeVisible()
  await save([])
  await expect(page.locator('.jot textarea')).toHaveCount(0)
  await page.locator('.ongoing').click()
  await expect(page.getByRole('status')).toContainText('未写入')
  await expect(page.locator('.ongoing')).toHaveCount(0)
  expect((await w.call('outline.get', { date, project: '' })).groups).toEqual([])
})

test('an empty day explains optional hours and makes room for personal todos', async ({ page, w }) => {
  await w.open('today')
  await page.getByLabel('清单日期').fill('2030-01-03')
  const empty = page.locator('.emptyDay')
  await expect(empty).toBeVisible()
  await expect.soft(empty).toContainText('工时', { timeout: 750 })
  await w.call('outline.save', {
    date: '2030-01-03',
    project: '',
    rows: [{ kind: 'todo', id: 'one', depth: 0, text: '回访客户' }],
  })
  await expect(page.getByLabel('大纲行 回访客户')).toBeVisible()
  await expect(empty).toHaveCount(0, { timeout: 900 })
})

test('an open project time editor cannot overwrite another client’s newer slots', async ({ page, w }) => {
  await w.open('today')
  await page.getByTestId('hours-E').click()
  const dialog = page.getByRole('dialog')
  await dialog.getByText('添加时间段').click()
  const start = dialog.getByLabel('开始时间 1')
  await start.fill('09:00')
  await dialog.getByLabel('结束时间 1').fill('10:00')
  const other = await w.call('block.set', { date, id: 'E', slots: [['13:00', '14:00']] })
  expect(other.code).toBeUndefined()
  await expect(page.locator('.scheduled').filter({ hasText: '13:00' })).toBeVisible()
  await dialog.getByText('保存时段').click()
  await expect(dialog.getByRole('alert')).toBeVisible({ timeout: 2000 })
  await expect(start).toHaveValue('09:00')
  const saved = await w.call('agenda', { date, count: 1 })
  expect(JSON.stringify(saved.days)).toContain('13:00')
})

test('a working-day form never borrows a revision from a later calendar update', async ({ page, w }) => {
  await w.open('today')
  await page.getByRole('button', { name: '工作日历' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByText('单日调整').click()
  const field = dialog.getByLabel('当日可用分钟')
  await field.fill('120')
  const change = await w.call('override', { date, work: true, available: 420 })
  expect(change.code).toBeUndefined()
  await expect(page.getByTestId('available')).toHaveText('7 小时')
  await dialog.getByText('保存当日').click()
  await expect(dialog.getByRole('alert')).toBeVisible({ timeout: 2000 })
  await expect(field).toHaveValue('120')
  expect((await w.call('day', { date })).available).toBe(420)
})
