import { test, expect } from './fixtures'

test('Host', async ({ page, w }) => {
  await w.open('gantt')
  expect(await w.call('get', { id: 'T2' })).toMatchObject({ name: '设备选型' })
  await expect(page.getByRole('button', { name: 'B独有' })).toBeVisible()
  await page.getByRole('button', { name: '新建项目' }).first().click()
  const name = page.getByRole('textbox', { name: '项目名称' })
  await name.fill('Focus')
  await name.press('f')
  await expect(page.locator('[data-axis-draft]')).toHaveValue('Focusf')
  await page.keyboard.press('Escape')
  await expect(name).toHaveValue('Focusf')
  await expect.poll(async () => (await w.call('status', {})).draft).toBe(true)
  await name.press('Enter')
  await expect(page.getByRole('button', { name: 'Focusf' }).first()).toBeVisible()
  await expect.poll(async () => (await w.call('status', {})).draft).toBe(false)
  expect(await w.call('project.create', { name: '订阅刷新' })).toMatchObject({ revision: 3 })
  await expect(page.getByRole('button', { name: '订阅刷新' })).toBeVisible()
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await expect(page.getByRole('dialog')).toContainText('数据目录')
})

test('u1', async ({ page, w }, info) => {
  await page.setViewportSize({ width: 985, height: 889 })
  await w.open('gantt')
  await expect(page.getByRole('columnheader', { name: '负责人' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'AXIS AI' })).toHaveCount(0)
  const side = page.getByTestId('side')
  const handle = page.getByRole('separator', { name: '侧栏宽度' })
  async function measure(width: number, frozen: number) {
    await expect(side).toHaveCSS('width', width + 'px')
    await expect(page.getByTestId('fixed-head')).toHaveCSS('width', frozen + 'px')
    for (const name of ['偏差', '负责人', '结束日']) {
      const label = page.getByRole('columnheader', { name })
      await expect(label).toBeInViewport({ ratio: 1 })
      expect(await label.evaluate(e => e.scrollWidth <= e.clientWidth)).toBe(true)
    }
  }
  await expect(page.getByText('设备选型', { exact: true }).first()).toBeVisible()
  await measure(205, 322)
  await page.screenshot({ path: info.outputPath('compact.png') })
  for (const [x, width] of [[620, 315], [20, 182]]) {
    await handle.hover()
    await page.mouse.down()
    await page.mouse.move(x, 300, { steps: 4 })
    await page.mouse.up()
    await measure(width, 322)
  }
  await handle.dblclick()
  expect(await side.evaluate(e => e.getBoundingClientRect().width)).toBe(205)
  await page.getByRole('button', { name: '收起侧栏' }).click()
  await expect(side).toBeHidden()
  await expect(page.getByTestId('fixed-head')).toHaveCSS('width', '333px')
  await page.getByRole('button', { name: '展开侧栏' }).click()
  await page.setViewportSize({ width: 1440, height: 900 })
  await measure(205, 358)
  await page.mouse.move(3, 3)
  await page.screenshot({ path: info.outputPath('workspace.png') })
  await page.keyboard.press('f')
  await expect(page.getByRole('navigation', { name: '项目' })).toBeHidden()
  await page.keyboard.press('f')
  await measure(205, 358)
  await page.getByRole('button', { name: '聚焦', exact: true }).click()
  await expect(page.getByRole('row', { selected: true })).toBeInViewport()
  await page.keyboard.press('f')
  await page.keyboard.press('Escape')
  await expect(side).toBeVisible()
  await expect(page.getByRole('row', { selected: true })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('row', { selected: true })).toHaveCount(0)
})

