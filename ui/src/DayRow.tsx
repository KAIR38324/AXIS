import React, { memo, type RefObject } from 'react'
import { Box, I, Btn } from './DayVisuals'
import { live, inline, type IndexedRow } from './DayText'
import { short } from './DayCalendar'
import { formatTime } from './Calendar'
import type { Row } from './useAgenda'

export type DayActions = {
  drop: (e: React.DragEvent, p: number, i: number) => void
  endDrag: () => void
  showRowMenu: (e: React.MouseEvent, r: IndexedRow) => void
  patch: (p: number, i: number, props: Partial<Row>) => void
  check: (r: IndexedRow) => void
  inspect: (id: string) => void
  composition: (active: boolean) => void
  change: (p: number, i: number, text: string, composing: boolean) => void
  keys: (e: React.KeyboardEvent<HTMLTextAreaElement>, p: number, i: number) => void
  paste: (e: React.ClipboardEvent<HTMLTextAreaElement>, p: number, i: number) => void
  edit: React.Dispatch<React.SetStateAction<string | null>>
  setMarked: (id: string) => void
  editTime: (r: IndexedRow) => void
  add: (p: number, kind: string, index: number, nested: boolean) => void
  clock: (r: IndexedRow) => void
}
type Props = {
  r: Row
  p: number
  i: number
  domId: string
  has: boolean
  isEdit: boolean
  marked: boolean
  ordinal: number
  hiddenCount: number
  mmss: string
  timerDisabled: boolean
  showTime: boolean
  actions: RefObject<DayActions>
  drag: RefObject<{ p: number; i: number; key: string } | null>
}

// Compare immutable row data and visual state only. Handlers consult the
// last committed document at dispatch time, never a stale sibling list.
export const DayRow = memo(function DayRow({
  r,
  p,
  i,
  domId,
  has,
  isEdit,
  marked,
  ordinal,
  hiddenCount,
  mmss,
  timerDisabled,
  showTime,
  actions,
  drag,
}: Props) {
  const entry = { ...r, p, i },
    checked = r.kind === 'todo' && r.done,
    run = !!mmss
  const label = r.text || '空白行',
    hint = r.kind === 'todo' ? '输入待办内容…' : '写点什么，或输入 - [ ] 新建待办…'
  return (
    <div
      id={'r-' + domId}
      className={[
        'row',
        r.kind,
        isEdit ? 'editing' : '',
        r.link ? 'daily-row linked' : 'local',
        checked ? 'checked' : '',
        marked ? 'found' : '',
      ].join(' ')}
      style={{ '--depth': r.depth } as React.CSSProperties}
      onDragOver={(e) => {
        if (drag.current?.p === p) {
          e.preventDefault()
          e.currentTarget.classList.add('drop')
        }
      }}
      onDragLeave={(e) => {
        if (!(e.relatedTarget instanceof Node && e.currentTarget.contains(e.relatedTarget)))
          e.currentTarget.classList.remove('drop')
      }}
      onDrop={(e) => actions.current.drop(e, p, i)}
    >
      <div className="guide" aria-hidden="true" />
      <button
        className="handle"
        title="拖动排序，点击打开选项"
        aria-label={'行选项 ' + label}
        draggable
        onDragStart={(e) => {
          drag.current = { p, i, key: domId }
          e.dataTransfer.setData('text/plain', label)
          e.dataTransfer.effectAllowed = 'move'
        }}
        onDragEnd={() => actions.current.endDrag()}
        onClick={(e) => actions.current.showRowMenu(e, entry)}
      >
        <I n="dots" s={15} />
      </button>
      {has ? (
        <Btn
          cn={'twist ' + (r.folded ? 'closed' : '')}
          n="down"
          t={(r.folded ? '展开 ' : '折叠 ') + label}
          s={14}
          onClick={() => actions.current.patch(p, i, { folded: !r.folded })}
        />
      ) : (
        <span className="gap" />
      )}
      {r.kind === 'todo' ? (
        <span className="checkGroup">
          <Box r={entry} on={() => actions.current.check(entry)} />
          {r.link && (
            <Btn
              n="arrow"
              s={14}
              t={'打开详情 ' + label}
              cn="detailsLink"
              onClick={() => actions.current.inspect(r.link!)}
            />
          )}
        </span>
      ) : r.kind === 'bullet' ? (
        <span className="bulletMark" />
      ) : r.kind === 'number' ? (
        <span className="numberMark">{ordinal}.</span>
      ) : null}
      <div className="writing">
        <div className="display" aria-hidden="true">
          {r.text ? isEdit ? live(r.text) : inline(r.text) : <span className="placeholder">{hint}</span>}
          {r.text.endsWith('\n') ? ' ' : ''}
        </div>
        <textarea
          id={'input-' + domId}
          className="write"
          spellCheck={false}
          value={r.text}
          data-id={domId}
          aria-label={r.link ? '项目任务 ' + label : '大纲行 ' + label}
          onCompositionStart={() => actions.current.composition(true)}
          onCompositionEnd={() => actions.current.composition(false)}
          onChange={(e) => actions.current.change(p, i, e.target.value, (e.nativeEvent as InputEvent).isComposing)}
          onKeyDown={(e) => actions.current.keys(e, p, i)}
          onPaste={(e) => actions.current.paste(e, p, i)}
          onFocus={() => {
            actions.current.edit(domId)
            actions.current.setMarked('')
          }}
          onBlur={() => {
            actions.current.composition(false)
            actions.current.edit((v) => (v === domId ? null : v))
          }}
        />
      </div>
      {has && r.folded && (
        <button className="foldnum" onClick={() => actions.current.patch(p, i, { folded: false })}>
          {hiddenCount} 项
        </button>
      )}

      {!!r.entry?.slots?.length && (
        <button className="scheduled" onClick={() => actions.current.editTime(entry)}>
          {r.entry.slots.map(([a, b]) => a + '–' + b).join(' · ')}
          {!!r.entry.remaining && ' · 未指定时段 ' + formatTime(r.entry.remaining)}
        </button>
      )}
      <div className="actions">
        <Btn
          cn="extra"
          n="add"
          t={'添加子项 ' + label}
          s={16}
          onClick={() => actions.current.add(p, 'note', i, true)}
        />
        {r.kind === 'todo' && (r.link || r.min != null || run || !!r.actual) && showTime && (
          <>
            <button
              data-testid={r.link ? 'hours-' + r.link : undefined}
              className={'estimate ' + (r.min == null ? 'none' : '')}
              title={'编辑工时 · ' + label}
              onClick={() => actions.current.editTime(entry)}
            >
              {r.min != null && <I n="clock" s={14} />}
              {short(r.min)}
            </button>
            {(r.actual ?? 0) > 0 && (
              <button
                data-testid={r.link ? 'actual-' + r.link : undefined}
                className="actual"
                title="实际投入"
                onClick={() => actions.current.editTime(entry)}
              >
                <I n="timer" s={13} />
                {short(r.actual)}
              </button>
            )}
            <Btn
              aria-pressed={!!run}
              disabled={timerDisabled}
              data-testid={r.link ? 'timer-' + r.link : undefined}
              n={run ? 'stop' : 'play'}
              t={(run ? '停止计时 ' : '开始计时 ') + label}
              cn={'runbtn ' + (run ? 'running' : '')}
              s={15}
              onClick={() => actions.current.clock(entry)}
            >
              {run ? mmss : null}
            </Btn>
          </>
        )}
        <Btn
          cn="more"
          n="more"
          s={16}
          t={'更多 ' + label}
          onClick={(e) => actions.current.showRowMenu(e, entry)}
        />
      </div>
    </div>
  )
})
