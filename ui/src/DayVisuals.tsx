import type { ComponentProps, MouseEventHandler } from 'react'
import { Icon } from './Marks'
import type { Row } from './useAgenda'
type GlyphProps = { n: keyof typeof paths | ComponentProps<typeof Icon>['id']; s?: number }
type ButtonProps = GlyphProps & { t: string; cn?: string } & ComponentProps<'button'>
const paths = {
  book: 'M12 6C10 4 6 3.5 2 4v15c4-.5 8 0 10 2 2-2 6-2.5 10-2V4c-4-.5-8 0-10 2v15',
  list: 'M9 6h12M9 12h12M9 18h12 M3 5l1.3 1.3L6.5 4M3 11l1.3 1.3 2.2-2.3M3 17l1.3 1.3 2.2-2.3',
  sun: 'M12 2V4M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3.5 2',
  play: 'M8 5a1 1 0 0 0-1.5.9v12.2A1 1 0 0 0 8 19L19 12.9a1 1 0 0 0 0-1.8Z',
  stop: 'M7 6h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1Z',
  timer: 'M20.2 14a8.2 8.2 0 1 1-16.4 0 8.2 8.2 0 1 1 16.4 0M10 2h4M12 2v3m7.5 0L18 7M12 14l3-3',
  cloud: 'M7 18H6A4.5 4.5 0 0 1 5 9a7 7 0 0 1 13.7 1 4.15 4.15 0 0 1 .5 8H18m-9-2 2.3 2.3L16 13.6',
  writing: 'M4 5h9m-9 5h5m-5 5h2m3 4 1-4 9-9 3 3-9 9z',
  keyboard:
    'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M8 15.5h8',
  trash: 'M4 6h16M9 6V3h6v3m-9 0 1 14h10l1-14M10 10v6m4-6v6',
  fold: 'M5 4h14M5 20h14M9 8l3 3 3-3m-6 8 3-3 3 3',
  link: 'M9 15l6-6M11 6l2-2a5 5 0 1 1 7 7l-3 3m-6 4-1 1a5 5 0 1 1-7-7l3-3',
  dots: 'M9 5h.3M15 5h.3M9 12h.3M15 12h.3M9 19h.3M15 19h.3',
  indent: 'M4 5h16M4 19h16m-7-10h7m-7 6h7M4 9l3 3-3 3',
  outdent: 'M4 5h16M4 19h16m-7-10h7m-7 6h7M7 9l-3 3 3 3',
  square: 'M5 4h14q1 0 1 1v14q0 1-1 1H5q-1 0-1-1V5q0-1 1-1M8 12l3 3 5-6',
}
function isDayIcon(name: string): name is keyof typeof paths {
  return Object.hasOwn(paths, name)
}
export function I({ n, s = 17 }: GlyphProps) {
  return isDayIcon(n) ? (
    <svg
      width={s}
      height={s}
      viewBox="0 0 24 24"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      strokeWidth={n === 'dots' ? 3 : 1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[n]} />
    </svg>
  ) : (
    <Icon id={n} size={s} />
  )
}
export function Btn({ n, t, s, children, cn = '', ...rest }: ButtonProps) {
  return (
    <button title={t} aria-label={t} className={'ico ' + cn} {...rest}>
      <I n={n} s={s} />
      {children}
    </button>
  )
}
export function Landscape() {
  return (
    <svg className="land" preserveAspectRatio="none" viewBox="0 0 520 156" fill="none" aria-hidden="true">
      <defs>
        <linearGradient id="sky" x2=".4" y2="1">
          <stop stopColor="#e4edff" />
          <stop offset=".72" stopColor="#fff4e7" />
          <stop offset="1" stopColor="#f3edff" />
        </linearGradient>
        <linearGradient id="sun" x1=".5" x2=".5" y2="1">
          <stop stopColor="#ffd67b" />
          <stop offset="1" stopColor="#ffb583" />
        </linearGradient>
        <linearGradient id="fade">
          <stop stopColor="#fff" />
          <stop offset=".4" stopColor="#fff" stopOpacity=".85" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <path id="cloud" d="M0 0q3-10 16-10c4-19 31-24 39-4q14-4 17 8 11-3 17 6Z" fill="#fff" />
        <path id="pine" d="M0 0l-10 0 6-11h-4l6-12h-4l6-14 6 14H3l6 12H5l6 11Z" />
      </defs>
      <rect width="520" height="156" fill="url(#sky)" />
      <g className="rising">
        <circle cx="340" cy="70" r="48" fill="#fff" opacity=".32" />
        <circle cx="340" cy="70" r="39" fill="#fff" opacity=".6" />
        <circle cx="340" cy="70" r="34" fill="url(#sun)" />
      </g>
      <g className="clouds">
        <use href="#cloud" transform="translate(184 55) scale(.78)" opacity=".84" />
        <use href="#cloud" transform="translate(387 45) scale(.61)" opacity=".9" />
        <use href="#cloud" transform="translate(294 75) scale(.51)" opacity=".75" />
      </g>
      <path fill="#c8cdfb" d="M0 149 202 61q6-3 11 2l26 20 37-19q8-4 15 2l50 36 70-36 32 8 77-40v122H0" />
      <path fill="#e8e8ff" d="m253 76 23-12q8-4 15 2l49 36-47-19-11 4-11-13Z" />
      <path fill="#aab3f5" d="M10 156 172 82Q206 71 241 97l38 9 46-12q36-8 92 12l103-35v85Z" />
      <path fill="#e1e5ff" d="M134 113h386v43H134z" />
      <path
        d="M270 122h77m8 5h30m-86 5h43m-75 5h76m-11 8h16"
        stroke="#fff"
        strokeWidth="2"
        strokeLinecap="round"
        opacity=".87"
      />
      <path d="M520 61Q480 64 431 90T343 118H520" fill="#8b94e7" />
      <path d="M520 87Q456 94 429 114T338 143L304 156h216" fill="#7779da" />
      <path d="M0 84Q106 76 206 109T324 156H0Z" fill="#a89ff0" />
      <path d="M0 112Q178 103 266 156H0Z" fill="#8782e3" />
      <g fill="#6463c6">
        {[
          [469, 110, 0.83],
          [456, 112, 0.54],
          [440, 125, 0.84],
          [504, 109, 1.58],
          [487, 112, 1.13],
          [422, 135, 0.44],
          [246, 137, 0.55],
          [257, 142, 0.94],
          [269, 144, 0.6],
        ].map(([x, y, z]) => (
          <use key={x} href="#pine" transform={'translate(' + x + ' ' + y + ') scale(' + z + ')'} />
        ))}
      </g>
      <path d="M374 156Q470 116 520 109v47" fill="#575bbd" />
      <g fill="#575bbd">
        {[
          [462, 135, 1.3],
          [448, 142, 0.92],
          [474, 135, 0.84],
          [507, 122, 1.8],
          [493, 130, 1.18],
        ].map(([x, y, z]) => (
          <use key={x} href="#pine" transform={'translate(' + x + ' ' + y + ') scale(' + z + ')'} />
        ))}
      </g>
      <path
        d="M253 34q6-1 10 5 4-8 12-8m-5 15q4-1 7 3 2-5 8-5m-43 1q4 0 6 3 2-5 7-5"
        stroke="#7e83c5"
        strokeWidth="1.9"
        strokeLinecap="round"
      />
      <rect width="302" height="156" fill="url(#fade)" />
    </svg>
  )
}
export function Ring({ done, total }: { done: number; total: number }) {
  return (
    <svg width="18" height="18" viewBox="0 0 20 20" fill="none" strokeWidth="3" aria-hidden="true">
      <circle cx="10" cy="10" r="7.8" stroke="#e6e5fc" />
      <circle
        cx="10"
        cy="10"
        r="7.8"
        stroke="#6a60ea"
        strokeDasharray={(total ? (done * 49) / total : 0) + ' 50'}
        transform="rotate(-90 10 10)"
        strokeLinecap={done ? 'round' : 'butt'}
        style={{ transition: 'stroke-dasharray .23s' }}
      />
    </svg>
  )
}
export function Box({ r, on }: { r: Row; on: MouseEventHandler<HTMLButtonElement> }) {
  return (
    <button
      role="checkbox"
      data-testid={r.link ? 'daily-' + r.link : undefined}
      type="button"
      aria-checked={!!r.done}
      aria-label={'当日完成 ' + r.text}
      onClick={on}
      className={'box' + (r.done ? ' done' : '')}
    >
      {r.done && <I n="check" s={14} />}
    </button>
  )
}
