// The README diagrams, drawn as ASCII on a character grid (exact alignment), set in Geist Mono.
// Run: node art.mjs   (writes assets/diagrams/*.png)
import { esc, page } from './page.mjs'

class Grid {
  constructor(w, h) {
    this.w = w; this.h = h
    this.ch = Array.from({ length: h }, () => Array(w).fill(' '))
    this.cl = Array.from({ length: h }, () => Array(w).fill(''))
  }
  put(x, y, s, cls = 'w') {
    ;[...s].forEach((c, i) => { if (x + i < this.w && y < this.h) { this.ch[y][x + i] = c; this.cl[y][x + i] = cls } })
    return this
  }
  box(x, y, w, h, cls = 'd') {
    this.put(x, y, '┌' + '─'.repeat(w - 2) + '┐', cls)
    for (let i = 1; i < h - 1; i++) { this.put(x, y + i, '│', cls); this.put(x + w - 1, y + i, '│', cls) }
    return this.put(x, y + h - 1, '└' + '─'.repeat(w - 2) + '┘', cls)
  }
  hline(x1, x2, y, cls = 'c', head = '▶') {
    for (let x = x1; x < x2; x++) this.put(x, y, '─', cls)
    if (head) this.put(x2, y, head, cls)
    return this
  }
  vline(x, y1, y2, cls = 'c', head = '▼') {
    for (let y = y1; y < y2; y++) this.put(x, y, '│', cls)
    if (head) this.put(x, y2, head, cls)
    return this
  }
  html() {
    return this.ch.map((row, y) => {
      let out = '', cur = null, buf = ''
      const flush = () => { if (buf) out += cur ? `<span class="${cur}">${esc(buf)}</span>` : esc(buf); buf = '' }
      row.forEach((c, x) => { const k = c === ' ' ? cur : this.cl[y][x]; if (k !== cur) { flush(); cur = k } buf += c })
      flush()
      return out
    }).join('\n')
  }
}

function render(g, name, { pad = 44, size = 15, lh = 1.3 } = {}) {
  const cw = size * 0.6, w = Math.ceil(g.w * cw + pad * 2), h = Math.ceil(g.h * size * lh + pad * 2)
  page(`<pre style="padding:${pad}px; font-size:${size}px; line-height:${lh}">${g.html()}</pre>`, new URL(`../assets/diagrams/${name}.png`, import.meta.url).pathname, w, h)
}

// ── How it works ──────────────────────────────────────────────────────────────────────────────────
{
  const g = new Grid(130, 21)
  g.put(0, 0, 'TRANSCRIPTS', 'm').put(30, 0, 'COMPACKS', 'm').put(39, 0, '· one native binary, ~1 MB, no runtime', 'd').put(92, 0, 'INTO EVERY AGENT', 'm')
  const src = [['claude code', '.jsonl'], ['codex', 'rollout'], ['devdash', 'acp'], ['any agent', 'messages'], ['stdin · http', '']]
  src.forEach(([a, b], i) => { g.put(0, 3 + i, a, 'w').put(13, 3 + i, b, 'm'); g.hline(13 + b.length + 1, 24, 3 + i, 'd', null) })
  for (let y = 3; y <= 7; y++) g.put(24, y, y === 3 ? '┐' : y === 7 ? '┘' : y === 5 ? '┼' : '┤', 'd')
  g.hline(25, 29, 5, 'c')
  const stage = (x, y, name, sub, hi) => { g.box(x, y, 14, 4, hi ? 'c' : 'd').put(x + 2, y + 1, name, hi ? 'c b' : 'w b').put(x + 2, y + 2, sub, 'm') }
  stage(30, 3, 'read', 'streamed')
  stage(48, 3, 'extract', 'no model', true)
  stage(66, 3, 'distill', 'optional')
  g.hline(44, 47, 5).hline(62, 65, 5)
  g.vline(55, 7, 9).vline(73, 7, 9)
  stage(48, 10, 'verify', 'linter', true)
  stage(66, 10, 'render', 'budgeted')
  g.put(62, 12, '◀───', 'c')
  g.hline(80, 87, 12, 'c', null)
  for (let y = 3; y <= 12; y++) g.put(87, y, y === 12 ? '┘' : '│', 'c')
  const outs = [['hooks', 'restore after each compaction'], ['mcp', 'pack · pin · search · handoff'], ['cli', 'pack · verify · diff · distill'], ['http', 'POST /v1/pack, any language'], ['lib', 'rust crate']]
  outs.forEach(([a, b], i) => { g.put(87, 3 + i * 2, i === 0 ? '┌' : '├', 'c').put(88, 3 + i * 2, '──▶ ', 'c').put(92, 3 + i * 2, a, 'w b').put(99, 3 + i * 2, b, 'm') })
  g.put(30, 16, 'store ', 'w b').put(36, 16, '  packs, checkpoints, project + session pins, as plain JSON in ~/.compacks', 'm')
  g.put(30, 18, 'recall', 'w b').put(36, 18, '  the full transcript stays searchable; every ‹n› in a pack expands to the', 'm')
  g.put(36, 19, '  exact original text, so nothing compaction removed is ever really gone', 'm')
  render(g, 'architecture')
}

// ── Delegation ────────────────────────────────────────────────────────────────────────────────────
{
  const g = new Grid(112, 15)
  g.put(0, 0, 'PARENT SESSION', 'm').put(40, 0, 'HANDOFF BRIEF', 'm').put(80, 0, 'CHILD AGENT', 'm')
  g.put(0, 1, 'claude code · codex · devdash', 'd').put(40, 1, 'automatic on SubagentStart', 'd').put(80, 1, 'any harness, any model', 'd')
  g.box(0, 3, 32, 9).put(2, 4, 'rules the user set', 'w').put(2, 5, 'decisions · dead ends', 'w').put(2, 6, 'files · errors · ids', 'w')
  g.put(2, 8, 'delegated', 'm').put(12, 8, 'codex', 'c').put(18, 8, '7c1e2a90', 'c').put(2, 9, 'status', 'm').put(12, 9, 'running', 'c')
  g.box(40, 3, 32, 6, 'c').put(42, 4, 'every rule, verbatim', 'w').put(42, 5, 'decisions and dead ends', 'w').put(42, 6, 'files and errors for this', 'w').put(42, 7, 'task only', 'w')
  g.box(80, 3, 32, 6).put(82, 4, '+ starts knowing the rules', 'w').put(82, 5, '+ skips the known dead ends', 'w').put(82, 6, '+ reports id, folder, status', 'w')
  g.hline(32, 39, 5).hline(72, 79, 5)
  g.vline(96, 9, 12, 'd', null).put(96, 12, '┘', 'd').hline(33, 96, 12, 'd', null).put(32, 12, '◀', 'd')
  g.put(40, 13, "the parent's pack tracks the task through every compaction", 'm')
  render(g, 'delegation')
}
