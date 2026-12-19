// Compacks logo, Spacie ASCII direction: loose characters get denser and end in one solid cyan block.
// Characters are drawn as vector shapes (not font text) so the logo looks the same everywhere.
// Writes assets/brand/options/ascii-*.svg and ascii-sheet.svg. Run: node scripts/logo-ascii.mjs
import { writeFileSync } from 'node:fs'

const C = { bg: '#03070b', panel: '#0a1118', line: '#16212b', text: '#f2f0eb', muted: '#8b98a5', dim: '#3a4652', cyan: '#07e1fe' }
const SANS = "Inter, 'Segoe UI', -apple-system, Helvetica, Arial, sans-serif"
const MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'DejaVu Sans Mono', monospace"
const dir = new URL('../assets/brand/options/', import.meta.url)

// One glyph in a cell of size s at (x, y) top-left. Ramp from loosest to densest.
const RAMP = ['.', ':', '-', '=', '+', '*', '#', 'block']
function glyph(ch, x, y, s, fill) {
  const u = s / 8, r = (gx, gy, w, h) => `<rect x="${(x + gx * u).toFixed(2)}" y="${(y + gy * u).toFixed(2)}" width="${(w * u).toFixed(2)}" height="${(h * u).toFixed(2)}" rx="${(u * 0.35).toFixed(2)}"/>`
  const parts = {
    '.': [r(3, 5, 2, 2)],
    ':': [r(3, 1.5, 2, 2), r(3, 5, 2, 2)],
    '-': [r(1, 3.4, 6, 1.6)],
    '=': [r(1, 2.2, 6, 1.6), r(1, 4.6, 6, 1.6)],
    '+': [r(1, 3.2, 6, 1.6), r(3.2, 1, 1.6, 6)],
    '*': [r(1, 3.2, 6, 1.6), r(3.2, 1, 1.6, 6), `<g transform="rotate(45 ${x + 4 * u} ${y + 4 * u})">${r(1.6, 3.4, 4.8, 1.2)}${r(3.4, 1.6, 1.2, 4.8)}</g>`],
    '#': [r(2, 0.8, 1.5, 6.4), r(4.5, 0.8, 1.5, 6.4), r(0.8, 2, 6.4, 1.5), r(0.8, 4.5, 6.4, 1.5)],
    block: [r(0.5, 0.5, 7, 7)],
  }[ch]
  return `<g fill="${fill}">${parts.join('')}</g>`
}
const shade = (i) => (i < 2 ? C.dim : i < 4 ? C.muted : C.text)

// R1: funnel. Rows narrow and densify into a cyan block.
function funnel() {
  const rows = [[9, 0], [7, 2], [5, 4], [3, 6]], s = 11, out = []
  rows.forEach(([n, d], ri) => {
    for (let i = 0; i < n; i++) {
      const lvl = Math.min(6, d + (i % 2)), x = 64 - (n * s) / 2 + i * s, y = 14 + ri * 15
      out.push(glyph(RAMP[lvl], x, y, s, shade(lvl)))
    }
  })
  out.push(`<rect x="47" y="78" width="34" height="34" rx="5" fill="${C.cyan}"/>`)
  return out.join('')
}

// R2: a pixel "C" whose stroke densifies along its length (top tip loose, bottom tip dense), around a cyan core.
const CMASK = [
  '...######..',
  '.#########.',
  '###.....###',
  '##.........',
  '##.........',
  '##.........',
  '##.........',
  '##.........',
  '###.....###',
  '.#########.',
  '...######..',
]
function ringC(stream = false) {
  const s = 10, m = 9, out = []
  CMASK.forEach((row, r) => [...row].forEach((v, c) => {
    const x = m + c * s, y = m + r * s, dx = c - 5, dy = r - 5
    if (v === '#') {
      // progress around the C from the top tip (0) to the bottom tip (1), counter-clockwise on screen
      const a = Math.atan2(dy, dx), t = (a < 0 ? -a : 2 * Math.PI - a) / (2 * Math.PI)
      const lvl = Math.max(1, Math.min(6, Math.round(1 + t * 5.6)))
      out.push(glyph(RAMP[lvl], x, y, s, shade(lvl)))
    } else if (stream && dy === 0 && dx >= 2) {
      const lvl = [6, 4, 2, 1][dx - 2]
      if (lvl !== undefined) out.push(glyph(RAMP[lvl], x, y, s, shade(lvl)))
    }
  }))
  out.push(`<rect x="${m + 3 * s + 3}" y="${m + 4 * s + 1}" width="${3 * s - 2}" height="${3 * s - 2}" rx="4" fill="${C.cyan}"/>`)
  return out.join('')
}

