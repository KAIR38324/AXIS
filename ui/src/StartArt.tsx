import type {CSSProperties} from 'react'

// One curve drives the dashes, their reveal and the plane's heading.
const route='M12 179C88 211 212 174 196 126C181 82 124 126 161 162C188 189 256 171 314 118'
const flight={'--flight-path':'path("'+route+'")'} as CSSProperties

// Flat, folded-paper artwork using the same four facets as the AXIS mark.
export function StartArt(){
  return <svg viewBox="0 0 520 220" aria-hidden="true" className="start-art" fill="none">
    <defs>
      <linearGradient id="axis-horizon" x1="0" x2="1" y1="0" y2=".12">
        <stop stopColor="#cbcbff" stopOpacity="0"/><stop offset="1" stopColor="#c1c8ff"/>
      </linearGradient>
      <path id="axis-cloud" d="M0 0C1-9 9-15 19-14C27-34 54-33 61-13C73-18 85-11 86 0Z"/>
      <path id="axis-glint" d="M0-9Q1-1 8 0Q1 1 0 9Q-1 1-8 0Q-1-1 0-9"/>
      <mask id="axis-trail">
        <path className="start-trace" d={route} pathLength="1" stroke="white" strokeWidth="6" strokeLinecap="round" strokeDasharray="1 1"/>
      </mask>
    </defs>
    <path d="M35 220C123 151 194 182 300 113Q428 33 520 45V220" fill="url(#axis-horizon)" opacity=".5"/>
    <path d="M82 220Q185 153 319 170T520 113V220" fill="url(#axis-horizon)" opacity=".75"/>
    <path d="M158 222Q304 154 378 172T522 136V222" stroke="white" opacity=".63"/>
    <g fill="white">
      <use href="#axis-cloud" transform="translate(116 72) scale(.84)" opacity=".75"/>
      <use href="#axis-cloud" transform="translate(443 105) scale(1.1)" opacity=".76"/>
      <use href="#axis-cloud" transform="translate(233 201) scale(.54)" opacity=".9"/>
      <use href="#axis-cloud" transform="translate(400 213) scale(1.65)" opacity=".48"/>
    </g>
    <g fill="#8e83ff">
      <use href="#axis-glint" transform="translate(251 47) scale(.85)"/>
      <use href="#axis-glint" transform="translate(92 126) scale(.6)"/>
      <use href="#axis-glint" transform="translate(419 122) scale(.7)"/>
      <circle cx="455" cy="44" r="2"/><circle cx="224" cy="90" r="1.6"/>
    </g>
    <g fill="white">
      <use href="#axis-glint" transform="translate(292 24) scale(.65)"/>
      <use href="#axis-glint" transform="translate(462 151) scale(1.2)"/>
      <use href="#axis-glint" transform="translate(475 140) scale(.46)"/>
    </g>
    <path className="start-route" d={route} mask="url(#axis-trail)" stroke="#9089f4" strokeWidth="2" strokeLinecap="round" strokeDasharray="4 7"/>
    <rect x="103" y="177" width="12" height="12" rx="3" fill="#fff" stroke="#847bec" strokeWidth="2" transform="rotate(45 109 183)"/>
    <rect x="248" y="152" width="15" height="15" rx="4" fill="#ffb265" stroke="#fff" strokeWidth="2.5" transform="rotate(45 255.5 159.5)"/>
    <g className="start-flight" style={flight}>
      <path d="M242 89L426 35L376 162L334 127L304 148L298 107Z" fill="#5149df" stroke="#5149df" strokeLinejoin="round" strokeWidth="3"/>
      <path d="M242 89L426 35L298 107Z" fill="#8e83ff" stroke="#8e83ff" strokeLinejoin="round" strokeWidth="3"/>
      <path d="M298 107L426 35L317 115L304 148Z" fill="#bdb9ff"/>
      <path d="M304 148L317 115L336 126Z" fill="#3e38bb"/>
      <path d="M317 115L426 35L376 162Z" fill="#6861f4" stroke="#6861f4" strokeLinejoin="round" strokeWidth="2"/>
      <path d="M317 115L426 35L365 153Z" fill="#6159ef"/>
      <path d="M329 117L369 148" stroke="#968fff" strokeWidth="1.5" strokeLinecap="round"/>
    </g>
  </svg>
}
