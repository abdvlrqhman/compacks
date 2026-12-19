// Logo concepts for Compacks (compact + packs), round 3: four directions, two concepts each.
// Writes assets/brand/options/<id>.svg (icon) and sheet.svg. Run: node scripts/logo-options.mjs
import { mkdirSync, readdirSync, rmSync, writeFileSync } from 'node:fs'

const C = { bg: '#03070b', panel: '#0a1118', line: '#16212b', text: '#f2f0eb', muted: '#8b98a5', dim: '#3a4652', face: '#c9ced3', cyan: '#07e1fe', cyan2: '#05b6cf', cyan3: '#048a9e' }
const SANS = "Inter, 'Segoe UI', -apple-system, Helvetica, Arial, sans-serif"
const MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'DejaVu Sans Mono', monospace"
const dir = new URL('../assets/brand/options/', import.meta.url)
mkdirSync(dir, { recursive: true })
for (const f of readdirSync(dir)) rmSync(new URL(f, dir))

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;')
const word = (x, y, size, font = SANS, fill = C.text) => `<text x="${x}" y="${y}" font-family="${font}" font-size="${size}" font-weight="700" letter-spacing="${font === MONO ? 0 : -1}" fill="${fill}">${font === MONO ? 'compacks' : 'Compacks'}</text>`

// "compacks" whose letters get narrower and tighter left to right: the name being compacted.
function squeezed(x0, y, size, last = C.cyan) {
  const adv = { c: 0.56, o: 0.62, m: 0.9, p: 0.62, a: 0.58, k: 0.56, s: 0.52 }
  let x = x0
  return [...'compacks'].map((ch, i) => {
    const s = 1 - i * 0.065, g = (0.1 - i * 0.022) * size
    const t = `<text transform="translate(${x.toFixed(1)} ${y}) scale(${s.toFixed(3)} 1)" font-family="${SANS}" font-size="${size}" font-weight="800" fill="${i === 7 ? last : C.text}">${ch}</text>`
    x += adv[ch] * size * s + g
    return t
  }).join('')
}

// Spacie-style ASCII: a C drawn in characters, denser toward the inside, with a solid cyan core.
function asciiC() {
  const ramp = '.:-=+*%@', n = 11, cell = 10, out = []
  for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) {
    const dx = c - 5, dy = r - 5, d = Math.hypot(dx, dy), a = Math.atan2(dy, dx)
    const x = 9 + c * cell + cell / 2, y = 12 + r * cell + cell * 0.8
    if (d < 1.6) { out.push(`<rect x="${x - 5}" y="${y - 8.5}" width="10" height="10" fill="${C.cyan}"/>`); continue }
    if (d < 2.6 || d > 5.6 || Math.abs(a) < Math.PI / 4.2) continue
    out.push(`<text x="${x}" y="${y}" text-anchor="middle" fill="${d < 3.8 ? C.text : C.muted}">${esc(ramp[Math.max(0, Math.min(7, Math.round((5.6 - d) / 3 * 7)))])}</text>`)
  }
  return `<g font-family="${MONO}" font-size="12" font-weight="700">${out.join('')}</g>`
}

