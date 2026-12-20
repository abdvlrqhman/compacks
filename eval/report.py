"""Collects benchmark outputs into eval/results/ (numbers only, no transcript text) and writes
docs/benchmarks.md. Run after bench, methods.py, cuts.py, needles.py (and live.py).
Run: python3 eval/report.py /tmp/compacks-bench /tmp/compacks-needles [/tmp/compacks-live]
"""
import json, os, statistics, sys
from collections import defaultdict

B, N = sys.argv[1], sys.argv[2]
L = sys.argv[3] if len(sys.argv) > 3 else None
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RES = os.path.join(ROOT, "eval", "results")
os.makedirs(RES, exist_ok=True)
pct = lambda a, b: f"{100 * a / b:.0f}%" if b else "–"
pct1 = lambda a, b: f"{100 * a / b:.1f}%" if b else "–"

native = [json.loads(l) for l in open(os.path.join(B, "native.jsonl"))]
methods = json.load(open(os.path.join(B, "methods.json")))
ledger = json.load(open(os.path.join(B, "cuts.json")))  # per-cut scores from cuts.py
needles = json.load(open(os.path.join(N, "results.json")))
live = json.load(open(os.path.join(L, "live.json"))) if L and os.path.exists(os.path.join(L, "live.json")) else None

# 1. Real compactions
F = sum(r["facts"] for r in ledger)
judged = sum(r["kept_semantic"] for r in methods["native"])
real = {k: {"kept": sum(r[k]["kept"] for r in ledger), "median_tokens": statistics.median(r[k]["tokens"] for r in ledger)}
        for k in ("native", "compacks", "compacks_800", "native+compacks_repair")}
real["native_judged"] = {"kept": real["native"]["kept"] + judged}
kinds = defaultdict(lambda: {"native": [0, 0], "compacks": [0, 0]})
for r in native:
    for side in ("native", "compacks"):
        for k, (a, b) in r[side]["by_kind"].items():
            kinds[k][side][0] += a; kinds[k][side][1] += b
cum = {k: sum(r["cumulative"][k] for r in native) for k in ("required", "native_kept", "compacks_kept")}
sessions = len({r["id"].split("-")[0] for r in native})

# 2. Methods on the same windows
agg = defaultdict(lambda: {"facts": 0, "exact": 0, "semantic": 0, "tokens": []})
for r in methods["methods"]:
    a = agg[r["method"]]; a["facts"] += r["facts"]; a["exact"] += r["exact"]; a["semantic"] += r["semantic"]; a["tokens"].append(r["tokens"])
