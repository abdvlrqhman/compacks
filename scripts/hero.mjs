// The hero / social image, composed like spacie.net's own: an ASCII field on the left (here the
// Compacks "C", loose characters densifying around a cyan core they pour into), Unbounded on the right.
import { readFileSync } from 'node:fs'
import { esc, page } from './page.mjs'

const W = 1280, H = 640
const CW = 7.8, LH = 18 // Geist Mono 13px cell
const cols = 84, rows = Math.ceil(H / LH)
const ramp = ' .:-=+*%@#'
let seed = 11
const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648)

const cx = 300, cy = 318, R1 = 248, R0 = 136, gap = Math.PI / 4.4
const core = { x0: 238, x1: 362, y0: 264, y1: 372 }
const lines = []
for (let r = 0; r < rows; r++) {
  let line = ''
  for (let c = 0; c < cols; c++) {
    const x = c * CW + CW / 2, y = r * LH + LH / 2
    const dx = x - cx, dy = y - cy, d = Math.hypot(dx, dy), a = Math.atan2(dy, dx)
    let ch = ' ', cls = 'f'
    if (x >= core.x0 && x <= core.x1 && y >= core.y0 && y <= core.y1) {
      ch = '#@%'[Math.floor(rnd() * 3)]; cls = 'c'
    } else if (d >= R0 && d <= R1 && Math.abs(a) > gap) {
      // progress around the C, top tip 0 → bottom tip 1: denser as it goes
      const t = ((a < 0 ? -a : 2 * Math.PI - a) - gap) / (2 * Math.PI - 2 * gap)
      const edge = 1 - Math.abs((d - (R0 + R1) / 2) / ((R1 - R0) / 2)) // 1 in the middle of the stroke
      const v = Math.min(0.999, (0.42 + 0.58 * t) * (0.62 + 0.38 * edge) + (rnd() - 0.5) * 0.16)
      ch = ramp[Math.max(1, Math.floor(v * ramp.length))]
      cls = v > 0.62 ? 'w' : v > 0.4 ? 'm' : 'd'
    } else if (Math.abs(dy) < LH * 0.6 && x > core.x1 + 6 && x < 640) {
      // the stream pouring into the core through the opening
      const t = (x - core.x1) / (640 - core.x1)
      ch = ramp[Math.max(1, Math.round((1 - t) * 8))]
      cls = t < 0.55 ? 'c' : 'd'
    } else if (rnd() < 0.5 * Math.max(0, 1 - x / 560) ** 1.6) {
      // background texture, fading out to the right like spacie.net's
      ch = ramp[1 + Math.floor(rnd() * 4)]; cls = 'f'
    }
    line += ch === ' ' ? ' ' : `<span class="${cls}">${esc(ch)}</span>`
  }
  lines.push(line)
}

const spacie = readFileSync(new URL('../assets/brand/spacie-mark.svg', import.meta.url), 'utf8')
const html = `
<pre style="position:absolute; left:0; top:0; font-size:13px; line-height:${LH}px">${lines.join('\n')}</pre>
<div style="position:absolute; left:668px; top:214px">
  <div style="font: 800 82px/1 U; letter-spacing: -1.5px">Compacks</div>
  <div style="font: 400 31px/1.3 G; color:#8b98a5; margin-top: 26px">Compaction that keeps<br>what matters.</div>
</div>
<div style="position:absolute; left:670px; top:520px; display:flex; align-items:center; gap:12px">
  <div style="width:30px;height:30px">${spacie.replace('width="1024" height="1024"', 'width="30" height="30"')}</div>
  <div style="font: 400 20px M; color:#07e1fe">spacie.net</div>
</div>`
const out = new URL('../assets/hero.png', import.meta.url).pathname
page(html, out, W, H)