const marks = [
  // 1. Wordmark compression
  { dir: 'Wordmark', id: 'squeeze', name: 'Squeeze',
    meaning: 'The name compacts itself: every letter is narrower and tighter than the one before. The last letter, in cyan, is what survives.',
    icon: `<text transform="translate(16 92) scale(1 1)" font-family="${SANS}" font-size="84" font-weight="800" fill="${C.dim}">c</text>
      <text transform="translate(46 92) scale(0.72 1)" font-family="${SANS}" font-size="84" font-weight="800" fill="${C.text}">c</text>
      <text transform="translate(72 92) scale(0.46 1)" font-family="${SANS}" font-size="84" font-weight="800" fill="${C.cyan}">c</text>`,
    lockup: squeezed(0, 74, 84) },
  { dir: 'Wordmark', id: 'cursor', name: 'com▌packs',
    meaning: 'COM and PACKS pressed together by a cyan bar, which doubles as a terminal cursor: the moment of compaction, inside your agent.',
    icon: `<text x="18" y="88" font-family="${SANS}" font-size="64" font-weight="800" fill="${C.muted}">c</text>
      <rect x="57" y="34" width="12" height="62" rx="3" fill="${C.cyan}"/>
      <text x="72" y="88" font-family="${SANS}" font-size="64" font-weight="800" fill="${C.text}">p</text>`,
    lockup: `<text x="0" y="72" font-family="${SANS}" font-size="76" font-weight="800" letter-spacing="-2" fill="${C.muted}">com</text>
      <rect x="148" y="10" width="13" height="80" rx="3" fill="${C.cyan}"/>
      <text x="166" y="72" font-family="${SANS}" font-size="76" font-weight="800" letter-spacing="-2" fill="${C.text}">packs</text>` },
  // 2. Spacie ASCII
  { dir: 'Spacie ASCII', id: 'funnel', name: 'ASCII Funnel',
    meaning: 'spacie.net\'s ASCII texture: loose characters pour in, get denser row by row, and end as one solid cyan block.',
    icon: `<g font-family="${MONO}" font-weight="700" text-anchor="middle">
      <text x="64" y="30" font-size="13" fill="${C.dim}" xml:space="preserve">. : - = + * %</text>
      <text x="64" y="50" font-size="13" fill="${C.muted}" xml:space="preserve">:-=+*%@</text>
      <text x="64" y="70" font-size="13" fill="${C.text}" xml:space="preserve">=*%@#</text></g>
      <rect x="50" y="80" width="28" height="28" rx="3" fill="${C.cyan}"/>`,
    font: MONO },
  { dir: 'Spacie ASCII', id: 'ascii-c', name: 'ASCII C',
    meaning: 'A "C" drawn in characters, getting denser toward the middle, wrapped around a solid cyan core: noise outside, signal inside.',
    icon: asciiC(), font: MONO },
  // 3. Minimal geometric
  { dir: 'Geometric', id: 'hex-c', name: 'C-Box',
    meaning: 'A box (the pack) whose outline is cut open into a "C", holding a small cyan cube: the compacted pack inside Compacks.',
    icon: `<path d="M104 52 V42 L64 19 L24 42 V86 L64 109 L104 86 V76" fill="none" stroke="${C.text}" stroke-width="11" stroke-linecap="round" stroke-linejoin="round"/>
      <path d="M64 44 L82 54 L64 64 L46 54 Z" fill="${C.cyan}"/>
      <path d="M46 54 L64 64 V85 L46 75 Z" fill="${C.cyan2}"/>
      <path d="M64 64 L82 54 V75 L64 85 Z" fill="${C.cyan3}"/>` },
  { dir: 'Geometric', id: 'rings', name: 'Nested C',
    meaning: 'Three "C"s packed inside each other, gaps shrinking toward the center: loose context outside, compact core (cyan) inside.',
    icon: `<path d="M97.2 30.8 A47 47 0 1 0 97.2 97.2" fill="none" stroke="${C.dim}" stroke-width="9" stroke-linecap="round"/>
      <path d="M86.6 41.4 A32 32 0 1 0 86.6 86.6" fill="none" stroke="${C.text}" stroke-width="10" stroke-linecap="round"/>
      <path d="M79.5 48.5 A22 22 0 1 0 79.5 79.5" fill="none" stroke="${C.cyan}" stroke-width="11" stroke-linecap="round"/>` },
  // 4. Mascot
  { dir: 'Mascot', id: 'packy', name: 'Packy the Box',
    meaning: 'A little box creature with a cyan lid: it swallows a long conversation and keeps every important bit safe inside.',
    icon: `<path d="M64 22 L104 42 L64 62 L24 42 Z" fill="${C.cyan}"/>
      <path d="M24 42 L64 62 V108 L24 88 Z" fill="${C.text}"/>
      <path d="M64 62 L104 42 V88 L64 108 Z" fill="${C.face}"/>
      <ellipse cx="38" cy="66" rx="4.5" ry="6.5" fill="${C.bg}"/><ellipse cx="52" cy="73" rx="4.5" ry="6.5" fill="${C.bg}"/>
      <path d="M38 82 q7 8 14 7" fill="none" stroke="${C.bg}" stroke-width="3.5" stroke-linecap="round"/>
      <path d="M64 22 L104 42 V88 L64 108 L24 88 V42 Z M24 42 L64 62 L104 42 M64 62 V108" fill="none" stroke="${C.bg}" stroke-width="2" stroke-linejoin="round"/>` },
  { dir: 'Mascot', id: 'backpack', name: 'Backpack Buddy',
    meaning: 'A pack, literally: a friendly backpack whose cyan front pocket holds what your agent must never forget.',
    icon: `<path d="M50 36 V28 a14 14 0 0 1 28 0 V36" fill="none" stroke="${C.text}" stroke-width="7"/>
      <rect x="28" y="34" width="72" height="78" rx="24" fill="${C.text}"/>
      <circle cx="52" cy="58" r="5.5" fill="${C.bg}"/><circle cx="76" cy="58" r="5.5" fill="${C.bg}"/>
      <path d="M58 66 q6 5 12 0" fill="none" stroke="${C.bg}" stroke-width="3.5" stroke-linecap="round"/>
      <rect x="38" y="76" width="52" height="28" rx="10" fill="${C.cyan}"/>
      <path d="M44 84 H84" stroke="${C.cyan3}" stroke-width="3" stroke-dasharray="4 3"/>` },
]

