import type { CSSProperties } from 'react'
import type { AgendaData } from './useAgenda'
import { flat, type IndexedRow } from './DayText'
import { I, Box } from './DayVisuals'
export const palette = [
  { color: '#7566ef', bg: '#f0eeff', dark: '#5747cb' },
  { color: '#16aa99', bg: '#e4f8f4', dark: '#077968' },
  { color: '#4787f2', bg: '#eaf2ff', dark: '#2362c1' },
  { color: '#e3a040', bg: '#fff3dd', dark: '#96631d' },
]
export const week = '一二三四五六日'.split(''),
  pad = (n: number) => String(n).padStart(2, '0')
export const local = (d: Date) => d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate())
export const date = (s: string) => new Date(s + 'T12:00:00'),
  plus = (s: string, n: number) => {
    const d = date(s)
    d.setDate(d.getDate() + n)
    return local(d)
  }

export const month = (s: string, n = 0) => {
  let d = date(s)
  d.setDate(1)
  d.setMonth(d.getMonth() + n)
  return local(d)
}
function grid(s: string) {
  let f = month(s),
    a = plus(f, -((date(f).getDay() + 6) % 7)),
    length = Math.ceil(Math.round((date(month(f, 1)).getTime() - date(a).getTime()) / 86400000) / 7) * 7
  return Array.from({ length }, (_, i) => plus(a, i))
}
const time = (m?: number | null) =>
  m == null
    ? '未估时'
    : (m >= 60 ? Math.floor(m / 60) + ' 小时' : '') +
      (m % 60 || m === 0 ? (m >= 60 ? ' ' : '') + (m % 60) + ' 分钟' : '')
export const short = (m?: number | null) =>
  m == null
    ? '未估时'
    : m < 60
      ? m + ' 分钟'
      : Math.floor(m / 60) + ' 小时' + (m % 60 ? ' ' + (m % 60) + ' 分' : '')

export type DayProject = (typeof palette)[number] & { id: string; name: string; mark: string }
type MonthProps = {
  small?: boolean
  mon: string
  sel: string
  today: string
  filter: number
  notes: number
  projects: DayProject[]
  data: AgendaData
  check: (s: string, r: IndexedRow) => void
  reveal: (s: string, row?: IndexedRow) => void
  more: (s: string) => void
}
export function DayCalendar({
  small = false,
  mon,
  sel,
  today,
  filter,
  notes,
  projects,
  data,
  check,
  reveal,
  more,
}: MonthProps) {
  const dates = grid(mon)
  return (
    <div className={small ? 'mini' : 'monthgrid'} style={{ '--weeks': dates.length / 7 } as CSSProperties}>
      {week.map((w, i) => (
        <div className={'weekday ' + (i > 4 ? 'weekend' : '')} key={w}>
          {small ? w : '周' + w}
        </div>
      ))}
      {dates.map((s, i) => {
        const tasks = flat(data.docs[s] ?? [], filter),
          pending = tasks.filter((t) => !t.done),
          all = [...pending, ...(data.showDone ? tasks.filter((t) => t.done) : [])]
        const rest = all.length - 3
        const props = {
          key: s,
          className: [
            i % 7 > 4 ? 'weekend' : '',
            month(s) !== mon ? 'faint' : '',
            s === today ? 'calendarToday' : '',
            s === sel ? 'selected' : '',
          ].join(' '),
        }
        const label = date(s).getMonth() + 1 + ' 月 ' + date(s).getDate() + ' 日，' + pending.length + ' 项待办'
        if (small)
          return (
            <button
              key={s}
              className={props.className}
              aria-pressed={sel === s}
              aria-label={label}
              title={label}
              onClick={() => reveal(s)}
            >
              <span>{date(s).getDate()}</span>
              {!!pending.length && <i />}
            </button>
          )
        return (
          <div key={s} className={'cell ' + props.className} data-date={s} onClick={() => reveal(s)}>
            <div className="daynum">
              <button aria-label={label} onClick={() => reveal(s)}>
                {date(s).getDate() === 1 ? date(s).getMonth() + 1 + '月1日' : date(s).getDate()}
              </button>
              {s === today && <strong>今天</strong>}
              {filter < 0 && !!data.docs[s]?.[notes]?.find((r) => r.kind !== 'todo' && r.text) && (
                <span title="有笔记">
                  <I n="writing" s={14} />
                </span>
              )}
            </div>
            {all.slice(0, 3).map((r) => (
              <div
                key={r.p + '-' + r.id}
                className={'event ' + (r.done ? 'finished' : '')}
                style={
                  {
                    '--accent': projects[r.p].color,
                    '--tint': projects[r.p].bg,
                    '--tone': projects[r.p].dark,
                  } as CSSProperties
                }
                title={projects[r.p].name + ' · ' + r.text + ' · ' + time(r.min)}
              >
                <Box
                  r={r}
                  on={(e) => {
                    e.stopPropagation()
                    check(s, r)
                  }}
                />
                <button
                  className="eventName"
                  onClick={(e) => {
                    e.stopPropagation()
                    reveal(s, r)
                  }}
                >
                  {r.text}
                </button>
              </div>
            ))}
            {rest > 0 && (
              <button
                className="rest"
                onClick={(e) => {
                  e.stopPropagation()
                  more(s)
                }}
              >
                另有 {rest} 项
              </button>
            )}
          </div>
        )
      })}
    </div>
  )
}
