import type { ReactElement } from 'react'

// Static paths from the approved AXIS-d0.1 master. Keep its 24 and 64 unit artboards.
const paths = {
  upload: 'M12 16V3m-5 5 5-5 5 5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4',
  columns: 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z M10 4v16 M16 4v16',
  pin: 'M9 4h6l1 7 3 3v1H5v-1l3-3zM12 15v6',
  down: 'm6 9 6 6 6-6',
  right: 'm9 6 6 6-6 6',
  left: 'm15 6-6 6 6 6',
  up: 'm6 15 6-6 6 6',
  chev: 'm6 9 6 6 6-6',
  close: 'M6 6l12 12M6 18 18 6',
  check: 'm5 12 4.5 4.5L19 7',
  add: 'M5 12h14M12 5v14',
  minus: 'M5 12h14',
  more: 'M5 12h.1m6.9 0h.1m6.9 0h.1',
  panel: 'M6 4h12a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3zm3 0v16',
  search: 'M18 10.7a7.3 7.3 0 1 1-14.6 0 7.3 7.3 0 1 1 14.6 0ZM16 16l5 5',
  chart: 'M4 3v15q0 2 2 2h15M8 6h7M11 11h9M8 16h5',
  table: 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm-2 5h18M3 14.5h18M10 9v11',
  mile: 'M10.6 3.6a2 2 0 0 1 2.8 0l7 7a2 2 0 0 1 0 2.8l-7 7a2 2 0 0 1-2.8 0l-7-7a2 2 0 0 1 0-2.8zM9 12h6',
  history: 'M3.5 10a8.6 8.6 0 1 1 1.1 6M3 4v6h5.5M12 7.5V12l3 2',
  run: 'M12 3a9 9 0 1 1-9 9M12 7v5l4 2M4 8l.3-.5M7 4.5l.5-.3',
  alert: 'M10 4.5q2-3 4 0l7 12Q23 20 19 20H5q-4 0-2-3.5zM12 9v4m0 3v.1',
  calendar: 'M5 5h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V7q0-2 2-2ZM7 3v4m10-4v4M3 10h18M7 14h2m3 0h2M7 17h2',
  star: 'm12 2.8 3 6 6.6 1-4.8 4.6 1.1 6.5-5.9-3.1-5.9 3.1 1.1-6.5-4.8-4.6 6.6-1Z',
  undo: 'M9 5 3.5 10.5 9 16M4 10.5h10a6 6 0 0 1 6 6V19',
  redo: 'm15 5 5.5 5.5L15 16m5-5.5H10a6 6 0 0 0-6 6V19',
  filter: 'M3 5h18M6.5 12h11m-8 7h5',
  sliders: 'M3 7h3m5 0h10M3 17h10m5 0h3M11 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0zm7 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0z',
  layers: 'M3 7.5 12 3l9 4.5-9 4.6L3 7.5Zm0 4.5 9 4.5 9-4.5m-18 4.5 9 4.5 9-4.5',
  template: 'M4 4h6v9H4zM14 4h6v5h-6zM4 17h6v3H4zM14 13h6v7h-6z',
  help: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM9.4 9a2.6 2.6 0 1 1 4 2.3Q12 12 12 14m0 3v.1',
  settings: 'M10 3h4l.8 2.2L17 6.5l2.4-.3 2 3.5-1.6 1.9v1.8l1.5 1.8-2 3.5-2.4-.4-2.2 1.2L14 22h-4l-.8-2.5L7 18.3l-2.4.4-2-3.5 1.5-1.8v-1.8L2.6 9.7l2-3.5 2.4.3 2.2-1.3zM15.3 12.4a3.3 3.3 0 1 1-6.6 0 3.3 3.3 0 1 1 6.6 0Z',
  bell: 'M5 11a7 7 0 0 1 14 0v3l2 3H3l2-3zm5 9q2 2 4 0',
  child: 'M4 3v9q0 3 3 3h13m-4-4 4 4-4 4',
  focus: 'M8 3H5q-2 0-2 2v3m13-5h3q2 0 2 2v3M3 16v3q0 2 2 2h3m8 0h3q2 0 2-2v-3M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0Z',
  expand: 'M3 9V4h5m8 0h5v5M3 15v5h5m8 0h5v-5',
  archive: 'M3 4h18v5H3zm2 5v11h14V9m-9 5h4',
  copy: 'M9 9h11v12H9zM15 6V3H4v12h2',
  edit: 'm4 16 12-12q1.5-1.5 3 0l1 1q1.5 1.5 0 3L8 20l-5 1zm10-10 4 4',
  arrow: 'M3 12h17m-6-6 6 6-6 6',
  people: 'M15 21v-2a6 6 0 0 0-12 0v2M13 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0zm3-4a4 4 0 0 1 0 8m1 3q5 1 5 7',
  inbox: 'M3 14l3-9h12l3 9v6H3zm0 0h5l1.5 2.5h5L16 14h5',
  heart: 'M12 21 4 13C-3 6 7 0 12 7c5-7 15-1 8 6Z',
  lock: 'M5 10h14v11H5zm3 0V7a4 4 0 0 1 8 0v3m-4 5v2',
  eye: 'M2 12Q12-3 22 12 12 27 2 12ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 1 1 7 0Z',
  eyeOff:'M3 3l18 18M9 5.1A10 10 0 0 1 12 4.5q6 0 10 7.5a19 19 0 0 1-3 4M6 6.7Q3.7 8.6 2 12q4 7.5 10 7.5a10 10 0 0 0 5.4-1.6M9.5 9.5a3.5 3.5 0 0 0 5 5',
  download: 'M12 3v12m-5-5 5 5 5-5m-14 2v4q0 2 2 2h14q2 0 2-2v-4',
  sort: 'M8 4v16m-4-4 4 4 4-4m4 4V4m-4 4 4-4 4 4',
}

