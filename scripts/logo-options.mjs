// Logo concepts for Compacks (compact + packs). Writes assets/brand/options/*.svg and a comparison sheet.
// Run: node scripts/logo-options.mjs
import { mkdirSync, writeFileSync } from 'node:fs'

const C = { bg: '#03070b', panel: '#0a1118', line: '#16212b', text: '#f2f0eb', muted: '#8b98a5', dim: '#3a4652', face: '#1b2732', deep: '#0f1820', cyan: '#07e1fe', ice: '#9ff4ff' }
const SANS = "Inter, 'Segoe UI', -apple-system, Helvetica, Arial, sans-serif"
const dir = new URL('../assets/brand/options/', import.meta.url)
mkdirSync(dir, { recursive: true })

// Each mark is drawn in a 128x128 box. The meaning line says what "compact" and "pack" are in the drawing.
const marks = {
  vacuum: {
    name: 'E · Vacuum Pack',
    meaning: 'The conversation vacuum-sealed: the pouch shrinks tight around it, but the message inside is still whole and readable.',
    svg: `
      <path d="M30 34 H98 Q88 72 98 110 H30 Q40 72 30 34 Z" fill="${C.face}" stroke="${C.text}" stroke-width="4" stroke-linejoin="round"/>
      <path d="M38 44 q4 10 0 20 M38 82 q4 8 0 16 M90 50 q-4 10 0 20 M90 86 q-4 8 0 14" fill="none" stroke="${C.dim}" stroke-width="3" stroke-linecap="round"/>
      <rect x="24" y="18" width="80" height="16" rx="4" fill="${C.text}"/>
      <path d="M28 34 l5 6 l5 -6 l5 6 l5 -6 l5 6 l5 -6 l5 6 l5 -6 l5 6 l5 -6 l5 6 l5 -6 l5 6 l5 -6" fill="${C.text}"/>
      <path d="M46 56 h36 a6 6 0 0 1 6 6 v18 a6 6 0 0 1 -6 6 h-22 l-10 8 v-8 h-4 a6 6 0 0 1 -6 -6 v-18 a6 6 0 0 1 6 -6 z" fill="${C.bg}" stroke="${C.ice}" stroke-width="3" stroke-linejoin="round"/>
      <rect x="48" y="64" width="32" height="6" rx="3" fill="${C.cyan}"/>
      <rect x="48" y="74" width="18" height="6" rx="3" fill="${C.dim}"/>`,
  },
  fold: {
    name: 'F · Fold',
    meaning: 'Compaction that folds instead of cuts: the long transcript is pleated into a small block, and it can always be unfolded. The cyan tab marks what is pinned.',
    svg: `
      <path d="M56 22 h12 v26 l-6 -5 l-6 5 z" fill="${C.cyan}"/>
      <path d="M18 34 L40 44 V104 L18 94 Z" fill="${C.text}"/>
      <path d="M40 44 L62 34 V94 L40 104 Z" fill="${C.muted}"/>
      <path d="M62 34 L84 44 V104 L62 94 Z" fill="${C.text}"/>
      <path d="M84 44 L106 34 V94 L84 104 Z" fill="${C.muted}"/>
      <g stroke="${C.dim}" stroke-width="3" stroke-linecap="round">
        <path d="M23 50 L35 55.5 M23 60 L35 65.5 M23 70 L31 73.7"/>
        <path d="M67 50 L79 55.5 M67 60 L79 65.5 M67 70 L75 73.7"/>
        <path d="M45 55.5 L57 50 M45 65.5 L57 60 M45 75.5 L53 71.8"/>
        <path d="M89 55.5 L101 50 M89 65.5 L101 60 M89 75.5 L97 71.8"/></g>`,
  },
  cubes: {
    name: 'G · Packing Cubes',
    meaning: 'Packing cubes in a case: context is packed into typed compartments (decisions, files, constraints...), not squashed into one blob. One cube is the critical one.',
    svg: `
      <path d="M50 30 V20 a4 4 0 0 1 4 -4 h20 a4 4 0 0 1 4 4 V30" fill="none" stroke="${C.text}" stroke-width="6"/>
      <rect x="16" y="30" width="96" height="80" rx="14" fill="${C.face}" stroke="${C.text}" stroke-width="6"/>
      <rect x="27" y="41" width="42" height="28" rx="6" fill="${C.dim}"/>
      <rect x="73" y="41" width="28" height="28" rx="6" fill="${C.cyan}"/>
      <rect x="27" y="73" width="28" height="26" rx="6" fill="${C.dim}"/>
      <rect x="59" y="73" width="42" height="26" rx="6" fill="${C.dim}"/>
      <g stroke="${C.face}" stroke-width="2.5" stroke-dasharray="3 3"><path d="M31 47 H65 M31 79 H51 M63 79 H97"/></g>
      <path d="M77 47 H97" stroke="${C.bg}" stroke-width="2.5" stroke-dasharray="3 3"/>`,
  },
  zip: {
    name: 'H · Zip C',
    meaning: 'A "C" made of a zipper: zip is how files get compacted, and a zip is how a pack gets closed. The cyan pull opens it back up.',
    svg: `
      <path d="M93.7 34.3 A42 42 0 1 0 93.7 93.7" fill="none" stroke="${C.text}" stroke-width="8" stroke-dasharray="5 5"/>
      <path d="M88 40 A34 34 0 1 0 88 88" fill="none" stroke="${C.text}" stroke-width="8" stroke-dasharray="5 5" stroke-dashoffset="5"/>
      <g transform="rotate(-45 98 30)"><rect x="88" y="20" width="20" height="30" rx="6" fill="${C.cyan}"/><rect x="94" y="36" width="8" height="10" rx="3" fill="${C.bg}"/></g>`,
  },
  gem: {
    name: 'I · Pressure Gem',
    meaning: 'Pressure turns coal into a diamond: compaction should make context more valuable, not less. Loose lines go in, a cut gem comes out.',
    svg: `
      <g stroke="${C.dim}" stroke-width="5" stroke-linecap="round"><path d="M28 18 H100 M38 28 H90"/></g>
      <path d="M48 38 L64 46 L80 38" fill="none" stroke="${C.text}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>
      <path d="M40 56 L52 46 H76 L88 56 L64 106 Z" fill="${C.cyan}"/>
      <path d="M40 56 H88 L64 106 Z" fill="#05b6cf"/>
      <path d="M52 46 L58 56 L64 46 L70 56 L76 46" fill="none" stroke="${C.bg}" stroke-width="2.5" stroke-linejoin="round"/>
      <path d="M40 56 H88 M58 56 L64 106 L70 56" fill="none" stroke="${C.bg}" stroke-width="2.5" stroke-linejoin="round"/>
      <path d="M40 56 L52 46 H76 L88 56 L64 106 Z" fill="none" stroke="${C.text}" stroke-width="4" stroke-linejoin="round"/>`,
  },
  capsule: {
    name: 'J · Capsule',
    meaning: 'A chat bubble that is also a capsule: the whole conversation in one small dose an agent can swallow after compaction.',
    svg: `
      <g transform="rotate(-35 64 60)">
        <path d="M64 38 H40 a22 22 0 0 0 0 44 H64 Z" fill="${C.text}"/>
        <path d="M64 38 H88 a22 22 0 0 1 0 44 H64 Z" fill="${C.cyan}"/>
        <path d="M34 50 a12 12 0 0 1 10 -5" fill="none" stroke="${C.bg}" stroke-width="3" stroke-linecap="round" opacity="0.35"/>
      </g>
      <path d="M38 88 L28 110 L54 96 Z" fill="${C.text}"/>
`,
  },
}