const marks = [
  { id: 'ascii-funnel', name: 'R1 · Funnel', meaning: 'Loose characters pour in, rows get denser and tighter, and it all ends as one solid cyan block: the pack.', icon: funnel() },
  { id: 'ascii-c', name: 'R2 · Density C', meaning: 'A "C" whose stroke goes from loose dots to dense hashes: compaction along the letter, around a cyan core.', icon: ringC(false) },
  { id: 'ascii-c-stream', name: 'R3 · Pour-in C', meaning: 'Same C, with a stream of characters flowing into the core through its opening: context going into the pack.', icon: ringC(true) },
]

const tile = (inner) => `<rect width="128" height="128" rx="28" fill="${C.bg}"/><rect x="1" y="1" width="126" height="126" rx="27" fill="none" stroke="${C.line}" stroke-width="2"/>${inner}`
for (const m of marks) writeFileSync(new URL(`${m.id}.svg`, dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" role="img" aria-label="Compacks">${tile(m.icon)}</svg>\n`)

const wrap = (t, n) => t.split(' ').reduce((ls, w) => ((ls.at(-1) + ' ' + w).trim().length > n ? ls.push(w) : (ls[ls.length - 1] = (ls.at(-1) + ' ' + w).trim()), ls), [''])
const W = 500, H = 600
const card = (m, i) => `<g transform="translate(${30 + i * (W + 25)} 110)">
  <rect width="${W}" height="${H}" rx="22" fill="${C.panel}" stroke="${C.line}" stroke-width="2"/>
  <text x="28" y="50" font-family="${SANS}" font-size="27" font-weight="700" fill="${C.text}">${m.name}</text>
  <g transform="translate(28 76) scale(1.9)">${tile(m.icon)}</g>
  <g transform="translate(300 76) scale(0.75)">${tile(m.icon)}</g>
  <g transform="translate(410 76) scale(0.375)">${tile(m.icon)}</g>
  <g transform="translate(410 136) scale(0.1875)">${tile(m.icon)}</g>
  <g transform="translate(300 192)"><rect width="172" height="128" rx="18" fill="${C.text}"/><g transform="translate(46 24) scale(0.625)">${tile(m.icon)}</g></g>
  <path d="M28 348 H${W - 28}" stroke="${C.line}" stroke-width="2"/>
  <g transform="translate(28 370)"><g transform="scale(0.55)">${tile(m.icon)}</g>
    <text x="86" y="50" font-family="${MONO}" font-size="44" font-weight="700" fill="${C.text}">compacks</text></g>
  ${wrap(m.meaning, 46).map((l, j) => `<text x="28" y="${490 + j * 28}" font-family="${SANS}" font-size="19" fill="${C.muted}">${l}</text>`).join('')}
</g>`
writeFileSync(new URL('ascii-sheet.svg', dir), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 740" width="1600" height="740">
  <rect width="1600" height="740" fill="${C.bg}"/>
  <text x="30" y="70" font-family="${SANS}" font-size="38" font-weight="700" fill="${C.text}">Compacks: Spacie ASCII direction <tspan fill="${C.muted}" font-weight="400">· refined</tspan></text>
  ${marks.map(card).join('\n')}
</svg>\n`)
console.log('wrote', marks.length, 'ASCII marks + ascii-sheet.svg')
