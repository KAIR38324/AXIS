import { test, expect } from './fixtures'

test.beforeEach(async ({ page, w }) => {
  await w.open('today')
  await w.call('outline.save', {
    date: '2026-12-21',
    project: '',
    rows: [
      { id: 'a', kind: 'todo', text: '校对设计稿', min: 45, depth: 0 },
      { id: 'b', kind: 'note', text: '确认细节', depth: 1 },
      { id: 'c', kind: 'todo', text: '同步进度', depth: 0 },
    ],
  })
  await expect(page.getByLabel('大纲行 校对设计稿')).toBeVisible()
})
test('a form owns focus and preserves its draft on search shortcuts', async ({ page }) => {
  const opener = page.locator('.addmain')
  await opener.click()
  const dialog = page.getByRole('dialog')
  const text = dialog.getByLabel('待办名称')
  await text.fill('不要丢失')
  await page.keyboard.press('Control+k')
  await expect(text).toHaveValue('不要丢失', { timeout: 1300 })
  const first = dialog.getByRole('button', { name: '关闭' })
  const last = dialog.getByRole('button', { name: '添加待办' })
  await last.focus()
  await page.keyboard.press('Tab')
  await expect(first).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await expect(last).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(opener).toBeFocused()
  await expect(dialog).toHaveCount(0)
})
test('menu arrows wrap, focus returns on escape, and dismissal cannot click through', async ({ page }) => {
  const opener = page.getByRole('button', { name: '更多选项' })
  await opener.click()
  const choices = page.getByRole('menu').locator('button:enabled')
  await expect(choices.first()).toBeFocused({ timeout: 1100 })
  await page.keyboard.press('ArrowUp')
  await expect(choices.last()).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(choices.first()).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(opener).toBeFocused()
  await opener.click()
  const b = (await page.locator('.addmain').boundingBox())!
  await page.mouse.click(b.x + 1, b.y + b.height / 2)
  await expect(page.locator('.shade')).toHaveCount(0)
})
test('drag cancellation clears insertion indicator and reordering animates once', async ({ page }) => {
  const row = page.locator('.row').filter({ has: page.getByLabel('大纲行 校对设计稿') })
  const source = page.getByLabel('行选项 同步进度')
  const transfer = await page.evaluateHandle(() => new DataTransfer())
  await source.dispatchEvent('dragstart', { dataTransfer: transfer })
  await row.dispatchEvent('dragover', { dataTransfer: transfer })
  await expect(row).toHaveClass(/drop/)
  await source.dispatchEvent('dragend', { dataTransfer: transfer })
  await expect(row).not.toHaveClass(/drop/, { timeout: 1000 })
  await page.evaluate(() => {
    const animate = Element.prototype.animate
    Element.prototype.animate = function (frames, timing) {
      if (this.matches('.jot .row') && typeof timing === 'object')
        this.setAttribute('data-test-move', String(timing.duration))
      return animate.call(this, frames, timing)
    }
  })
  await source.dragTo(row)
  await expect(page.locator('.jot .row').first()).toHaveAttribute('data-test-move', '165')
  await expect(page.locator('.jot textarea').first()).toHaveValue('同步进度')
  await expect(page.locator('.drop')).toHaveCount(0)
  await expect(page.locator('.jot textarea').last()).toHaveValue('确认细节')
})
for (const reduced of [false, true])
  test('continuous view, date, row, menu and dialog transitions, reduced=' + reduced, async ({ page }, info) => {
    await page.emulateMedia({ reducedMotion: reduced ? 'reduce' : 'no-preference' })
    await page.evaluate(() => {
      const marks = new Set<string>()
      const probe = { frames: 0, missing: 0, marks, stop: false }
      Object.assign(window, { probe })
      function frame() {
        const panel = document.querySelector('.pageBody,.monthPage')
        if (!panel || !panel.getBoundingClientRect().height || Number(getComputedStyle(panel).opacity) === 0)
          probe.missing++
        probe.frames++
        for (const a of document.getAnimations()) {
          if (!(a.effect instanceof KeyframeEffect)) continue
          const el = a.effect.target
          if (!el || (!el.closest('.dailyDemo') && !el.hasAttribute('data-exiting'))) continue
          const ms = Math.round(Number(a.effect.getTiming().duration))
          if (ms) marks.add((el.getAttribute('class') || el.tagName) + '/' + ms)
        }
        if (!probe.stop) requestAnimationFrame(frame)
      }
      requestAnimationFrame(frame)
    })
    const button = (name: string) => page.getByRole('button', { name, exact: true })
    await button('折叠 校对设计稿').click()
    await expect(page.getByLabel('大纲行 确认细节')).toHaveCount(0)
    await button('展开 校对设计稿').click()
    await page.getByRole('checkbox', { name: '当日完成 校对设计稿' }).click()
    await button('更多选项').click()
    await expect(page.getByRole('menu')).toBeVisible()
    await page.keyboard.press('Escape')
    await page.locator('.addmain').click()
    await expect(page.getByLabel('待办名称')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.locator('[data-exiting]')).toHaveCount(0)
    await button('后一天').click()
    await button('前一天').click()
    await page.evaluate(async () => {
      const tabs = document.querySelectorAll<HTMLButtonElement>('.axis-top .switch button')
      for (let i = 0; i < 6; i++) {
        tabs[1 - (i % 2)].click()
        await new Promise(requestAnimationFrame)
      }
    })
    await expect(page.locator('.pageBody')).toBeVisible()
    await page.evaluate(async () => {
      await Promise.allSettled(document.getAnimations().map((a) => a.finished))
    })
    const result = await page.evaluate(() => {
      const p = (window as any).probe
      p.stop = true
      return { ...p, marks: [...p.marks] as string[] }
    })
    console.log('motion-sample', JSON.stringify(result))
    expect(result.frames).toBeGreaterThan(5)
    expect(result.missing).toBe(0)
    if (reduced) expect(result.marks).toEqual([])
    else
      for (const mark of [
        /monthPage.*210/,
        /pageBody.*210/,
        /popover.*160/,
        /dialog.*200/,
        /\/145$/,
        /svg.*230/i,
        /twist.*180/,
      ])
        expect(
          result.marks.some((s) => mark.test(s)),
          String(mark),
        ).toBe(true)
  })