const tile = (inner) => `<rect width="128" height="128" rx="28" fill="${C.bg}"/><rect x="1" y="1" width="126" height="126" rx="27" fill="none" stroke="${C.line}" stroke-width="2"/>${inner}`
for (const m of marks) writeFileSync(new URL(`${m.id}.svg`, dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" role="img" aria-label="Compacks">${tile(m.icon)}</svg>\n`)

// Sheet: one column per direction, two concepts each.
const wrap = (t, n) => t.split(' ').reduce((ls, w) => ((ls.at(-1) + ' ' + w).trim().length > n ? ls.push(w) : (ls[ls.length - 1] = (ls.at(-1) + ' ' + w).trim()), ls), [''])
const W = 375, H = 560
const card = (m, i) => {
  const x = 30 + Math.floor(i / 2) * (W + 15), y = 150 + (i % 2) * (H + 20)
  const lock = m.lockup
    ? `<g transform="translate(24 300) scale(${(W - 48) / 470})">${m.lockup}</g>`
    : `<g transform="translate(24 296)"><g transform="scale(0.5)">${tile(m.icon)}</g>${word(78, 46, 40, m.font ?? SANS)}</g>`
  return `<g transform="translate(${x} ${y})">
    <rect width="${W}" height="${H}" rx="22" fill="${C.panel}" stroke="${C.line}" stroke-width="2"/>
    <text x="24" y="46" font-family="${SANS}" font-size="25" font-weight="700" fill="${C.text}">${esc(m.name)}</text>
    <g transform="translate(24 68) scale(1.4)">${tile(m.icon)}</g>
    <g transform="translate(222 68) scale(0.5)">${tile(m.icon)}</g>
    <g transform="translate(294 68) scale(0.25)">${tile(m.icon)}</g>
    <g transform="translate(334 68) scale(0.125)">${tile(m.icon)}</g>
    <g transform="translate(222 150)"><rect width="128" height="96" rx="16" fill="${C.text}"/><g transform="translate(24 8) scale(0.625)">${tile(m.icon)}</g></g>
    <path d="M24 280 H${W - 24}" stroke="${C.line}" stroke-width="2"/>
    ${lock}
    ${wrap(m.meaning, 36).map((l, j) => `<text x="24" y="${420 + j * 26}" font-family="${SANS}" font-size="17.5" fill="${C.muted}">${esc(l)}</text>`).join('')}
  </g>`
}
const heads = [...new Set(marks.map((m) => m.dir))].map((d, i) =>
  `<text x="${30 + i * (W + 15) + 4}" y="132" font-family="${MONO}" font-size="20" fill="${C.cyan}">${i + 1} · ${esc(d)}</text>`).join('')
writeFileSync(new URL('sheet.svg', dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1320" width="1600" height="1320">
  <rect width="1600" height="1320" fill="${C.bg}"/>
  <text x="30" y="70" font-family="${SANS}" font-size="38" font-weight="700" fill="${C.text}">Compacks: logo concepts <tspan fill="${C.muted}" font-weight="400">· round 3 · four directions</tspan></text>
  ${heads}
  ${marks.map(card).join('\n')}
</svg>\n`)
console.log('wrote', marks.length, 'concepts + sheet.svg in assets/brand/options/')
