import { test as base, expect } from '@playwright/test'
import { execFileSync, spawn } from 'node:child_process'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
import { join } from 'node:path'
import { mkdirSync } from 'node:fs'
import type { Args, Change, Data } from '../ui/src/bridge'

export { expect }

interface Workspace {
  hold(op: string): { pending: Promise<void>; release(): void }
  open(view: string): Promise<void>
  call(op: string, args: Args): Promise<Data>
  drag(id: string, days: number, mode: string): Promise<Data>
}
type Reply = { data: Data; events: Change[] }

export const test = base.extend<{ w: Workspace; blank:boolean }, { driver: string }>({
  blank: [false,{option:true}],
  driver: [async ({}, use) => {
    execFileSync('cargo', ['build', '--offline', '--locked', '-p', 'axis-desktop', '--example', 'ui_driver'])
    await use(join(process.env.CARGO_TARGET_DIR ?? 'target', 'debug', 'examples',
      process.platform === 'win32' ? 'ui_driver.exe' : 'ui_driver'))
  }, { scope: 'worker' }],

  context: async ({ browser, baseURL, timezoneId }, use) => {
    // Reuse only the browser process. Every test has fresh cookies, storage and Host.
    const context = await browser.newContext({ baseURL, timezoneId, serviceWorkers: 'block' })
    try {
      await context.route('**/*', route => new URL(route.request().url()).origin === baseURL
        ? route.continue() : route.abort())
      await use(context)
    } finally {
      await context.close()
    }
  },

  w: async ({ page, driver, blank }, use, info) => {
    const temp = info.outputPath('host')
    mkdirSync(temp, { recursive: true })
    const child = spawn(driver, blank?['--empty']:[], {
      windowsHide: true, env: { ...process.env, TEMP: temp, TMP: temp, TMPDIR: temp },
    })
    child.stderr.pipe(process.stderr)
    const closed = once(child, 'close')
    const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]()
    // One request at a time so a subscription refresh cannot steal another reply.
    let pending = Promise.resolve()
    const gates = new Map<string, () => Promise<void>>()
    function dispatch(req: Data) {
      const next = pending.then(async () => {
        child.stdin.write(JSON.stringify(req) + '\n')
        const line = await lines.next()
        if (line.done) throw new Error('Host driver closed')
        await gates.get(String(req.op))?.()
      return JSON.parse(line.value) as Reply
      })
      pending = next.then(() => {}, () => {})
      return next
    }
    try {
      await page.exposeFunction('axisDispatch', dispatch)
      await page.addInitScript(() => {
        const host = window as unknown as {
          axisDispatch(req: Data): Promise<Reply>
          __TAURI_INTERNALS__: unknown
        }
        const handlers: ((e: { payload: Change }) => void)[] = []
        const listeners = new Set<number>()
        host.__TAURI_INTERNALS__ = {
          transformCallback: (callback: typeof handlers[number]) => handlers.push(callback) - 1,
          async invoke(cmd: string, args: { req: Data; handler: number; event: string }) {
          if (cmd === 'plugin:event|listen' && args.event === 'axis-login') return args.handler
          if (cmd === 'plugin:event|listen' && args.event === 'axis-change') {
              listeners.add(args.handler)
              return args.handler
            }
            if (cmd !== 'dispatch') throw new Error('Unexpected IPC command ' + cmd)
            const { data, events } = await host.axisDispatch(args.req)
            for (const payload of events) listeners.forEach(id => handlers[id]({ payload }))
            return data
          },
        }
      })
      const call: Workspace['call'] = (op, args) => page.evaluate(async ([op, args]) => {
        const path = '/src/bridge.ts'
        return (await import(path)).call(op, args)
      }, [op, args] as const)
      await use({
        hold(op) {
          let release!: () => void
          const wait = new Promise<void>(resolve => { release = resolve })
          const pending = new Promise<void>(resolve => {
            gates.set(op, () => { gates.delete(op); resolve(); return wait })
          })
          return { pending, release }
        },
        async open(view) {
          await page.goto('/')
          await expect(page.locator('[data-axis-ready]')).toBeVisible()
          await expect(page.getByRole('main',{name:'开始'})).toBeVisible()
          if(view==='start')return
          await page.getByRole('button',{name:'项目总览',exact:true}).click()
          if(view==='overview')return
          if(view!=='mixTree'){
            await page.getByRole('button',{name:'切换项目',exact:true}).click()
            await page.locator('.project-switch .axis-menu').getByRole('button',{name:'A',exact:true}).click()
            await expect(page.locator('.project-switch > button')).toHaveText('A')
            await expect(page.locator('[data-testid="project-A"]')).toHaveCount(0)
          }
      if (view.startsWith('editor-')) {
        await page.getByTestId('row-'+view.slice(7)).locator('.task-name').click()
        await page.getByRole('button',{name:'打开完整页'}).click()
        await expect(page.getByTestId('body')).toBeEditable()
        return
      }
          if (view === 'sixHours' || view === 'today') {
            await expect(page.getByTestId('row-T2')).toBeVisible()
            const date = '2026-12-21'
            if (view === 'sixHours') {
              const other = await call('task.create',{parent:'B',name:'方案对接',start:date,end:date})
              for (const [id,min] of [['E',120],[other.id,180]]) {
                expect((await call('lock',{id,date,min})).code).toBeUndefined()
              }
            }
            const open = page.getByRole('button',{name:'我的一天',exact:true})
            await expect(open).toBeVisible()
            await open.click()
            await page.getByLabel('清单日期').fill(date)
            await expect(page.getByTestId('planned')).toBeVisible()
            return
          }
          if (view === 'month') {
            await page.getByRole('button', { name: '月', exact: true }).click({ timeout: 4000 })
            return
          }
          if (view === 'leap') {
            await page.getByRole('button', { name: '选择日期' }).click()
            await page.getByLabel('跳转日期').fill('2028-02-29', { timeout: 4000 })
            await page.getByRole('button', { name: '跳转' }).click()
            return
          }
          if (view === 'mixTree') {
            await page.getByRole('button', { name: '全部项目' }).click()
            await page.getByRole('button', { name: '选择项目' }).click({ timeout: 4000 })
            await page.getByLabel('全选项目').uncheck()
            await page.getByLabel('G1', { exact: true }).check()
            await page.getByLabel('G2', { exact: true }).check()
            await page.getByRole('button', { name: '应用组合' }).click()
            await expect(page.getByRole('button', { name: '选择项目' })).toHaveText('已选 2 个项目')
            return
          }
          const name = { gantt: '甘特图', table: '任务表格', milestones: '里程碑' }[view]
          if (!name) throw new Error('Unknown view: ' + view)
          if (!await page.getByRole('heading', { name }).isVisible()) {
            const button = page.getByRole('button', { name, exact: true })
            if (!await button.isVisible()) await page.getByRole('button', { name: '展开侧栏' }).click()
            await button.click()
            await expect(page.getByRole('heading', { name })).toBeVisible()
          }
        },
        call,
        async drag(id, days, mode) {
          const bar = page.getByTestId('bar-' + id)
          await bar.scrollIntoViewIfNeeded()
          const box = await bar.boundingBox()
          if (!box) throw new Error('No visible bar: ' + id)
          const step = Number(await page.getByTestId('axis').getAttribute('data-day-width'))
          if (!(step > 0)) throw new Error('Missing timeline scale')
          const x = box.x + box.width / 2
          const y = box.y + box.height / 2
          const before = await call('get', { id })
          await page.mouse.move(x, y)
          await page.mouse.down()
          await page.mouse.move(x + days * step, y, { steps: 4 })
          const tips = await page.getByRole('tooltip').count()
          if (mode === 'reverse-cancel') {
            await page.mouse.move(x - days * step, y, { steps: 6 })
            await page.keyboard.press('Escape')
          }
          await page.mouse.up()
          const after = await call('get', { id })
          const comparison = await call('compare', { id })
          return { tips, writes: Number(after.revision) - Number(before.revision), end: after.end, delta: comparison.delta }
        },
      })
    } finally {
      // Reload can still have pending view or draft calls when an assertion passes.
      await page.close()
      await pending
      child.stdin.end()
      await closed
    }
  },
})