test('density and narrow navigation', async ({ page, w }) => {
  await w.open('gantt')
  await page.getByRole('button', { name: '密度' }).click()
  await page.getByRole('button', { name: '紧凑' }).click()
  await expect(page.getByRole('row').filter({ hasText: '设备选型' })).toHaveCSS('height', '32px')
  await page.setViewportSize({ width: 900, height: 740 })
  await expect(page.getByTestId('side')).toBeHidden()
  await page.getByRole('button', { name: '展开侧栏' }).click()
  await expect(page.getByTestId('side')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByTestId('side')).toBeHidden()
  await page.setViewportSize({ width: 390, height: 844 })
  await expect(page.getByTestId('fixed-head')).toHaveCSS('width', '136px')
  await page.reload()
  await expect(page.getByRole('main',{name:'开始'})).toBeVisible()
  await page.getByRole('button',{name:'项目总览',exact:true}).click()
  await expect(page.getByRole('heading', { name: '甘特图' })).toBeVisible()
  await expect(page.getByRole('button',{name:'切换项目'})).toHaveText('总览')
  await page.getByRole('button',{name:'展开侧栏'}).click()
  await page.getByRole('button',{name:'任务表格',exact:true}).click()
  await expect(page.getByRole('heading',{name:'任务表格'})).toBeVisible()
})

test('table and project switch', async ({ page, w }) => {
  await w.open('table')
  const item = page.getByRole('row').filter({ hasText: '设备选型' })
  await expect(item).toHaveCSS('height', '45px')
  await page.getByRole('button', { name: 'B独有' }).click()
  await expect(page.getByText('B-task', { exact: true })).toBeVisible()
  await expect(item).toHaveCount(0)
  await page.getByRole('button', { name: '全部项目' }).click()
  await expect(item).toHaveCount(1)
  await page.getByRole('button', { name: '密度' }).click()
  await page.getByRole('button', { name: '宽松' }).click()
  await expect(item).toHaveCSS('height', '53px')
  await page.getByRole('button', { name: '显示列' }).click()
  await page.getByRole('button', { name: '开始日' }).click()
  await page.getByRole('button', { name: '显示列' }).click()
  await expect(page.getByRole('button', { name: '开始日' })).toBeHidden()
  await expect(page.getByRole('columnheader', { name: '开始日' })).toBeVisible()
})

test('a slow or failed read cannot show rows from another project or view', async ({ page, w }) => {
  await w.open('gantt')
  const oldRow = page.getByRole('row').filter({ hasText: '设备选型' })
  const newRow = page.getByRole('row').filter({ hasText: 'B-task' })
  const count = page.locator('footer').getByText(/项任务/)
  await expect(oldRow).toBeVisible()
  await expect(count).toBeVisible()

  // Hold the actual Host reply at the IPC boundary, then drop it once.
  async function holdRead() {
    await page.evaluate(() => {
      const ipc = window as unknown as { axisDispatch(req: { op: string }): Promise<unknown> }
      const send = ipc.axisDispatch
      ipc.axisDispatch = async req => {
        const reply = await send(req)
        if (req.op !== 'view.read') return reply
        ipc.axisDispatch = send
        await new Promise<void>(resolve => {
          window.addEventListener('drop-read', () => resolve(), { once: true })
          document.body.dataset.held = 'true'
        })
        delete document.body.dataset.held
        throw new Error('Interrupted view.read')
      }
    })
  }
  async function checkAndRetry() {
    await expect(page.locator('body')).toHaveAttribute('data-held', 'true')
    await expect(page.getByRole('row')).toHaveCount(0)
    await expect(count).toBeHidden()
    await page.evaluate(() => window.dispatchEvent(new Event('drop-read')))
    await expect(page.getByRole('alert')).toContainText('无法读取本地项目')
    await expect(page.getByRole('row')).toHaveCount(0)
    await expect(count).toBeHidden()
    await page.getByRole('button', { name: '重新加载' }).click()
    await expect(page.getByRole('alert')).toHaveCount(0)
    await expect(newRow).toBeVisible()
    await expect(count).toHaveText('1 项任务')
  }

  await holdRead()
  await page.getByRole('button', { name: 'B独有' }).click()
  await expect(page.locator('header')).toContainText('B独有')
  await checkAndRetry()
  await expect(oldRow).toHaveCount(0)
  await holdRead()
  await page.getByRole('button', { name: '任务表格' }).click()
  await expect(page.locator('header')).toContainText('任务表格')
  await checkAndRetry()
})
