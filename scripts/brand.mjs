// Builds every image in assets/ (except CLI screenshots, see termshot.mjs and shots.sh).
// Run: cd scripts && npm install && node brand.mjs
import { C, check, cross, markGlyphs, measure, png, save, svg, text, tile } from './lib.mjs'
import { readFileSync } from 'node:fs'

const spacieMark = readFileSync(new URL('../assets/brand/spacie-mark.svg', import.meta.url), 'utf8').replace(/^<svg[^>]*>/, '').replace(/<\/svg>\s*$/, '')
const spacie = (x, y, size) => `<g transform="translate(${x} ${y}) scale(${size / 1385})">${spacieMark}</g>`
const dots = (id, gap = 22, color = C.faint) => `<pattern id="${id}" width="${gap}" height="${gap}" patternUnits="userSpaceOnUse"><rect x="0" y="0" width="2" height="2" rx="1" fill="${color}"/></pattern>`
const glow = (id, cx, cy, r, o = 0.16) => `<radialGradient id="${id}" cx="${cx}" cy="${cy}" r="${r}"><stop offset="0" stop-color="${C.cyan}" stop-opacity="${o}"/><stop offset="1" stop-color="${C.cyan}" stop-opacity="0"/></radialGradient>`
const box = (x, y, w, h, { fill = C.panel, stroke = C.line, r = 14, sw = 1.5 } = {}) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}"/>`
const arrow = (x1, y1, x2, y2, color = C.cyan) => {
  const a = Math.atan2(y2 - y1, x2 - x1), h = 9
  const p = (d) => `${x2 - h * Math.cos(a + d)},${y2 - h * Math.sin(a + d)}`
  return `<path d="M${x1} ${y1} L${x2} ${y2}" stroke="${color}" stroke-width="2" fill="none"/><path d="M${x2} ${y2} L${p(0.45)} L${p(-0.45)} Z" fill="${color}"/>`
}
const chip = (s, x, y, { f = 'mono-400', size = 14, fill = C.text, bg = C.panel2, stroke = C.line2, pad = 12, h = 30 } = {}) => {
  const w = measure(s, f, size) + pad * 2
  return { w, svg: `${box(x, y, w, h, { fill: bg, stroke, r: h / 2, sw: 1 })}${text(s, x + pad, y + h / 2 + size * 0.36, { f, size, fill })}` }
}
const chips = (list, x, y, gap = 10, opts) => {
  let cx = x
  return list.map((s) => { const c = chip(s, cx, y, opts); cx += c.w + gap; return c.svg }).join('')
}

// ── Mark ──────────────────────────────────────────────────────────────────────────────────────────
const markPath = save('brand/compacks-mark.svg', svg(128, 128, tile()))
png(markPath, markPath.replace('.svg', '.png'), 512, 512)
save('brand/compacks-mark-mono.svg', svg(110, 110, markGlyphs()))

// ── Hero / social preview (1280x640) ──────────────────────────────────────────────────────────────
const hero = svg(1280, 640, `
<defs>${dots('d')}${glow('g', 0.27, 0.5, 0.45, 0.2)}<linearGradient id="fade" x1="0" x2="1"><stop offset="0" stop-color="${C.bg}" stop-opacity="0"/><stop offset="0.7" stop-color="${C.bg}" stop-opacity="1"/></linearGradient></defs>
<rect width="1280" height="640" fill="${C.bg}"/>
<rect width="1280" height="640" fill="url(#d)"/>
<rect width="1280" height="640" fill="url(#fade)"/>
<rect width="1280" height="640" fill="url(#g)"/>
<g transform="translate(140 175) scale(2.3)">${tile()}</g>
${text('Compacks', 500, 300, { f: 'unbounded-800', size: 86, spacing: -1 })}
${text('Compaction that keeps what matters.', 504, 352, { f: 'geist-400', size: 30, fill: C.muted })}
${text('compact packs  ·  any harness  ·  client or server', 504, 400, { f: 'mono-400', size: 19, fill: C.cyan })}
${chips(['Claude Code', 'Codex', 'Gemini CLI', 'OpenCode', 'Cursor', 'any MCP client'], 504, 438, 8, { size: 13, fill: C.muted, h: 28, pad: 11 })}
${spacie(1084, 556, 30)}
${text('spacie.net', 1122, 578, { f: 'mono-400', size: 19 })}`, 'Compacks: compaction that keeps what matters. By Spacie.')
const heroPath = save('hero.svg', hero)
png(heroPath, heroPath.replace('hero.svg', 'social.png'), 1280, 640)