test('feedback appears and exits on time and search can reveal folded descendants', async ({ page, w }) => {
  const first = page.getByLabel('大纲行 校对设计稿')
  await first.focus()
  await page.keyboard.press('Tab')
  const notice = page.locator('.hint')
  await expect(notice).toContainText('同级')
  const timings = await notice.evaluate((el) =>
    el.getAnimations().map((a) => [a.effect?.getTiming().duration, a.effect?.getTiming().delay]),
  )
  expect(timings).toEqual([
    [200, 0],
    [150, 3500],
  ])
  const motion = await notice.evaluate((el) =>
    el.getAnimations().map((a) =>
      (a.effect as KeyframeEffect)
        .getKeyframes()
        .map((k) => k.transform)
        .filter((v) => v && v !== 'none'),
    ),
  )
  expect.soft(motion).toEqual([['translateY(10px)'], ['translateY(6px)']])
  await notice.evaluate((el) => el.setAttribute('data-test-first', 'true'))
  await page.keyboard.press('Tab')
  await expect.soft(notice).not.toHaveAttribute('data-test-first', 'true', { timeout: 750 })
  await expect(notice).toHaveCount(0, { timeout: 5200 })
  await page.getByLabel('折叠 校对设计稿').click()
  await expect(page.getByLabel('大纲行 确认细节')).toHaveCount(0)
  await expect
    .poll(async () => JSON.stringify((await w.call('outline.get', { date: '2026-12-21', project: '' })).groups))
    .toContain('"folded":true')
  await page.keyboard.press('Control+k')
  await page.getByRole('dialog').locator('input').fill('确认细节')
  await page.getByRole('dialog').locator('.matches button').first().click()
  await expect(page.locator('.found textarea')).toHaveValue('确认细节', { timeout: 1700 })
  await expect(page.getByLabel('折叠 校对设计稿')).toBeVisible()
  expect(JSON.stringify((await w.call('outline.get', { date: '2026-12-21', project: '' })).groups)).toContain(
    '"folded":true',
  )
})
