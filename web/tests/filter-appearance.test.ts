import { afterEach, describe, expect, it } from 'vitest'
import { createApp, nextTick, type App } from 'vue'
import HistoryFilters from '../src/components/HistoryFilters.vue'
import { translate, type Translate } from '../src/i18n/messages'
import { readFileSync } from 'node:fs'
import entry from '../src/main.ts?raw'

const styles = readFileSync('src/style.css', 'utf8')

const apps: App[] = []
const settle = async () => { for (let i = 0; i < 12; i++) { await Promise.resolve(); await nextTick() } }
afterEach(async () => {
  apps.splice(0).forEach(app => app.unmount())
  await settle()
  document.body.replaceChildren()
  document.head.querySelectorAll('[data-filter-test]').forEach(node => node.remove())
})

async function mount(date: string | null = null) {
  const root = document.createElement('div')
  document.body.append(root)
  const selectedDates: (string | null)[] = []
  const t: Translate = (key, values) => translate('zh-CN', key, values)
  const app = createApp(HistoryFilters, {
    query: '', kind: 'all', pinnedOnly: false, date, locale: 'zh-CN', t,
    onDate: (value: string | null) => selectedDates.push(value),
  })
  apps.push(app)
  app.mount(root)
  await settle()
  return { root, selectedDates }
}

describe('search filter appearance regressions', () => {
  it.each([null, '2026-12-01'])('reserves normal-flow space for the filter beside the shortcut (date=%s)', async date => {
    const style = document.createElement('style')
    style.dataset.filterTest = ''
    style.textContent = styles
    document.head.append(style)
    const { root } = await mount(date)
    const searchBox = root.querySelector('.search-box')!
    const filter = root.querySelector<HTMLElement>('.filter-anchor')!
    expect(filter.parentElement, 'the filter shares the search flex row instead of overlaying it').toBe(searchBox)
    expect(getComputedStyle(filter).position).toBe('relative')
    expect(getComputedStyle(filter).flexShrink).toBe('0')
    expect(root.querySelector('.filter-count')?.textContent ?? '').toBe(date ? '1' : '')
  })

  it('uses the light surface for the calendar popup instead of an unconditional dark background', () => {
    const style = document.createElement('style')
    style.dataset.filterTest = ''
    style.textContent = styles
    document.head.append(style)
    expect(getComputedStyle(document.documentElement).getPropertyValue('--el-bg-color-overlay').trim()).toBe('var(--clip-surface)')
  })

  it('loads the date picker and radio group style entries, including their dependent styles', () => {
    // The 2.13 date-picker CSS itself is empty; its style entry also loads date-picker-panel and popper.
    expect(entry).toContain("import 'element-plus/es/components/date-picker/style/css'")
    expect(entry).toContain("import 'element-plus/es/components/radio-group/style/css'")
  })

  it('opens the existing component calendar and emits an ISO date when a day is selected', async () => {
    const { root, selectedDates } = await mount()
    root.querySelector<HTMLButtonElement>('[data-action="toggle-filter"]')!.click()
    await settle()
    root.querySelector<HTMLInputElement>('[data-testid="date-filter"] input')!.click()
    await settle()
    const day = document.querySelector<HTMLElement>('.el-date-table td.available .el-date-table-cell__text')
    expect(day, 'a real calendar day grid is available').not.toBeNull()
    day!.click()
    await settle()
    expect(selectedDates.at(-1)).toMatch(/^\d{4}-\d{2}-\d{2}$/)
  })
})
