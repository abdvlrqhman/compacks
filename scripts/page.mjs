// Renders an HTML fragment to PNG with Spacie's fonts (Unbounded, Geist, Geist Mono) via Chromium.
// Used for every raster image in assets/: the hero, the ASCII diagrams and the CLI screenshots.
import { execFileSync } from 'node:child_process'
import { readdirSync, unlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { font } from './lib.mjs'

export const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

/** Inline color markup for ASCII art: [c]cyan[/] [w]white[/] [m]muted[/] [d]dim[/] [r]red[/] [b]bold[/]. */
export function markup(src) {
  return esc(src).replace(/\[(c|w|m|d|r|b|f)\]/g, '<span class="$1">').replace(/\[\/\]/g, '</span>')
}

export function page(html, out, w, h, { bg = '#03070b' } = {}) {
  for (const f of ['unbounded-800', 'unbounded-700', 'geist-400', 'geist-600', 'mono-400', 'mono-700']) font(f) // make sure the files exist
  const dir = new URL('./.fonts/', import.meta.url).pathname
  const doc = `<!doctype html><html><head><meta charset="utf-8"><style>
@font-face { font-family: U; src: url(file://${dir}unbounded-800.ttf); font-weight: 800 }
@font-face { font-family: U; src: url(file://${dir}unbounded-700.ttf); font-weight: 700 }
@font-face { font-family: G; src: url(file://${dir}geist-400.ttf); font-weight: 400 }
@font-face { font-family: G; src: url(file://${dir}geist-600.ttf); font-weight: 600 }
@font-face { font-family: M; src: url(file://${dir}mono-400.ttf); font-weight: 400 }
@font-face { font-family: M; src: url(file://${dir}mono-700.ttf); font-weight: 700 }
* { box-sizing: border-box } html, body { margin: 0; width: ${w}px; height: ${h}px; background: ${bg}; color: #f2f0eb; overflow: hidden }
pre { margin: 0; font: 400 15px/1.5 M; white-space: pre }
.c { color: #07e1fe } .w { color: #f2f0eb } .m { color: #8b98a5 } .d { color: #3e4b57 } .f { color: #26313b } .r { color: #ff5d73 } .b { font-weight: 700 }
</style></head><body>${html}</body></html>`
  const tmp = `/tmp/compacks-page-${process.pid}.html`
  writeFileSync(tmp, doc)
  const pw = process.env.PLAYWRIGHT_BROWSERS_PATH
  const shell = readdirSync(pw).filter((d) => d.startsWith('chromium_headless_shell') && !d.includes('damaged')).sort().pop()
  const bin = join(pw, shell, readdirSync(join(pw, shell)).find((d) => d.startsWith('chrome-')), 'chrome-headless-shell')
  try {
    execFileSync(bin, ['--no-sandbox', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=2', `--window-size=${w},${h}`, `--screenshot=${out}`, `file://${tmp}`], { stdio: 'ignore', timeout: 40000 })
  } finally {
    unlinkSync(tmp)
  }
  console.log('wrote', out.replace(/.*\/assets\//, 'assets/'))
}
