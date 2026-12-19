// Regenerates the brand images in assets/ (logo, hero banner). Run: node scripts/brand.mjs
// Plain SVG strings, no dependencies: GitHub renders them crisp at any size.
import { readFileSync, writeFileSync } from 'node:fs'

const C = { bg: '#03070b', panel: '#0a1118', line: '#16212b', text: '#f2f0eb', muted: '#8b98a5', dim: '#3a4652', cyan: '#07e1fe' }
const SANS = "Inter, 'Segoe UI', -apple-system, Helvetica, Arial, sans-serif"
const MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'DejaVu Sans Mono', monospace"
const out = (f, s) => { writeFileSync(new URL(`../assets/${f}`, import.meta.url), s.trim() + '\n'); console.log('wrote assets/' + f) }

// The mark: a pack between brackets. Grey bars are what compaction throws away, the cyan one is what Compacks keeps.
const markInner = (s = 1) => `
  <g fill="none" stroke="${C.text}" stroke-width="${8 * s}" stroke-linecap="round" stroke-linejoin="round">
    <path d="M${40 * s} ${24 * s} H${24 * s} V${104 * s} H${40 * s}"/>
    <path d="M${88 * s} ${24 * s} H${104 * s} V${104 * s} H${88 * s}"/>
  </g>
  <rect x="${40 * s}" y="${42 * s}" width="${30 * s}" height="${10 * s}" rx="${5 * s}" fill="${C.dim}"/>
  <rect x="${40 * s}" y="${59 * s}" width="${48 * s}" height="${10 * s}" rx="${5 * s}" fill="${C.cyan}"/>
  <rect x="${40 * s}" y="${76 * s}" width="${22 * s}" height="${10 * s}" rx="${5 * s}" fill="${C.dim}"/>`

out('brand/compacks-mark.svg', `
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" role="img" aria-label="Compacks">
  <rect width="128" height="128" rx="28" fill="${C.bg}"/>
  <rect x="1" y="1" width="126" height="126" rx="27" fill="none" stroke="${C.line}" stroke-width="2"/>
  ${markInner()}
</svg>`)

// Spacie's mark (from spacie.net), re-used inline so the images need no external file.
const spacie = readFileSync(new URL('../assets/brand/spacie-mark.svg', import.meta.url), 'utf8')
  .replace(/^<svg[^>]*>/, '').replace(/<\/svg>\s*$/, '')
const spacieAt = (x, y, size) => `<g transform="translate(${x} ${y}) scale(${size / 1385})">${spacie}</g>`

// Deterministic ASCII noise, the texture spacie.net uses, denser on the left and fading out.
function ascii(w, h, cols, rows, seed = 7) {
  const chars = ' .:-=+*%@#'
  let r = seed
  const rnd = () => ((r = (r * 1103515245 + 12345) % 2147483648) / 2147483648)
  const lines = []
  for (let y = 0; y < rows; y++) {
    let line = ''
    for (let x = 0; x < cols; x++) {
      const fade = Math.max(0, 1 - x / (cols * 0.55)) * (0.55 + 0.45 * Math.sin((x + y * 1.7) / 6))
      line += chars[Math.min(chars.length - 1, Math.floor(rnd() * fade * chars.length * 1.4))]
    }
    lines.push(`<tspan x="0" dy="${h / rows}">${line.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</tspan>`)
  }
  return `<text font-family="${MONO}" font-size="${(w / cols) * 1.62}" fill="${C.dim}" opacity="0.55" xml:space="preserve">${lines.join('')}</text>`
}

out('hero.svg', `
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 640" width="1280" height="640" role="img" aria-label="Compacks: compaction that keeps what matters. By Spacie.">
  <defs>
    <radialGradient id="glow" cx="0.3" cy="0.5" r="0.5"><stop offset="0" stop-color="${C.cyan}" stop-opacity="0.16"/><stop offset="1" stop-color="${C.cyan}" stop-opacity="0"/></radialGradient>
  </defs>
  <rect width="1280" height="640" fill="${C.bg}"/>
  ${ascii(1280, 640, 128, 32)}
  <rect width="1280" height="640" fill="url(#glow)"/>
  <g transform="translate(150 190)">
    <rect width="260" height="260" rx="56" fill="${C.bg}"/>
    <rect x="1.5" y="1.5" width="257" height="257" rx="55" fill="none" stroke="${C.line}" stroke-width="3"/>
    <g transform="translate(2 2)">${markInner(2)}</g>
  </g>
  <text x="500" y="300" font-family="${SANS}" font-size="112" font-weight="700" letter-spacing="-3" fill="${C.text}">Compacks</text>
  <text x="504" y="360" font-family="${SANS}" font-size="32" fill="${C.muted}">Compaction that keeps what matters.</text>
  <text x="504" y="410" font-family="${MONO}" font-size="20" fill="${C.cyan}">compact packs · any harness · client or server</text>
  ${spacieAt(1080, 556, 30)}
  <text x="1118" y="578" font-family="${MONO}" font-size="20" fill="${C.text}">spacie.net</text>
</svg>`)