const tile = (inner) => `<rect width="128" height="128" rx="28" fill="${C.bg}"/><rect x="1" y="1" width="126" height="126" rx="27" fill="none" stroke="${C.line}" stroke-width="2"/>${inner}`

for (const [id, m] of Object.entries(marks)) {
  writeFileSync(new URL(`${id}.svg`, dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" role="img" aria-label="Compacks">${tile(m.svg)}</svg>\n`)
}

// Sheet: 3x2 cards, each with the mark big, small sizes (favicon test), a wordmark lockup and the meaning.
const wrap = (t, n) => t.split(' ').reduce((ls, w) => ((ls.at(-1) + ' ' + w).trim().length > n ? ls.push(w) : (ls[ls.length - 1] = (ls.at(-1) + ' ' + w).trim()), ls), [''])
const card = ([, m], i) => {
  const x = 40 + (i % 3) * 515, y = 110 + Math.floor(i / 3) * 560
  return `<g transform="translate(${x} ${y})">
    <rect width="490" height="530" rx="24" fill="${C.panel}" stroke="${C.line}" stroke-width="2"/>
    <text x="30" y="52" font-family="${SANS}" font-size="28" font-weight="700" fill="${C.text}">${m.name}</text>
    <g transform="translate(30 76) scale(1.5)">${tile(m.svg)}</g>
    <g transform="translate(250 76) scale(0.5)">${tile(m.svg)}</g>
    <g transform="translate(330 76) scale(0.25)">${tile(m.svg)}</g>
    <g transform="translate(370 76) scale(0.125)">${tile(m.svg)}</g>
    <g transform="translate(250 170)"><rect width="210" height="64" rx="12" fill="${C.text}"/>
      <g transform="translate(6 4) scale(0.44)">${tile(m.svg)}</g>
      <text x="70" y="42" font-family="${SANS}" font-size="27" font-weight="700" letter-spacing="-0.5" fill="${C.bg}">Compacks</text></g>
    <g transform="translate(30 300)"><g transform="scale(0.5)">${m.svg}</g>
      <text x="72" y="44" font-family="${SANS}" font-size="44" font-weight="700" letter-spacing="-1" fill="${C.text}">Compacks</text></g>
    ${wrap(m.meaning, 44).map((l, j) => `<text x="30" y="${408 + j * 28}" font-family="${SANS}" font-size="19" fill="${C.muted}">${l}</text>`).join('')}
  </g>`
}
writeFileSync(new URL('sheet.svg', dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1230" width="1600" height="1230">
  <rect width="1600" height="1230" fill="${C.bg}"/>
  <text x="40" y="72" font-family="${SANS}" font-size="38" font-weight="700" fill="${C.text}">Compacks: logo concepts <tspan fill="${C.muted}" font-weight="400">· compact + packs, round 2</tspan></text>
  ${Object.entries(marks).map(card).join('\n')}
</svg>\n`)
console.log('wrote', Object.keys(marks).length, 'options + sheet.svg in assets/brand/options/')
