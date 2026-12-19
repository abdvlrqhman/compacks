// Shared drawing kit for the images in assets/: Spacie palette, fonts turned into vector paths
// (so every image looks identical on any machine), and the Compacks mark.
import opentype from 'opentype.js'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

export const C = {
  bg: '#03070b', panel: '#0a1118', panel2: '#0e1720', line: '#16212b', line2: '#22303c',
  text: '#f2f0eb', muted: '#8b98a5', dim: '#4a5866', faint: '#2a3742',
  cyan: '#07e1fe', cyan2: '#05b6cf', cyan3: '#047f91', red: '#ff5d73', amber: '#ffb84d',
}

// Spacie's type: Unbounded for display, Geist for text, Geist Mono for code.
const FONTS = {
  'unbounded-800': 'https://fonts.gstatic.com/s/unbounded/v12/Yq6F-LOTXCb04q32xlpat-6uR42XTqtG65j2040.ttf',
  'unbounded-700': 'https://fonts.gstatic.com/s/unbounded/v12/Yq6F-LOTXCb04q32xlpat-6uR42XTqtG6__2040.ttf',
  'unbounded-400': 'https://fonts.gstatic.com/s/unbounded/v12/Yq6F-LOTXCb04q32xlpat-6uR42XTqtG6xjx040.ttf',
  'geist-400': 'https://fonts.gstatic.com/s/geist/v5/gyBhhwUxId8gMGYQMKR3pzfaWI_RnOM4nQ.ttf',
  'geist-600': 'https://fonts.gstatic.com/s/geist/v5/gyBhhwUxId8gMGYQMKR3pzfaWI_RQuQ4nQ.ttf',
  'geist-700': 'https://fonts.gstatic.com/s/geist/v5/gyBhhwUxId8gMGYQMKR3pzfaWI_Re-Q4nQ.ttf',
  'mono-400': 'https://fonts.gstatic.com/s/geistmono/v6/or3yQ6H-1_WfwkMZI_qYPLs1a-t7PU0AbeE9KJ5T.ttf',
  'mono-700': 'https://fonts.gstatic.com/s/geistmono/v6/or3yQ6H-1_WfwkMZI_qYPLs1a-t7PU0AbeHaL55T.ttf',
}
const dir = new URL('./.fonts/', import.meta.url).pathname
const cache = {}
export function font(name) {
  if (cache[name]) return cache[name]
  mkdirSync(dir, { recursive: true })
  const file = join(dir, `${name}.ttf`)
  if (!existsSync(file)) execFileSync('curl', ['-fsSL', FONTS[name], '-o', file])
  return (cache[name] = opentype.loadSync(file))
}

/** Width of `s` in px. */
export const measure = (s, f, size, spacing = 0) => font(f).getAdvanceWidth(s, size) + spacing * Math.max(0, [...s].length - 1)

/** Text as a <path>. anchor: start | middle | end. spacing: extra px between letters. */
export function text(s, x, y, { f = 'geist-400', size = 16, fill = C.text, anchor = 'start', spacing = 0, opacity } = {}) {
  const w = measure(s, f, size, spacing)
  let cx = anchor === 'middle' ? x - w / 2 : anchor === 'end' ? x - w : x
  const fo = font(f)
  let d = ''
  if (!spacing) d = fo.getPath(s, cx, y, size).toPathData(1)
  else for (const ch of s) { d += fo.getPath(ch, cx, y, size).toPathData(1); cx += fo.getAdvanceWidth(ch, size) + spacing }
  return `<path d="${d}" fill="${fill}"${opacity ? ` opacity="${opacity}"` : ''}/>`
}

/** ✓ and ✕ as strokes (the fonts don't carry them). (x, y) is the text baseline, like text(). */
export const check = (x, y, color = C.cyan, s = 14) => `<path d="M${x} ${y - s * 0.42} L${x + s * 0.36} ${y - s * 0.06} L${x + s * 0.95} ${y - s * 0.78}" stroke="${color}" stroke-width="2.2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>`
export const cross = (x, y, color = C.red, s = 14) => `<path d="M${x + s * 0.1} ${y - s * 0.8} L${x + s * 0.8} ${y - s * 0.1} M${x + s * 0.8} ${y - s * 0.8} L${x + s * 0.1} ${y - s * 0.1}" stroke="${color}" stroke-width="2.2" fill="none" stroke-linecap="round"/>`