// ── Problem: what one compaction loses (the demo session) ────────────────────────────────────────
const lost = ['Use pnpm, never npm', 'Never edit migrations/0001_init.sql', 'Keep the public API backwards compatible', "Don't log full card data, ever", 'Store event ids for 24h', 'Dead end: redis-mock lacks SET NX PX', 'Running: codex load-test · 7c1e2a90', "Open: src/idempotency.ts:12 'ttl' unused"]
const problem = svg(1280, 600, `
<defs>${dots('d', 24)}</defs>
<rect width="1280" height="600" fill="${C.bg}"/><rect width="1280" height="600" fill="url(#d)" opacity="0.6"/>
${text('One compaction later', 64, 78, { f: 'unbounded-700', size: 34 })}
${text('Same session, two summaries. The facts an agent needs to keep working, kept or lost.', 64, 114, { f: 'geist-400', size: 19, fill: C.muted })}
${box(64, 150, 560, 400)}
${text('THE HARNESS SUMMARY', 92, 190, { f: 'mono-700', size: 13, fill: C.muted, spacing: 1.5 })}
${text('2 of 15 facts', 596, 190, { f: 'mono-700', size: 13, fill: C.red, anchor: 'end' })}
${['“We added Stripe webhooks to the billing service.', 'Created webhooks.ts and updated server.ts to verify', 'signatures. Tests pass. Next: idempotency.”'].map((l, i) => text(l, 92, 232 + i * 26, { f: 'geist-400', size: 17, fill: C.text })).join('')}
${lost.map((l, i) => `${cross(92, 340 + i * 25)}${text(l, 118, 340 + i * 25, { f: 'mono-400', size: 15, fill: C.dim })}<path d="M118 ${335 + i * 25} H${118 + measure(l, 'mono-400', 15)}" stroke="${C.red}" stroke-opacity="0.55" stroke-width="1.5"/>`).join('')}
${box(656, 150, 560, 400, { stroke: C.cyan3 })}
${text('THE COMPACKS PACK', 684, 190, { f: 'mono-700', size: 13, fill: C.cyan, spacing: 1.5 })}
${text('15 of 15 facts', 1188, 190, { f: 'mono-700', size: 13, fill: C.cyan, anchor: 'end' })}
${[['Rules the user set', 'verbatim, never cut'], ['Goal', 'their first words'], ['Decisions · Dead ends', 'with the reasons'], ['Delegated work', 'who, what, id, folder, status'], ['Plan', 'the live todo list'], ['Files', 'every path changed'], ['Open errors', 'verbatim, fixed or not'], ['Exact ids', 'SHAs, branches, URLs']].map(([h, d], i) => `${check(684, 236 + i * 38)}${text(h, 710, 236 + i * 38, { f: 'geist-600', size: 17 })}${text(d, 1188, 236 + i * 38, { f: 'geist-400', size: 15, fill: C.muted, anchor: 'end' })}`).join('')}
`, 'One compaction later: the harness summary kept 2 of 15 facts, the Compacks pack kept all 15.')
save('diagrams/problem.svg', problem)

// ── Architecture ──────────────────────────────────────────────────────────────────────────────────
const stage = (x, y, w, title, sub, accent = false) => `${box(x, y, w, 92, { fill: accent ? '#06202a' : C.panel2, stroke: accent ? C.cyan3 : C.line2, r: 12 })}${text(title, x + w / 2, y + 40, { f: 'geist-600', size: 18, anchor: 'middle', fill: accent ? C.cyan : C.text })}${sub.map((s, i) => text(s, x + w / 2, y + 62 + i * 17, { f: 'geist-400', size: 13, anchor: 'middle', fill: C.muted })).join('')}`
const src = ['Claude Code .jsonl', 'Codex rollout', 'DevDash ACP', 'message arrays', 'stdin · HTTP']
const out = [['Hooks', 'restore after each compaction'], ['MCP', 'pack · pin · search · handoff'], ['CLI', 'pack · verify · diff · distill'], ['HTTP', 'POST /v1/pack, any language'], ['Library', 'Rust crate']]
const arch = svg(1280, 640, `
<defs>${dots('d', 24)}</defs>
<rect width="1280" height="640" fill="${C.bg}"/><rect width="1280" height="640" fill="url(#d)" opacity="0.6"/>
${text('How it works', 64, 76, { f: 'unbounded-700', size: 32 })}
${text('Facts are extracted, never summarized. A model is optional, and checked when used.', 64, 110, { f: 'geist-400', size: 19, fill: C.muted })}
${text('TRANSCRIPTS', 64, 168, { f: 'mono-700', size: 12, fill: C.muted, spacing: 1.5 })}
${src.map((s, i) => chip(s, 64, 186 + i * 52, { size: 13, h: 34, fill: C.text }).svg).join('')}
${box(330, 150, 640, 420, { fill: C.panel, stroke: C.line2, r: 18 })}
<g transform="translate(354 170) scale(0.28)">${markGlyphs()}</g>
${text('compacks', 392, 190, { f: 'mono-700', size: 16 })}
${text('one native binary · ~1 MB · no runtime, no database, no daemon', 946, 190, { f: 'geist-400', size: 13, fill: C.muted, anchor: 'end' })}
${stage(354, 222, 186, 'Read', ['adapters per harness', 'streamed, line by line'])}
${stage(560, 222, 186, 'Extract', ['deterministic, no model', 'every item has ‹n› refs'], true)}
${stage(766, 222, 180, 'Distill', ['optional, any model', 'anchored delta only'])}
${arrow(540, 268, 558, 268)}${arrow(746, 268, 764, 268)}
${stage(354, 340, 186, 'Verify', ['what a summary lost', 'invented paths rejected'], true)}
${stage(560, 340, 186, 'Render', ['token budget, rules', 'never cut, cache-stable'])}
${stage(766, 340, 180, 'Store', ['packs · checkpoints', 'project + session pins'])}
${arrow(856, 314, 856, 338)}${arrow(764, 386, 748, 386)}${arrow(558, 386, 542, 386)}
${box(354, 456, 592, 90, { fill: C.panel2, stroke: C.line2, r: 12 })}
${text('Recall', 378, 492, { f: 'geist-600', size: 18 })}
${text('The full transcript stays searchable. Anything the pack points at (‹n›)', 378, 516, { f: 'geist-400', size: 14, fill: C.muted })}
${text('expands back to the exact original text: nothing is ever truly gone.', 378, 535, { f: 'geist-400', size: 14, fill: C.muted })}
${arrow(262, 360, 326, 360)}${arrow(974, 360, 1026, 360)}
${text('INTO EVERY HARNESS', 1030, 168, { f: 'mono-700', size: 12, fill: C.muted, spacing: 1.5 })}
${out.map(([h, d], i) => `${box(1030, 186 + i * 76, 196, 64, { fill: C.panel2, stroke: i === 0 ? C.cyan3 : C.line2, r: 12 })}${text(h, 1048, 213 + i * 76, { f: 'geist-600', size: 16, fill: i === 0 ? C.cyan : C.text })}${text(d, 1048, 234 + i * 76, { f: 'geist-400', size: 12, fill: C.muted })}`).join('')}
`, 'Compacks architecture')
save('diagrams/architecture.svg', arch)

