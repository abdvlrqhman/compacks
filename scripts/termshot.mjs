// Screenshot real CLI output in Spacie style: node scripts/termshot.mjs <ansi.txt> <out.png> [title] [cols]
// Feed it output captured with FORCE_COLOR=1 COLORTERM=truecolor. Needs Chromium (Playwright's headless shell).
import { execFileSync } from 'node:child_process'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [src, out, title = 'compacks', cols = '96'] = process.argv.slice(2)
const fonts = new URL('./.fonts/', import.meta.url).pathname
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;')

// ANSI SGR → spans (truecolor, 256-color, bold, reset).
function html(ansi) {
  let out = '', style = {}
  for (const part of ansi.split(/(\x1b\[[0-9;]*m)/)) {
    const m = /^\x1b\[([0-9;]*)m$/.exec(part)
    if (!m) { out += Object.keys(style).length ? `<span style="${Object.entries(style).map(([k, v]) => `${k}:${v}`).join(';')}">${esc(part)}</span>` : esc(part); continue }
    const c = m[1].split(';').map(Number)
    for (let i = 0; i < c.length; i++) {
      if (c[i] === 0) style = {}
      else if (c[i] === 1) style['font-weight'] = '700'
      else if (c[i] === 38 && c[i + 1] === 2) { style.color = `rgb(${c[i + 2]},${c[i + 3]},${c[i + 4]})`; i += 4 }
      else if (c[i] === 38 && c[i + 1] === 5) { i += 2 }
    }
  }
  return out
}

const body = html(readFileSync(src, 'utf8').replace(/\s+$/, ''))
const page = `<!doctype html><html><head><style>
@font-face { font-family: GM; src: url(file://${fonts}GeistMono-400.ttf); font-weight: 400 }
@font-face { font-family: GM; src: url(file://${fonts}GeistMono-700.ttf); font-weight: 700 }
@font-face { font-family: G; src: url(file://${fonts}Geist-600.ttf); font-weight: 600 }
html, body { margin: 0; background: transparent }
.win { display: inline-block; margin: 28px; background: #03070b; border: 1px solid #16212b; border-radius: 14px; box-shadow: 0 24px 60px rgba(0,0,0,.45), 0 0 0 1px rgba(7,225,254,.04); overflow: hidden }
.bar { height: 38px; display: flex; align-items: center; gap: 8px; padding: 0 16px; border-bottom: 1px solid #16212b; background: #0a1118 }
.dot { width: 11px; height: 11px; border-radius: 50%; background: #16212b }
.t { margin-left: 10px; font: 600 13px G; color: #8b98a5; letter-spacing: .02em }
pre { margin: 0; padding: 20px 24px 24px; font: 400 14.5px/1.55 GM; color: #f2f0eb; width: ${cols}ch; white-space: pre-wrap; word-break: break-word }
</style></head><body><div class="win"><div class="bar"><span class="dot"></span><span class="dot"></span><span class="dot"></span><span class="t">${esc(title)}</span></div><pre>${body}</pre></div></body></html>`
const tmp = '/tmp/termshot.html'
writeFileSync(tmp, page)
const pw = process.env.PLAYWRIGHT_BROWSERS_PATH
const shell = readdirSync(pw).filter((d) => d.startsWith('chromium_headless_shell') && !d.includes('damaged')).sort().pop()
const bin = join(pw, shell, readdirSync(join(pw, shell)).find((d) => d.startsWith('chrome-')), 'chrome-headless-shell')
// Measure first, then shoot at the exact size, 2x for crisp text.
const lines = body.split('\n').length
const w = Math.round(Number(cols) * 8.75 + 48 + 58), h = Math.round(lines * 22.5 + 38 + 44 + 58)
execFileSync(bin, ['--no-sandbox', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=2', '--default-background-color=00000000', `--window-size=${w},${h}`, `--screenshot=${out}`, `file://${tmp}`], { stdio: 'ignore', timeout: 40000 })
console.log(`wrote ${out} (${w}x${h} @2x)`)
