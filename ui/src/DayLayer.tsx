import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { ease, reduced, useModal } from './Interaction'
import { I } from './DayVisuals'

type LayerProps = { title: string; menu?: boolean; close: () => void; children: ReactNode }
export function DayLayer({ title, menu, close, children }: LayerProps) {
  const ref = useModal()
  const origin = useRef(false)
  return (
    <dialog
      ref={ref}
      className={'shade' + (menu ? ' clear' : '')}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault()
        close()
      }}
      onPointerDown={(e) => {
        origin.current = e.target === e.currentTarget
      }}
      onClick={(e) => {
        if (origin.current && e.target === e.currentTarget) close()
      }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return
        if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
          e.preventDefault()
          return
        }
        if (!menu || !['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return
        const choices = Array.from(e.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled'))
        if (!choices.length) return
        e.preventDefault()
        const i = choices.findIndex((x) => x === e.target)
        const next =
          e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? choices.length - 1
              : (i + choices.length + (e.key === 'ArrowUp' ? -1 : 1)) % choices.length
        choices[next].focus()
      }}
    >
      {children}
    </dialog>
  )
}

export type Notice = { text: string; warning: boolean; id: number }
export function DayNotice({ notice }: { notice: Notice }) {
  return (
    <div role="status" className="hint">
      <I n={notice.warning ? 'alert' : 'check'} />
      {notice.text}
    </div>
  )
}

// Retain the real row, selection and focus while animating changes in position.
export function useDayMotion() {
  const scroller = useRef<HTMLDivElement>(null)
  const pending = useRef<{ row: HTMLElement; top: number; duration: number }[]>([])
  function captureMove(row: HTMLElement | null, duration = 165) {
    if (!row || reduced()) return
    pending.current = [{ row, top: row.getBoundingClientRect().top, duration }]
  }
  useLayoutEffect(() => {
    const moves = pending.current
    pending.current = []
    for (const { row, top, duration } of moves) {
      if (!row.isConnected || reduced()) continue
      const offset = top - row.getBoundingClientRect().top
      if (Math.abs(offset) < 1) continue
      row.animate([{ translate: '0 ' + Math.max(-42, Math.min(42, offset)) + 'px' }, { translate: '0 0' }], {
        duration,
        easing: ease,
      })
    }
  })
  useLayoutEffect(() => {
    const media = matchMedia('(prefers-reduced-motion: reduce)')
    const panel = scroller.current
    if (!panel) return
    const appear = media.matches
      ? null
      : panel.animate(
          [
            { opacity: 0.84, transform: 'translateY(5px)' },
            { opacity: 1, transform: 'none' },
          ],
          { duration: 210, easing: ease },
        )
    function changed() {
      if (media.matches) panel?.getAnimations({ subtree: true }).forEach((a) => a.cancel())
    }
    media.addEventListener('change', changed)
    return () => {
      media.removeEventListener('change', changed)
      appear?.cancel()
    }
  }, [])
  return { scroller, captureMove }
}