// ── Delegation ────────────────────────────────────────────────────────────────────────────────────
const deleg = svg(1280, 520, `
<defs>${dots('d', 24)}</defs>
<rect width="1280" height="520" fill="${C.bg}"/><rect width="1280" height="520" fill="url(#d)" opacity="0.6"/>
${text('Built for delegation', 64, 76, { f: 'unbounded-700', size: 32 })}
${text('Rules travel with the work. Delegated tasks survive the parent’s compactions.', 64, 110, { f: 'geist-400', size: 19, fill: C.muted })}
${box(64, 160, 330, 300)}
${text('PARENT SESSION', 88, 196, { f: 'mono-700', size: 12, fill: C.muted, spacing: 1.5 })}
${text('Claude Code · Codex · DevDash · t3code', 88, 222, { f: 'geist-400', size: 14, fill: C.muted })}
${['Rules the user set', 'Decisions · dead ends', 'Files · errors · ids'].map((s, i) => chip(s, 88, 248 + i * 44, { f: 'geist-400', size: 14, h: 32 }).svg).join('')}
${chip('codex · 7c1e2a90 · running', 88, 392, { f: 'mono-400', size: 13, h: 32, stroke: C.cyan3, fill: C.cyan }).svg}
${box(470, 210, 340, 200, { fill: '#06202a', stroke: C.cyan3 })}
${text('HANDOFF BRIEF', 494, 246, { f: 'mono-700', size: 12, fill: C.cyan, spacing: 1.5 })}
${['every rule, verbatim', 'decisions and dead ends', 'files and errors related to the task', 'automatic on SubagentStart,', 'or compacks_handoff for any agent'].map((s, i) => text(s, 494, 280 + i * 24, { f: 'geist-400', size: 15, fill: i > 2 ? C.muted : C.text })).join('')}
${arrow(398, 310, 466, 310)}${arrow(814, 310, 882, 310)}
${box(886, 160, 330, 300)}
${text('CHILD AGENT', 910, 196, { f: 'mono-700', size: 12, fill: C.muted, spacing: 1.5 })}
${text('any harness, any model', 910, 222, { f: 'geist-400', size: 14, fill: C.muted })}
${['starts knowing the rules', 'won’t retry the dead ends', 'reports back: id, folder, status'].map((s, i) => `${check(910, 270 + i * 40)}${text(s, 934, 270 + i * 40, { f: 'geist-400', size: 16 })}`).join('')}
<path d="M1050 464 C1050 500, 230 500, 230 464" stroke="${C.dim}" stroke-width="2" fill="none" stroke-dasharray="5 6"/>
${text('the parent’s pack tracks the task through every compaction until it is done', 640, 506, { f: 'geist-400', size: 14, fill: C.muted, anchor: 'middle' })}
`, 'Delegation with Compacks')
save('diagrams/delegation.svg', deleg)