// The mark: a pixel "C" drawn with ASCII glyphs going loose → dense, with a stream of glyphs pouring
// into a solid cyan core. Glyphs are vector rects, not font text.
const RAMP = ['.', ':', '-', '=', '+', '*', '#']
function glyph(ch, x, y, s, fill) {
  const u = s / 8
  const r = (gx, gy, w, h) => `<rect x="${(x + gx * u).toFixed(2)}" y="${(y + gy * u).toFixed(2)}" width="${(w * u).toFixed(2)}" height="${(h * u).toFixed(2)}" rx="${(u * 0.35).toFixed(2)}"/>`
  const parts = {
    '.': [r(3, 5, 2, 2)],
    ':': [r(3, 1.5, 2, 2), r(3, 5, 2, 2)],
    '-': [r(1, 3.4, 6, 1.6)],
    '=': [r(1, 2.2, 6, 1.6), r(1, 4.6, 6, 1.6)],
    '+': [r(1, 3.2, 6, 1.6), r(3.2, 1, 1.6, 6)],
    '*': [r(1, 3.2, 6, 1.6), r(3.2, 1, 1.6, 6), `<g transform="rotate(45 ${x + 4 * u} ${y + 4 * u})">${r(1.6, 3.4, 4.8, 1.2)}${r(3.4, 1.6, 1.2, 4.8)}</g>`],
    '#': [r(2, 0.8, 1.5, 6.4), r(4.5, 0.8, 1.5, 6.4), r(0.8, 2, 6.4, 1.5), r(0.8, 4.5, 6.4, 1.5)],
  }[ch]
  return `<g fill="${fill}">${parts.join('')}</g>`
}
const shade = (i) => (i < 2 ? C.dim : i < 4 ? C.muted : C.text)
const CMASK = ['...######..', '.#########.', '###.....###', '##.........', '##.........', '##.........', '##.........', '##.........', '###.....###', '.#########.', '...######..']

/** The mark's glyphs in a 110x110 box at (0,0). */
export function markGlyphs() {
  const s = 10, out = []
  CMASK.forEach((row, r) => [...row].forEach((v, c) => {
    const x = c * s, y = r * s, dx = c - 5, dy = r - 5
    if (v === '#') {
      const a = Math.atan2(dy, dx), t = (a < 0 ? -a : 2 * Math.PI - a) / (2 * Math.PI)
      const lvl = Math.max(1, Math.min(6, Math.round(1 + t * 5.6)))
      out.push(glyph(RAMP[lvl], x, y, s, shade(lvl)))
    } else if (dy === 0 && dx >= 2 && dx <= 5) {
      const lvl = [6, 4, 2, 1][dx - 2]
      out.push(glyph(RAMP[lvl], x, y, s, shade(lvl)))
    }
  }))
  out.push(`<rect x="${3 * s + 3}" y="${4 * s + 1}" width="${3 * s - 2}" height="${3 * s - 2}" rx="4" fill="${C.cyan}"/>`)
  return out.join('')
}

/** The app-icon tile (128x128) with the mark. */
export const tile = (bg = C.bg) =>
  `<rect width="128" height="128" rx="28" fill="${bg}"/><rect x="1" y="1" width="126" height="126" rx="27" fill="none" stroke="${C.line}" stroke-width="2"/><g transform="translate(9 9)">${markGlyphs()}</g>`

export function svg(w, h, body, label = 'Compacks') {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="${label}">\n${body}\n</svg>\n`
}

export function save(rel, content) {
  const p = new URL(`../assets/${rel}`, import.meta.url).pathname
  mkdirSync(join(p, '..'), { recursive: true })
  writeFileSync(p, content)
  console.log('wrote assets/' + rel)
  return p
}

/** Render an SVG file to PNG with Chromium (Playwright's headless shell). */
export function png(svgPath, out, w, h, scale = 1) {
  const pw = process.env.PLAYWRIGHT_BROWSERS_PATH
  const shell = readdirSync(pw).filter((d) => d.startsWith('chromium_headless_shell') && !d.includes('damaged')).sort().pop()
  const bin = join(pw, shell, readdirSync(join(pw, shell)).find((d) => d.startsWith('chrome-')), 'chrome-headless-shell')
  const html = `/tmp/compacks-png.html`
  writeFileSync(html, `<html><body style="margin:0;background:transparent"><img src="file://${svgPath}" width="${w}" height="${h}"></body></html>`)
  execFileSync(bin, ['--no-sandbox', '--disable-gpu', '--hide-scrollbars', `--force-device-scale-factor=${scale}`, '--default-background-color=00000000', `--window-size=${w},${h}`, `--screenshot=${out}`, `file://${html}`], { stdio: 'ignore', timeout: 40000 })
  console.log('wrote', out.replace(/.*\/assets\//, 'assets/'))
}
