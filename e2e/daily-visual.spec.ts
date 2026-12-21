import { test, expect } from './fixtures'
import type { Page } from '@playwright/test'

// Check the effective foreground against the closest solid surface.
// Landscape, glyphs and translucent overlays get a separate visual check.
async function contrast(page: Page) {
  return page.locator('.dailyDemo').evaluate((root) => {
    const violations = new Set<string>()
    const lum = (rgb: number[]) =>
      rgb.slice(0, 3).reduce((total, c, i) => {
        const n = c / 255
        return total + [0.2126, 0.7152, 0.0722][i] * (n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4)
      }, 0)
    const rgb = (s: string) => s.match(/\d+(?:\.\d+)?/g)?.map(Number) || []
    for (const element of root.querySelectorAll<HTMLElement>('*')) {
      if (
        !element.getClientRects().length ||
        element.closest('svg, .land, [aria-hidden="true"]:not(.display),[disabled]')
      )
        continue
      const box = element.matches('.box:not(.done)')
      if (!box && ![...element.childNodes].some((n) => n.nodeType === 3 && n.textContent?.trim())) continue
      let bg = [255, 255, 255]
      for (let node: HTMLElement | null = box ? element.parentElement : element; node; node = node.parentElement) {
        const rgba = rgb(getComputedStyle(node).backgroundColor)
        if (rgba.length === 3 || rgba[3] === 1) {
          bg = rgba
          break
        }
      }
      const style = getComputedStyle(element)
      const color = box ? style.borderTopColor : style.color
      const a = lum(rgb(color)),
        b = lum(bg)
      const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
      if (ratio < (box || parseFloat(style.fontSize) >= 24 ? 3 : 4.5))
        violations.add(
          (element.className || element.parentElement!.className || element.tagName) +
            ' ' +
            color +
            ' ' +
            ratio.toFixed(2),
        )
    }
    return [...violations]
  })
}

test('day and month keep readable text, visible controls and intact layout', async ({ page, w }, info) => {
  await w.open('today')
  const date = '2026-12-21'
  for (const [i, project] of ['A', 'B', ''].entries()) {
    const title = ['设备选型', '确认照明布局', '明天带激光测距仪'][i]
    await w.call('outline.save', {
      date,
      project,
      rows: [
        { id: 'line', kind: 'todo', depth: 0, text: title, ...(i ? { min: 75, actual: 35 } : {}) },
        { id: 'detail', kind: 'todo', depth: 1, text: '联系供应商确认库存', done: true },
        { id: 'note', kind: 'note', depth: 1, text: '周五前确认 **4000K** 的色温，预约上门时间。' },
      ],
    })
  }
  await expect(page.getByLabel('大纲行 明天带激光测距仪')).toBeVisible()
  await page.mouse.move(0, 0)
  for (const width of [1120, 985, 390]) {
    await page.setViewportSize({ width, height: width === 985 ? 889 : 760 })
    await page.screenshot({ path: info.outputPath('day' + width + '.png'), animations: 'disabled' })
    const layout = await page.evaluate(() =>
      [...document.querySelectorAll('.axis-top,.pageBody,.day-scroll,.dailyDemo,.metrics')]
        .map((el) => [el.className, el.scrollWidth - el.clientWidth])
        .filter(([, d]) => Number(d) > 2),
    )
    expect.soft(layout, 'day overflow ' + width).toEqual([])
    if (width === 1120) expect.soft(await contrast(page), 'day contrast').toEqual([])
    await page.locator('.addmain').click()
    await expect(page.getByLabel('待办名称')).toBeFocused()
    await page.screenshot({ path: info.outputPath('add' + width + '.png'), animations: 'disabled' })
    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: '月历', exact: true }).click()
    await expect(page.locator('.monthgrid')).toBeVisible()
    await page.screenshot({ path: info.outputPath('calendar' + width + '.png'), animations: 'disabled' })
    const visible = await page.locator('.monthgrid .selected').evaluate((el) => {
      const bounds = el.getBoundingClientRect(),
        sheet = el.closest('.day-scroll')!.getBoundingClientRect()
      return bounds.left >= sheet.left - 1 && bounds.right <= sheet.right + 1
    })
    expect.soft(visible, 'selected date in viewport ' + width).toBe(true)
    if (width >= 985)
      expect
        .soft(await page.locator('.day-scroll').evaluate((el) => el.scrollWidth - el.clientWidth), 'all 7 columns')
        .toBeLessThanOrEqual(1)
    if (width === 1120) expect.soft(await contrast(page), 'monthly contrast').toEqual([])
    await page.getByRole('button', { name: '每日大纲', exact: true }).click()
  }
})
