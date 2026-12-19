// Screenshot real CLI output: node termshot.mjs <ansi.txt> <out.png> "<command line>" [cols]
// Capture with FORCE_COLOR=1 COLORTERM=truecolor so the colors are Spacie's exact palette.
import { readFileSync } from 'node:fs'
import { esc, page } from './page.mjs'

const [src, out, cmd = 'compacks', cols = '90'] = process.argv.slice(2)
function html(ansi) {
  let o = '', style = {}
  for (const part of ansi.split(/(\x1b\[[0-9;]*m)/)) {
    const m = /^\x1b\[([0-9;]*)m$/.exec(part)
    if (!m) { o += Object.keys(style).length ? `<span style="${Object.entries(style).map(([k, v]) => `${k}:${v}`).join(';')}">${esc(part)}</span>` : esc(part); continue }
    const c = m[1].split(';').map(Number)
    for (let i = 0; i < c.length; i++) {
      if (c[i] === 0) style = {}
      else if (c[i] === 1) style['font-weight'] = '700'
      else if (c[i] === 38 && c[i + 1] === 2) { style.color = `rgb(${c[i + 2]},${c[i + 3]},${c[i + 4]})`; i += 4 }
      else if (c[i] === 38 && c[i + 1] === 5) i += 2
    }
  }
  return o
}
const body = html(readFileSync(src, 'utf8').replace(/\s+$/, '').replace(/^\n+/, ''))
const lines = body.split('\n').length
const size = 14, lh = 1.5, cw = size * 0.6
const w = Math.ceil(Number(cols) * cw + 80), h = Math.ceil((lines + 2) * size * lh + 88)
page(`<div style="margin:0; height:100%; border:1px solid #16212b; border-radius:12px; background:#03070b; padding:26px 38px">
<pre style="font-size:${size}px; line-height:${lh}"><span class="d">$</span> <span class="w">${esc(cmd)}</span>\n\n${body}</pre></div>`, out, w, h, { bg: '#03070b' })
