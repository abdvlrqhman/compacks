// The benchmark comparison image, from eval/results/summary.json. Bars are drawn with block characters
// in Geist Mono (Spacie's ASCII look); each method carries its brand mark (Simple Icons, CC0).
// Run: node chart.mjs
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs'
import { esc, page } from './page.mjs'

const S = JSON.parse(readFileSync(new URL('../eval/results/summary.json', import.meta.url)))
// `compacks report` totals from each machine (eval/results/machine-*.json), added up.
const res = new URL('../eval/results/', import.meta.url).pathname
const machines = readdirSync(res).filter((f) => f.startsWith('machine-')).map((f) => JSON.parse(readFileSync(res + f)))
const sum = (f) => machines.reduce((a, m) => a + f(m), 0)
const MF = sum((m) => m.facts), MC = sum((m) => m.compactions)
const CH = JSON.parse(readFileSync(res + 'changes.json')), ch = CH.holdout2_first_run.totals, chb = CH.before.totals
const dir = new URL('./.logos/', import.meta.url).pathname
mkdirSync(dir, { recursive: true })
const icon = (slug) => {
  const f = `${dir}${slug}.svg`
  if (!existsSync(f)) {
    try { execFileSync('curl', ['-fsSL', `https://cdn.jsdelivr.net/npm/simple-icons@13/icons/${slug}.svg`, '-o', f]) } catch { return '' }
  }
  return readFileSync(f, 'utf8').replace('<svg ', '<svg width="20" height="20" fill="#f2f0eb" ')
}
const mark = readFileSync(new URL('../assets/brand/compacks-mark.svg', import.meta.url), 'utf8').replace(/width="128" height="128"/, 'width="22" height="22"')
const badge = (t) => `<span style="display:inline-flex;align-items:center;justify-content:center;width:20px;height:20px;border-radius:5px;background:#16212b;color:#f2f0eb;font:700 11px M">${t}</span>`

const W = 46 // bar width in characters
function bar(frac, cls) {
  const n = Math.round(frac * W)
  return `<span class="${cls}">${'█'.repeat(n)}</span><span class="f">${'░'.repeat(W - n)}</span>`
}
function row(logo, label, frac, note, cls = 'w', bold = false) {
  return `<div class="row"><div class="lab">${logo}<span class="${bold ? 'b ' : ''}${cls === 'c' ? 'c' : 'w'}">${esc(label)}</span></div>
    <pre class="bar">${bar(frac, cls)}</pre><div class="pct ${cls === 'c' ? 'c' : 'w'}">${Math.round(frac * 100)}%</div><div class="note">${esc(note)}</div></div>`
}

const real = S.real, F = real.facts, R = real.results
const m = S.methods.results
const order = ['compacks', 'goose', 'claude-9', 'aider', 'codex', 'gemini']
const meta = {
  compacks: [mark, 'Compacks', 'no model call'],
  goose: [badge('G'), 'Goose', 'published prompt'],
  'claude-9': [icon('claude'), 'Claude Code', 'reconstructed prompt'],
  aider: [badge('A'), 'Aider', 'published prompt'],
  codex: [icon('openai'), 'Codex CLI', 'published prompt'],
  gemini: [icon('googlegemini'), 'Gemini CLI', 'published prompt'],
}

const html = `<style>
.wrap { padding: 54px 64px; }
h1 { margin: 0; font: 800 40px/1.1 U; letter-spacing: -1px; color: #f2f0eb }
.sub { margin: 14px 0 0; font: 400 19px G; color: #8b98a5 }
h2 { margin: 46px 0 6px; font: 700 13px M; letter-spacing: 2px; color: #8b98a5; text-transform: uppercase }
.cap { font: 400 15px G; color: #4f5d6a; margin: 0 0 18px }
.row { display: grid; grid-template-columns: 250px auto 64px 1fr; align-items: center; gap: 16px; height: 38px }
.lab { display: flex; align-items: center; gap: 12px; font: 600 17px G }
.bar { font: 400 15px/1 M; letter-spacing: -0.5px }
.pct { font: 700 18px M; text-align: right }
.note { font: 400 14px G; color: #8b98a5 }
.foot { margin-top: 40px; display: flex; justify-content: space-between; font: 400 14px M; color: #4f5d6a }
</style>
<div class="wrap">
  <h1>What survives a compaction</h1>
  <p class="sub">The rules, files, errors, plan and delegated work an agent needs to keep going, kept or lost.</p>

  <h2>Real sessions, scored by a judge · ${real.compactions} Claude Code compactions · ${F} facts</h2>
  <p class="cap">What the agent has after its context is compacted.</p>
  ${row(mark, 'Claude Code + Compacks', R['native+compacks_repair'].kept / F, `+${Math.round(R['native+compacks_repair'].median_tokens)} tokens repair`, 'c', true)}
  ${row(mark, 'Compacks pack', R.compacks.kept / F, `${Math.round(R.compacks.median_tokens)} tokens, no model`, 'c', true)}
  ${row(icon('claude'), 'Claude Code summary', R.native_judged.kept / F, `${Math.round(R.native.median_tokens)} tokens · judged; ${Math.round(100 * R.native.kept / F)}% word-for-word`, 'm')}

  <h2>Every machine · ${MC} compactions on ${machines.length} machines · ${MF} facts</h2>
  <p class="cap">compacks report on each machine's own history (Linux server, two Windows PCs); word-for-word matching.</p>
  ${row(mark, 'Claude Code + Compacks', sum((m) => m.summary_plus_repair.kept) / MF, 'summary + repair, what the hook injects', 'c', true)}
  ${row(mark, 'Compacks pack', sum((m) => m.pack.kept) / MF, 'no model', 'c', true)}
  ${row(icon('claude'), 'Claude Code summary', sum((m) => m.native.kept) / MF, 'word-for-word', 'm')}

  <h2>Same window, same model · published compaction prompts</h2>
  <p class="cap">${S.methods.windows} pre-compaction windows from those sessions, summarized by each harness's own prompt with ${S.methods.model}; judged, paraphrase counts.</p>
  ${order.filter((k) => m[k]).map((k) => row(meta[k][0], meta[k][1], m[k].semantic / m[k].facts, `${m[k].avg_tokens} tokens · ${meta[k][2]}`, k === 'compacks' ? 'c' : 'm', k === 'compacks')).join('')}

  <h2>When you change a decision · ${ch.changes} changes on unseen phrasings</h2>
  <p class="cap">A pinned or earlier value, later changed by the user ("btw the port is 4000 now"): does the agent get the latest?</p>
  ${row(mark, 'Compacks', ch.correct_pack / ch.changes, `latest shown, old as "was:" · ${ch.controls_dropped} of ${ch.controls} rules lost`, 'c', true)}
  ${row(mark, 'Compacks 0.2.9', chb.correct_pack / chb.changes, 'before this feature: the old value stays current', 'm')}

  <div class="foot"><span>github.com/abdvlrqhman/compacks · eval/ reproduces every number</span><span class="c">spacie.net</span></div>
</div>`
page(html, new URL("../assets/diagrams/benchmark.png", import.meta.url).pathname, 1280, 1170)
