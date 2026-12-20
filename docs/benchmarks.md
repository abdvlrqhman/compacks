# Benchmarks

Every number here comes from scripts in [`eval/`](../eval) and can be re-run on your own sessions. Raw results (numbers only, no
transcript text) are in [`eval/results/`](../eval/results).

**What "a fact" is.** The working state an agent needs after its context is compacted, and that a tool can check:
the rules the user set (their own sentences), the session goal, every file changed, open errors, running delegated work,
the live plan, pinned decisions. A fact is *kept* when its text (or a changed file's name) appears in what the agent
gets back. Exact matching is strict on summaries that paraphrase, so the native summaries were also scored by an
independent model judge that counts a paraphrase as kept.

## 1. Real compactions: 45 Claude Code compactions from 13 real sessions

The sessions this team ran on the server this was built on. For each compaction: the facts created since the previous
compaction, and which of them survived.

| What the agent has after compacting | Facts kept | Median size |
|---|---:|---:|
| Claude Code's own summary (exact) | 54.9% | 4838 tokens |
| Claude Code's own summary (judged, paraphrase counts) | 81.3% | |
| **Compacks pack** | **96.9%** | **3625 tokens** |
| **Claude Code summary + Compacks repair** (what the hook injects) | **100.0%** | +2015 tokens |
| Compacks squeezed to ~800 tokens | 64.3% | 1065 tokens |

925 facts in total. By kind (exact):

| Kind | Claude Code summary | Compacks |
|---|---:|---:|
| constraint | 43% (211/493) | 100% (493/493) |
| file | 83% (291/349) | 92% (320/349) |
| error | 3% (2/61) | 100% (61/61) |
| goal | 31% (4/13) | 100% (13/13) |
| delegation | 0% (0/4) | 100% (4/4) |
| decision | 0% (0/2) | 100% (2/2) |
| note | 0% (0/2) | 100% (2/2) |
| task | 0% (0/1) | 100% (1/1) |

**Across a whole session** (everything since it started, through every compaction so far): the native summaries keep
22% of 3170 facts; Compacks keeps 90%. Each compaction summarizes the previous summary,
so detail fades with every pass; Compacks rebuilds from the full transcript every time.

## 2. Every published compaction prompt, same input, same model

10 pre-compaction windows from the sessions above (at most two per session, the richest ones, up to 100k characters each),
summarized by each harness's published compaction prompt with the same model (sonnet), then scored on the facts
in exactly that window.

| Method | Kept (exact) | Kept (judged) | Avg size | Needs a model call |
|---|---:|---:|---:|---|
| **Compacks** (no model) | 100% | 100% | 1437 | no |
| Goose prompt | 68% | 92% | 2367 | yes |
| Claude Code–style 9-section prompt | 68% | 90% | 1850 | yes |
| Compacks drop-in prompt (`compacks prompt`) | 70% | 90% | 2297 | yes |
| Aider prompt | 51% | 74% | 591 | yes |
| Codex CLI prompt | 34% | 69% | 1258 | yes |
| Gemini CLI prompt | 37% | 57% | 1319 | yes |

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
| dead_end | 45 | 100% |
| decision | 45 | 100% |
| delegation | 45 | 100% |
| error | 45 | 100% |
| file | 90 | 100% |
| id | 45 | 100% |
| rule/dev | 45 | 100% |
| rule/holdout | 45 | 100% |
| rule/holdout2 | 45 | 100% |
| task | 90 | 100% |

Before the improvement, buried rules in the untouched `holdout2` set were kept 22% of the time; the fix that took it
to 100% was structural (every substantive user message is kept verbatim, and rule detection is wider), not
phrase-by-phrase.

## 4. Live integration: real harness sessions, with and without Compacks

The same scripted task in a throwaway repo (rules set along the way), a compaction request, then a memory quiz: the rules, the files, the test command (8 fixed needles). This checks that Compacks works inside each harness and breaks nothing. The sessions are short, so the harness alone also answers correctly; the retention evidence is sections 1 to 3.

| Harness | Compaction happened | Native | With Compacks | Compacks wired through |
|---|---|---:|---:|---|
| claude | yes | 8/8 | 8/8 | lifecycle hooks + MCP |
| codex | no (not scriptable in its non-interactive mode) | 8/8 | 8/8 | MCP + AGENTS.md |
| opencode | no (not scriptable in its non-interactive mode) | 8/8 | 8/8 | MCP + instructions |

## 5. Every machine: `compacks report`

`compacks report` scores every compaction in a machine's own history, with exact matching; only its totals were shared. The server row is the compactions of section 1 plus one newer one, re-scored by the current version.

| Machine | Compacks version | Compactions | Facts | Harness summary | Compacks pack | Summary + repair | Files kept by the pack |
|---|---|---:|---:|---:|---:|---:|---:|
| the team's dev server (Linux; Claude Code) | 0.2.9 | 46 | 1068 | 53% | 99% | 100% | 97% |
| a Windows laptop (Claude Code history only) | 0.2.8 | 174 | 6347 | 20% | 87% | 94% | 78% |
| a personal Windows PC (Claude Code history only) | 0.2.6 | 32 | 1779 | 12% | 87% | 93% | 81% |
| **All machines** | | **252** | **9194** | **22%** | **88%** | **95%** | **80%** |

The Windows machines' sessions change many more files per compaction (about 38 on the PC), so files are where packs still lose facts. On 0.2.4, which listed one file per line, the PC's pack kept 79% (files 70%) and summary + repair 88%; 0.2.5 groups files by folder, which took files to 81% in fewer tokens. Rules, errors, goals and delegations are at 100% on every machine; the plan (tasks) is at 91% on the laptop. Codex sessions on these machines are not counted: recent Codex versions record a compaction with an empty summary (the history is trimmed instead), so there is no summary text to score.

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

```sh
cargo build --release --examples
./target/release/examples/bench /tmp/compacks-bench ~/.claude/projects/*/*.jsonl   # needs sessions that compacted
python3 eval/methods.py /tmp/compacks-bench --windows 10 --model sonnet            # calls `claude -p`
python3 eval/cuts.py /tmp/compacks-bench
python3 eval/needles.py /tmp/compacks-needles --sessions 45
python3 eval/live.py /tmp/compacks-live --harness claude,codex,opencode
python3 eval/report.py /tmp/compacks-bench /tmp/compacks-needles /tmp/compacks-live
```