export function Icon({ id, size = 17 }: { id: keyof typeof paths; size?: number }) {
  return <svg aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none"
              stroke="currentColor" strokeWidth={id === 'more' ? 3.6 : 1.8} strokeLinecap="round" strokeLinejoin="round">
    <path d={paths[id]} />
  </svg>
}

export function StageFolder({width=17}:{width?:number}) {
  return <svg width={width} height={width-1} viewBox="0 0 18 16" aria-hidden="true" className="phase-folder">
    <path fill="currentColor" opacity=".5" d="M.5 4Q.5 1 3 1h4l2 2h6q2.5 0 2.5 3v6H.5Z" />
    <rect x=".5" y="4.5" width="17" height="10" rx="2.5" fill="currentColor" />
  </svg>
}

const art = {
  launch: <>
    <rect width="64" height="64" fill="var(--launch-sky)"/>
    <path className="spark" fill="var(--launch-starlight)" d="M15.5 10c.72 3.65 1.75 4.68 5.4 5.4-3.65.72-4.68 1.75-5.4 5.4-.72-3.65-1.75-4.68-5.4-5.4 3.65-.72 4.68-1.75 5.4-5.4Z"/>
    <g className="flight"><g transform="translate(32 32) rotate(42)">
     <path fill="var(--launch-fin)" d="M-8 -2q-8 4-9.5 13.8Q-18 15-15.5 14l9.5-4H6l9.5 4Q18 15 17.5 11.8 16 2 8-2Z"/>
     <path fill="var(--launch-flame)" d="M-5 19q0-4.4 5-4.4t5 4.4q0 4.2-4.1 9.2-.9 1.2-1.8 0Q-5 23.2-5 19Z"/>
     <path fill="var(--launch-core)" d="M-2.7 17.3Q-2.7 14.7 0 14.7t2.7 2.6Q2.7 19 0 22q-2.7-3-2.7-4.7Z"/>
     <path fill="var(--paper)" d="M-1.5-27.4q1.5-1 3 0C10-20 13.4-5 7 10q-.6 1.5-2.2 1.5h-9.6q-1.6 0-2.2-1.5C-13.4-5-10-20-1.5-27.4Z"/>
     <path fill="var(--launch-hull)" d="M1.5-27.4C10-20 13.4-5 7 10q-.6 1.5-2.2 1.5H1C7-2 6.5-17 1.5-27.4Z"/>
     <circle cx="0" cy="-7.5" r="4.9" fill="var(--launch-port)"/>
    </g></g>
    <path className="spark" fill="var(--launch-dusk)" d="M49 41q.5 3 3.7 3.7Q49.5 45.35 49 48.4q-.7-3.1-3.7-3.7Q48.3 44.1 49 41Z"/>
  </>,
  lamp: <>
    <rect width="64" height="64" fill="#109D90"/>
    <path fill="#8EEADA" opacity=".5" d="M34 31 44 23l14 11v8l-17 10Z"/>
    <path fill="none" d="M23 48 13.5 29 32 15" stroke="#B0F2DE" strokeWidth="5" strokeLinecap="round" strokeLinejoin="round"/>
    <path fill="white" d="M10 50q0-5 5-5h14q5 0 5 5v2H10Z"/>
    <circle cx="14" cy="29" r="5" fill="white"/><circle cx="14" cy="29" r="2.2" fill="#128C83"/>
    <g className="shade" transform="rotate(-32 39 24)">
    <rect x="34" y="7" width="10" height="11" rx="4" fill="#A1F0DC"/>
    <circle cx="39" cy="29" r="6" fill="#FFCF63"/><path fill="white" d="M26 28 28 21a11.4 11.4 0 0 1 22 0l2 7q.4 2-1.6 2H27.6q-2 0-1.6-2"/>
    <path fill="#D1F6EC" d="M39 12.6Q48 13 50 21l2 7q.4 2-1.6 2h-5.2Q45 16 39 12.6Z"/></g>
    <path className="mini" fill="#FFF3BA" d="M49 37q.65 4 4.5 4.6-3.85.5-4.5 4.5-.6-4-4.5-4.5 3.9-.6 4.5-4.6Z"/>
  </>,
  folder: <>
    <rect width="64" height="64" fill="#3977E4"/>
    <path fill="#FFA541" d="M9 18a5 5 0 0 1 5-5h11l6 6h17q5 0 5 5v20H9Z"/>
    <rect x="16" y="20" width="32" height="21" rx="3" fill="#DDEBFF" transform="rotate(-9 32 30)"/>
    <rect x="13" y="22" width="36" height="23" rx="3" fill="#FFF"/>
    <path fill="#FFD363" d="M9 27h43q3 0 2.7 3L52 47a5 5 0 0 1-5 4H16q-5 0-5.5-5Z"/>
    <path fill="#FFB445" d="M54.7 30 52 47q-.7 4-5 4H16q27-4 38.7-21Z"/>
    <path d="M19 34h11" stroke="#FFF9E8" strokeWidth="3.2" strokeLinecap="round"/>
  </>,
  bloom: <>
    <rect width="64" height="64" fill="#E9618C"/>
    <g fill="#FFF8F2">
    <ellipse cx="32" cy="21" rx="8.5" ry="12.5"/><ellipse cx="32" cy="43" rx="8.5" ry="12.5"/>
    <ellipse cx="32" cy="21" rx="8.5" ry="12.5" transform="rotate(60 32 32)"/><ellipse cx="32" cy="43" rx="8.5" ry="12.5" transform="rotate(60 32 32)"/>
    <ellipse cx="32" cy="21" rx="8.5" ry="12.5" transform="rotate(-60 32 32)"/><ellipse cx="32" cy="43" rx="8.5" ry="12.5" transform="rotate(-60 32 32)"/></g>
    <circle cx="32" cy="32" r="9.6" fill="#FFCAA4"/><circle cx="32" cy="31" r="8.6" fill="#FFB936"/>
    <path className="mini" d="M28 29q1-2 4-2.2" stroke="#FFE39A" strokeWidth="2.6" strokeLinecap="round" fill="none"/>
  </>,
  planet: <>
    <rect width="64" height="64" fill="#42418C"/>
    <path fill="#FFE29A" d="M16 11q.7 4.5 5 5-4.3.6-5 5-.6-4.4-5-5 4.4-.5 5-5Z"/>
    <g transform="rotate(-28 32 32)">
    <ellipse cx="32" cy="32" rx="26" ry="7" stroke="#C7BCFC" strokeWidth="3.25" fill="none"/>
    <circle cx="32" cy="32" r="17.8" fill="#B5A1FF"/>
    <path fill="#8872E9" d="M25 48.4a17.8 17.8 0 0 0 24-22Q47 44 25 48.4Z"/>
    <path fill="#E7DFFF" d="M16.5 23.3A17.8 17.8 0 0 1 41 16.6q-5 5-24.5 6.7"/>
    <path d="M6 32c0 9.4 52 9.4 52 0" fill="none" stroke="white" strokeWidth="3.5" strokeLinecap="round"/>
    </g><circle className="mini" cx="50" cy="47" r="2.3" fill="#FFD588"/>
  </>,
  pencil: <>
    <rect width="64" height="64" fill="#F1A339"/>
    <g transform="translate(32 32) rotate(40)">
    <rect x="-8" y="-25" width="16" height="13" rx="5.5" fill="#F06064"/>
    <path fill="#FFF6DB" d="M-8-17H8v29l-7 13q-1 1.8-2 0l-7-13Z"/>
    <path fill="#FFF" d="M-8-14H8v27l-4-2-4 2-4-2-4 2Z"/>
    <path fill="#8C84EE" d="M-8-14h5v25l-5 2Z"/><path fill="#5A54C6" d="M3-14h5v27l-5-2Z"/>
    <path fill="#394170" d="M-4 19H4l-3 6q-1 1.8-2 0Z"/></g>
    <path d="M34 51q5-7 14-6" stroke="#FFDC7B" strokeWidth="3.5" strokeLinecap="round" fill="none"/>
  </>,
  sprout: <>
    <rect width="64" height="64" fill="#368964"/>
    <path fill="#C8ED82" d="M33 36q-1-23 21-24-.5 24-21 24Z"/>
    <path fill="#E6FAC5" d="M31 39Q10 40 9 19q23 1 22 20Z"/>
    <path d="M32 49q0-18 11-25M32 43q-3-10-12-14" stroke="#86C75A" strokeWidth="3" strokeLinecap="round" fill="none"/>
    <path fill="#FFD28E" d="M14 52c2-5 10-8 18-8s16 3 18 8Z"/>
    <path fill="#FFF" d="M24 9q.65 4.4 5 5-4.35.6-5 5-.6-4.4-5-5 4.4-.6 5-5Z"/>
  </>,
  target: <>
    <rect width="64" height="64" fill="#EA6355"/>
    <circle cx="30" cy="34" r="21" fill="#FFF"/>
    <circle cx="30" cy="34" r="15.5" fill="#F77D64"/><circle cx="30" cy="34" r="10" fill="#FFF"/><circle cx="30" cy="34" r="5" fill="#EF665B"/>
    <path d="M31 33 47 17" stroke="#3A417D" strokeWidth="4" strokeLinecap="round"/>
    <path fill="#FFD363" d="m41 23 1-7 9-8 .5 6.5L58 15l-9.7 9Z"/><path fill="#FFEBAD" d="m41 23 1-7 9-8 .5 6.5Z"/>
  </>,
  plane: <>
    <rect width="64" height="64" fill="#358BCC"/>
    <path fill="#A6D7FF" d="m21.5 32.5 2.5 16c.2 1.2 1.7 1.8 2.7.8L36 40l14.5-26Z"/>
    <path fill="white" d="m11 28.5 39.2-16c1.55-.6 2.6.45 2.13 2.2L40.65 50.1c-.45 1.35-1.95 1.7-3.05.75L26 37.7l18.7-18.5-22.9 15.2L11 31.35c-1.6-.5-1.6-2.1 0-2.85Z"/>
    <path fill="#DBEFFF" d="m26 37.7 18.7-18.5L37.6 50.85Z"/>
    <path className="mini" fill="#FFDF78" d="M19 10c.7 4 1.7 5 5.7 5.7-4 .7-5 1.7-5.7 5.7-.7-4-1.7-5-5.7-5.7 4-.7 5-1.7 5.7-5.7Z"/>
  </>,
  coffee: <>
    <rect width="64" height="64" fill="#AD6953"/>
    <path fill="none" stroke="#FFDBB9" strokeWidth="4.4" d="M41 27h6c10 0 8 14-2 14h-6Z"/>
    <path fill="#FFF3DD" d="M11 25h34v9c0 9-7 15-17 15s-17-6-17-15Z"/>
    <ellipse cx="28" cy="25" rx="17" ry="6" fill="#FFF"/><ellipse cx="28" cy="26" rx="13" ry="3.5" fill="#744332"/>
    <path d="M24 17c-5-4 3-4 0-9m9 9c-4-2 2-4 0-7" stroke="#FFD3A4" strokeWidth="2.8" strokeLinecap="round" fill="none"/>
    <path d="M13 51h34" stroke="#FFCC8B" strokeWidth="3.4" strokeLinecap="round"/>
  </>,
  game: <>
    <rect width="64" height="64" fill="#8960D9"/>
    <path fill="#D7C5FF" d="M10 31Q12 17 22 18h20q10-1 12 13l2 11q1.5 12-9 6l-8-7H25l-8 7Q6.5 54 8 42Z"/>
    <path fill="white" d="M10 29q2-14 12-13h20q10-1 12 13l1.8 10q1 10-7 5l-9-7H24l-9 7q-8 5-6.8-5Z"/>
    <path d="M16 28h11m-5.5-5.5v11" stroke="#544392" strokeWidth="4" strokeLinecap="round"/><circle cx="40" cy="30" r="3" fill="#F78E6B"/><circle cx="46" cy="24" r="3" fill="#44BCA9"/>
    <path stroke="#AB94E8" d="M29 17h6" strokeLinecap="round" strokeWidth="3.2"/>
  </>,
  compass: <>
    <rect width="64" height="64" fill="#237D98"/>
    <circle cx="32" cy="32" r="22" fill="#96DFE3"/><circle cx="32" cy="32" r="18.5" fill="#F3FFFF"/>
    <path fill="#F36355" d="M44 18 37 37 27 27Z"/><path fill="#294A7D" d="m20 46 7-19 10 10Z"/>
    <circle cx="32" cy="32" r="3" fill="white"/>
    <path className="mini" stroke="#90C6CF" d="M32 16v2m0 28v2M16 32h2m28 0h2" strokeWidth="2.5" strokeLinecap="round"/>
  </>,
}

export const marks = Object.keys(art)

export function Mark({ id, size }: { id: string; size: number }): ReactElement {
  if(id?.startsWith('data:image/webp;base64,'))return <img className="project-art" src={id} alt="" width={size} height={size}/>
  const key = Object.hasOwn(art, id) ? id as keyof typeof art : 'launch'
  return <svg className={'project-art ' + key + (size < 30 ? ' small' : '')} width={size}
              height={size} aria-hidden="true" viewBox="0 0 64 64">{art[key]}</svg>
}