summary = {
    "real": {"compactions": len(native), "sessions": sessions, "facts": F, "results": real, "by_kind": kinds, "cumulative": cum},
    "methods": {"windows": len(methods["windows"]), "model": methods["model"], "results": {m: {**{k: v for k, v in a.items() if k != "tokens"}, "avg_tokens": sum(a["tokens"]) // len(a["tokens"])} for m, a in agg.items()}},
    "needles": needles,
    "live": live,
}
json.dump(summary, open(os.path.join(RES, "summary.json"), "w"), indent=1)
public = [{k: v for k, v in r.items() if "devdash" not in k} for r in ledger]
for name, data in [("real-compactions.jsonl", "".join(json.dumps(r) + "\n" for r in native)), ("windows.json", json.dumps(public, indent=1)), ("methods.json", json.dumps(methods, indent=1))]:
    open(os.path.join(RES, name), "w").write(data)

LABEL = {"compacks": "**Compacks** (no model)", "goose": "Goose prompt", "claude-9": "Claude Code–style 9-section prompt", "compacks-prompt": "Compacks drop-in prompt (`compacks prompt`)",
         "aider": "Aider prompt", "codex": "Codex CLI prompt", "gemini": "Gemini CLI prompt"}
mrows = sorted(summary["methods"]["results"].items(), key=lambda kv: -kv[1]["semantic"] / kv[1]["facts"])
r = real
md = f"""# Benchmarks

Every number here comes from scripts in [`eval/`](../eval) and can be re-run on your own sessions. Raw results (numbers only, no
transcript text) are in [`eval/results/`](../eval/results).

**What "a fact" is.** The working state an agent needs after its context is compacted, and that a tool can check:
the rules the user set (their own sentences), the session goal, every file changed, open errors, running delegated work,
the live plan, pinned decisions. A fact is *kept* when its text (or a changed file's name) appears in what the agent
gets back. Exact matching is strict on summaries that paraphrase, so the native summaries were also scored by an
independent model judge that counts a paraphrase as kept.

## 1. Real compactions: {len(native)} Claude Code compactions from {sessions} real sessions

The sessions this team ran on the server this was built on. For each compaction: the facts created since the previous
compaction, and which of them survived.

| What the agent has after compacting | Facts kept | Median size |
|---|---:|---:|
| Claude Code's own summary (exact) | {pct1(r['native']['kept'], F)} | {r['native']['median_tokens']:.0f} tokens |
| Claude Code's own summary (judged, paraphrase counts) | {pct1(r['native_judged']['kept'], F)} | |
| **Compacks pack** | **{pct1(r['compacks']['kept'], F)}** | **{r['compacks']['median_tokens']:.0f} tokens** |
| **Claude Code summary + Compacks repair** (what the hook injects) | **{pct1(r['native+compacks_repair']['kept'], F)}** | +{r['native+compacks_repair']['median_tokens']:.0f} tokens |
| Compacks squeezed to ~800 tokens | {pct1(r['compacks_800']['kept'], F)} | {r['compacks_800']['median_tokens']:.0f} tokens |

{F} facts in total. By kind (exact):

| Kind | Claude Code summary | Compacks |
|---|---:|---:|
""" + "".join(f"| {k} | {pct(v['native'][0], v['native'][1])} ({v['native'][0]}/{v['native'][1]}) | {pct(v['compacks'][0], v['compacks'][1])} ({v['compacks'][0]}/{v['compacks'][1]}) |\n" for k, v in sorted(kinds.items(), key=lambda kv: -kv[1]['native'][1])) + f"""
**Across a whole session** (everything since it started, through every compaction so far): the native summaries keep
{pct(cum['native_kept'], cum['required'])} of {cum['required']} facts; Compacks keeps {pct(cum['compacks_kept'], cum['required'])}. Each compaction summarizes the previous summary,
so detail fades with every pass; Compacks rebuilds from the full transcript every time.

## 2. Every published compaction prompt, same input, same model

{summary['methods']['windows']} pre-compaction windows from the sessions above (at most two per session, the richest ones, up to 100k characters each),
summarized by each harness's published compaction prompt with the same model ({summary['methods']['model']}), then scored on the facts
in exactly that window.

| Method | Kept (exact) | Kept (judged) | Avg size | Needs a model call |
|---|---:|---:|---:|---|
""" + "".join(f"| {LABEL.get(m, m)} | {pct(v['exact'], v['facts'])} | {pct(v['semantic'], v['facts'])} | {v['avg_tokens']} | {'no' if m == 'compacks' else 'yes'} |\n" for m, v in mrows) + f"""
Prompts are in [`eval/prompts/`](../eval/prompts): Codex and Aider verbatim from their repositories; Goose's schema and
rules as published; Gemini CLI's published structure and security rule; the Claude Code–style prompt is the
community reconstruction (Claude Code is closed source). Small windows flatter the prompt methods: real harnesses
summarize 100k–200k tokens at once, where model recall drops further.

## 3. Planted facts: ground truth fixed before any method ran

45 synthetic sessions, each a long run of reads, commands and chatter with facts buried in it: rules arrive in
the middle of the session, inside ordinary messages, followed by many more messages. Rule phrasings come in three
disjoint sets: `dev` (used while improving the extractor), `holdout` and `holdout2` (written before the improvement and
never used to tune it).

| Kind | Facts | Kept by Compacks |
|---|---:|---:|
""" + "".join(f"| {k} | {v['total']} | {pct(v['compacks'], v['total'])} |\n" for k, v in needles.items()) + """
Before the improvement, buried rules in the untouched `holdout2` set were kept 22% of the time; the fix that took it
to 100% was structural (every substantive user message is kept verbatim, and rule detection is wider), not
phrase-by-phrase.
"""
if live:
    md += ("\n## 4. Live integration: real harness sessions, with and without Compacks\n\n"
           "The same scripted task in a throwaway repo (rules set along the way), a compaction request, then a memory quiz: the rules, the files, "
           "the test command (8 fixed needles). This checks that Compacks works inside each harness and breaks nothing. The sessions are short, so "
           "the harness alone also answers correctly; the retention evidence is sections 1 to 3.\n\n"
           "| Harness | Compaction happened | Native | With Compacks | Compacks wired through |\n|---|---|---:|---:|---|\n")
    by = defaultdict(dict)
    for x in live:
        by[x["harness"]][x["variant"]] = x
    how = {"claude": "lifecycle hooks + MCP", "codex": "MCP + AGENTS.md", "opencode": "MCP + instructions"}
    for h, v in by.items():
        n, c = v.get("native", {}), v.get("compacks", {})
        happened = "yes" if n.get("compacted") or c.get("compacted") else "no (not scriptable in its non-interactive mode)"
        md += f"| {h} | {happened} | {n.get('kept', '–')}/{n.get('of', 8)} | {c.get('kept', '–')}/{c.get('of', 8)} | {how.get(h, '')} |\n"
# Other machines: `compacks report --json` output saved as eval/results/machine-*.json (numbers only).
import glob as _glob
machines = [json.load(open(f)) for f in sorted(_glob.glob(os.path.join(RES, "machine-*.json")))]
if machines:
    md += ("\n## 5. Every machine: `compacks report`\n\n`compacks report` scores every compaction in a machine's own history, "
           "with exact matching; only its totals were shared. The server row is the compactions of section 1 plus one newer one, "
           "re-scored by the current version.\n\n")
    md += "| Machine | Compacks version | Compactions | Facts | Harness summary | Compacks pack | Summary + repair | Files kept by the pack |\n|---|---|---:|---:|---:|---:|---:|---:|\n"
    for m in machines:
        F, fk = m["facts"], m["by_kind"].get("file", [0, 0, 0])
        md += f"| {m['machine']} | {m['version']} | {m['compactions']} | {F} | {pct(m['native']['kept'], F)} | {pct(m['pack']['kept'], F)} | {pct(m['summary_plus_repair']['kept'], F)} | {pct(fk[1], fk[2])} |\n"
    T = {k: sum(m[k]["kept"] for m in machines) for k in ("native", "pack", "summary_plus_repair")}
    TF, TC = sum(m["facts"] for m in machines), sum(m["compactions"] for m in machines)
    tf = [sum(m["by_kind"].get("file", [0, 0, 0])[i] for m in machines) for i in (1, 2)]
    md += f"| **All machines** | | **{TC}** | **{TF}** | **{pct(T['native'], TF)}** | **{pct(T['pack'], TF)}** | **{pct(T['summary_plus_repair'], TF)}** | **{pct(*tf)}** |\n"
    md += ("\nThe Windows machines' sessions change many more files per compaction (about 38 on the PC), so files are where packs "
           "still lose facts. On 0.2.4, which listed one file per line, the PC's pack kept 79% (files 70%) and summary + "
           "repair 88%; 0.2.5 groups files by folder, which took files to 81% in fewer tokens. Rules, errors, goals and "
           "delegations are at 100% on every machine; the plan (tasks) is at 91% on the laptop. Codex sessions on these "
           "machines are not counted: recent Codex versions record a compaction with an empty summary (the history is "
           "trimmed instead), so there is no summary text to score.\n")

# Changed decisions: eval/changes.py results saved as eval/results/changes.json (numbers only).
ch_path = os.path.join(RES, "changes.json")
if os.path.exists(ch_path):
    C = json.load(open(ch_path))
    h2, h1, before = C["holdout2_first_run"], C["holdout_first_run"], C["before"]
    t = h2["totals"]
    md += ("\n## 6. Changed decisions: does the agent get the latest?\n\n"
           "One change per synthetic session, in seven families (a value, the same subject, naming what it replaces, a reversal, "
           "more detail, one word said as a change, Arabic). The old statement is either pinned before the session (the cross-session "
           "case) or said earlier in it; later the user changes it, behind a lead-in like \"btw\" or \"Small correction:\". Look-alike "
           "rules that are really separate, and questions, are the controls. Scored on the pack, and for pins on what is stored after "
           "the Stop hook and the next turn's pack. *Correct* means the new value is there and the old one appears only as history.\n\n"
           "| Phrasings | Changes | Correct in the pack | Correct in the stored pin | Separate rules dropped | False \"may be outdated\" flags |\n"
           "|---|---:|---:|---:|---:|---:|\n")
    row = lambda name, t: (f"| {name} | {t['changes']} | {pct(t['correct_pack'], t['changes'])} | "
                           f"{pct(t.get('correct_stored', 0), t.get('stored', 0)) if t.get('stored') else '–'} | "
                           f"{t.get('controls_dropped', '–')} of {t.get('controls', '–')} | {t.get('controls_flagged', '–')} of {t.get('controls', '–')} |\n")
    md += row("**Unseen set** (written after the fixes, run once)", t)
    md += f"| Second set, first run (before its misses were fixed) | {h1['totals']['changes']} | {pct(h1['totals']['correct_pack'], h1['totals']['changes'])} | | | |\n"
    md += row("Compacks 0.2.9 (before this feature), unseen set", before["totals"])
    md += ("\nThe second set's first run found two gaps: lead-ins without a colon (\"btw …\", \"Change of plan, …\") and multi-word values "
           "(\"Netlify\" → \"Cloudflare Pages\"). Both were fixed, then a third set was written and run once. On the 150 largest real "
           "sessions on this server, the two rule replacements it made were right and every flag pointed at a real later change; the "
           "wrong replacements earlier versions of the rules made there are now tests.\n")

# Phrasings: eval/phrasings.py results saved as eval/results/phrasings.json (numbers only).
ph_path = os.path.join(RES, "phrasings.json")
if os.path.exists(ph_path):
    P = json.load(open(ph_path))
    u, b = P["unseen"]["this_release"], P["unseen"]["0.4.1"]
    md += ("\n## 7. Wording: decisions, dead ends and rules however they are phrased\n\n"
           "One sentence per long session, said by the agent (decisions, dead ends) or the user (rules), five sessions per phrasing; "
           "negatives (questions, hedges, hypotheticals, other people's experience) must stay out of the labeled sections. "
           "On a set written after the others were passing, whose misses were not tuned on:\n\n"
           "| | In its section | Anywhere in the pack | 0.4.1, in the pack |\n|---|---:|---:|---:|\n")
    for k, name in (("decision", "Decisions"), ("dead_end", "Dead ends"), ("rule", "Rules")):
        md += f"| {name} | {u[k]['section']}/{u[k]['of']} | {u[k]['pack']}/{u[k]['of']} | {b[k]['pack']}/{b[k]['of']} |\n"
    md += f"| Negatives kept out of the labeled sections | {u['negative']['kept_out']}/{u['negative']['of']} | | {b['negative']['kept_out']}/{b['negative']['of']} |\n"
    r = P["real_sessions"]
    md += ("\nLabeling by rules still misses wording it hasn't seen, so the agent's report at the end of each turn is now kept word for "
           "word (its asserted sentences, the last four turns), as the user's messages already were: whatever it chose or gave up on "
           "reaches the next context in its own words. A sentence counts as a decision, dead end or rule only when it asserts something: "
           "questions, hedges, hypotheticals and other people's stories never do. Dead ends need two signals together (it failed, and it "
           f"was dropped or tried), in English and in Arabic by root. Cost, on this server's real compactions: the repair grows from a median "
           f"{r['0.4.1']['repair_median_tokens']} to {r['this_release']['repair_median_tokens']} tokens, and the 4000-token pack keeps "
           f"{r['this_release']['files_kept']} changed files instead of {r['0.4.1']['files_kept']}, because changed files now show their full "
           "path (an agent searching the pack for a path finds it).\n")

# 0.6: wording mid-session, changed-decision styles, secrets.
if os.path.exists(ph_path) and "v0.6" in json.load(open(ph_path)):
    V = json.load(open(ph_path))["v0.6"]
    h4, h5, h7, b = V["h4_first_run"], V["h5_first_run"], V["h7_first_run_final_rules"], V["h3_baseline_0.5.0"]
    md += ("\n## 8. Wording, harder: statements in the middle of a session\n\n"
           "Section 7 put each statement in the agent's last message, where the verbatim turn reports keep it anyway. Here it sits "
           "mid-turn, with more agent messages and five more turns after it, so it only survives if it is recognized; some dead ends "
           "are split across three messages (approach, failure, giving up). Each set was run once before the fixes it led to; "
           "those first runs are the numbers to quote.\n\n"
           "| Set (first run) | Dead ends | Decisions | Rules | Negatives kept out |\n|---|---:|---:|---:|---:|\n"
           f"| h4, this release | {h4['dead_end']} | {h4['decision']} | {h4['rule']} | {h4['negatives_kept_out']} |\n"
           f"| h4, 0.5.0 | {h4['0.5.0']['dead_end']} | {h4['0.5.0']['decision']} | {h4['0.5.0']['rule']} | {h4['0.5.0']['negatives_kept_out']} |\n"
           f"| h5, this release | {h5['dead_end']} | | | {h5['negatives_kept_out']} |\n"
           f"| h7, final rules | {h7['dead_end']} | | | {h7['negatives_kept_out']} |\n"
           f"| h7, 0.5.0 | {h7['0.5.0']['dead_end']} | | | {h7['0.5.0']['negatives_kept_out']} |\n"
           f"\nOn h3 (written first, then developed against) 0.5.0 scored {b['dead_end']} dead ends and {b['decision']} decisions; "
           "this release scores 50/50 and 35/40 there, but that set is no longer unseen. **Known gap, stated plainly:** dead-end "
           "recall on wording never seen is about 70% on the last set, short of 80%. What remains is vocabulary: an outcome said "
           "in words no family holds (\"blurry\", \"غلط\", \"dropped connections\") in the middle message of a split dead end. "
           "False positives on the negatives (code comments, other companies' choices, questions, hypotheticals, quoted docs) are "
           "0 of 30 on that set. On this server's 150 largest real sessions the number of dead ends found stays close to 0.5.0's "
           f"({V['real_sessions']['0.5.0']['dead_end']} → {V['real_sessions']['0.6']['dead_end']}): looser joins were tried and "
           "dropped because, on real agent prose, they mostly glued status lines together.\n")
    C = json.load(open(ch_path)).get("h6_0.6")
    if C:
        md += (f"\nChanged-decision styles reported at 0 (deploy target, Arabic override, pin update, reversals, a version bump): "
               f"{C['baseline_0.5.0']} on 0.5.0, {C['after']}. Controls: {C['controls']}.\n")
    I = json.load(open(ph_path)).get("independent_v0.6.0")
    if I:
        md += ("\n**Independent check of 0.6.0** (another judge, all-new templates, every fact under 30 later turns): dead ends "
               f"present {I['dead_ends_present_labeled'].split(', ')[0]}, labeled {I['dead_ends_present_labeled'].split(', ')[1]}; "
               f"fresh Arabic labeled: {I['fresh_arabic_labeled']}; changed decisions, old one marked or gone: "
               f"{I['changed_old_marked_or_gone']}; false positives {I['negatives_fp']}; no regression ({I['regression']}). "
               "Their conclusion, which this page agrees with: what reaches the agent is carried by the verbatim user messages and "
               "turn reports; labeling by rules recognizes what it was built on and stays phrase-shaped on new wording. Compacks "
               "treats labels as best effort; for labels that follow meaning, `compacks distill` (with `COMPACKS_LLM`) adds a "
               "model's reading as a checked delta.\n")
se_path = os.path.join(RES, "secrets.json")
if os.path.exists(se_path):
    S = json.load(open(se_path))
    md += ("\n## 9. Secrets\n\n"
           "Redaction is structural now: a provider prefix plus an opaque body (`pypi-…`, `SG.….…`, `dop_v1_…`, any `word_…`), "
           "a long token mixing digits, capitals and lowercase, and any value named as a secret (key, token, password, مفتاح, "
           "توكن, كلمة سر), with paths, file names, URLs, UUIDs, SHAs and versions kept whole. "
           f"Leaks: **{S['leaks']}** test secrets across 42 formats (including 28 invented providers); false redactions on "
           f"identifiers: {S['false_redactions_on_identifiers']}. Surfaces: {S['surfaces']}. On real sessions: {S['real_sessions']}. "
           f"Independent check of 0.6.0: {S.get('independent_v0.6.0', '')}. Fixed since: {S.get('0.6.1', '')}; {S.get('0.6.2', '')}.\n")

md += """
## What was not compared, and why

- **claude-mem**: its database on this server held only manual imports; the two real sessions in it had no observations,
  so there was nothing fair to score. It stores model-written observations and injects a short index at session start.
- **Mem0, Letta, Zep/Graphiti, Cognee**: cross-session memory stores behind hosted APIs or servers (keys, Python
  services, graph databases). They answer "what do I know about X" at query time; they do not repair a compaction.
  Compacks covers cross-session recall with project pins, `search --all` and the last-session brief, with no service.
- **Codex native compaction**: all 10 Codex compactions on this server are remote and encrypted; the summary cannot be
  read by anyone, so it cannot be scored (that opacity is itself the finding).
- **OpenCode / Antigravity native compaction**: no compactions in their histories on this server yet.

## Re-run it

On your own machine, `compacks report` runs section 1 over every compaction in your history (numbers only).

```sh
cargo build --release --examples
./target/release/examples/bench /tmp/compacks-bench ~/.claude/projects/*/*.jsonl   # needs sessions that compacted
python3 eval/methods.py /tmp/compacks-bench --windows 10 --model sonnet            # calls `claude -p`
python3 eval/cuts.py /tmp/compacks-bench
python3 eval/needles.py /tmp/compacks-needles --sessions 45
python3 eval/live.py /tmp/compacks-live --harness claude,codex,opencode
python3 eval/changes.py /tmp/compacks-changes --set holdout2 --sessions 76        # changed decisions
python3 eval/phrasings.py --set fresh2                                             # wording
python3 eval/report.py /tmp/compacks-bench /tmp/compacks-needles /tmp/compacks-live
```
"""
open(os.path.join(ROOT, "docs", "benchmarks.md"), "w").write(md)
print("wrote docs/benchmarks.md and eval/results/")
