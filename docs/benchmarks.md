# Benchmarks

Every number here comes from scripts in [`eval/`](../eval) and can be re-run on your own sessions. Raw results (numbers only, no
transcript text) are in [`eval/results/`](../eval/results).

**What "a fact" is.** The working state an agent needs after its context is compacted, and that a tool can check:
the rules the user set (their own sentences), the session goal, every file changed, open errors, running delegated work,
the live plan, pinned decisions. A fact is *kept* when its text (or a changed file's name) appears in what the agent
gets back. Exact matching is strict on summaries that paraphrase, so the native summaries were also scored by an
independent model judge that counts a paraphrase as kept.

**The limit of this measure.** The fact list comes from Compacks' own extractor (`examples/bench.rs`), and the pack is scored
against it. So the pack's near-100% shows that what Compacks finds reaches the agent; a fact the extractor never recognizes
is missing from the list, not counted as lost. Sections 3, 6, 7 and 8 use facts fixed before any tool ran.

## 1. Real compactions: 46 Claude Code compactions from 14 real sessions

The sessions this team ran on the server this was built on. For each compaction: the facts created since the previous
compaction, and which of them survived.

| What the agent has after compacting | Facts kept | Median size |
|---|---:|---:|
| Claude Code's own summary (exact) | 53.4% | 4908 tokens |
| Claude Code's own summary (judged, paraphrase counts) | 80.4% | |
| **Compacks pack** | **98.8%** | **3461 tokens** |
| **Claude Code summary + Compacks repair** (what the hook injects) | **100.0%** | +2075 tokens |
| Compacks squeezed to ~800 tokens | 65.6% | 1071 tokens |

1068 facts in total. By kind (exact):

| Kind | Claude Code summary | Compacks |
|---|---:|---:|
| constraint | 40% (240/593) | 100% (593/593) |
| file | 84% (322/384) | 97% (373/384) |
| error | 3% (2/65) | 100% (65/65) |
| goal | 43% (6/14) | 100% (14/14) |
| delegation | 0% (0/4) | 100% (4/4) |
| decision | 0% (0/4) | 100% (4/4) |
| task | 0% (0/2) | 100% (2/2) |
| note | 0% (0/2) | 100% (2/2) |

**Across a whole session** (everything since it started, through every compaction so far): the native summaries keep
23% of 3298 facts; Compacks keeps 93%. Each compaction summarizes the previous summary,
so detail fades with every pass; Compacks rebuilds from the full transcript every time.

## 2. Every published compaction prompt, same input, same model

10 pre-compaction windows from the sessions above (at most two per session, the richest ones, up to 100k characters each),
summarized by each harness's published compaction prompt with the same model (sonnet), then scored on the facts
in exactly that window.

| Method | Kept (exact) | Kept (judged) | Avg size | Needs a model call |
|---|---:|---:|---:|---|
| **Compacks** (no model) | 100% | 99% | 1355 | no |
| Goose prompt | 63% | 91% | 2556 | yes |
| Claude Code–style 9-section prompt | 59% | 86% | 2044 | yes |
| Compacks drop-in prompt (`compacks prompt`) | 59% | 83% | 2212 | yes |
| Aider prompt | 38% | 62% | 618 | yes |
| Codex CLI prompt | 28% | 62% | 1227 | yes |
| Gemini CLI prompt | 31% | 55% | 1178 | yes |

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
| the team's dev server (Linux; Claude Code) | 0.3.0 | 48 | 1078 | 54% | 99% | 100% | 97% |
| a Windows laptop (Claude Code history only) | 0.3.0 | 174 | 6347 | 20% | 87% | 94% | 78% |
| a personal Windows PC (Claude Code history only) | 0.3.0 | 32 | 1779 | 12% | 87% | 93% | 81% |
| **All machines** | | **254** | **9204** | **23%** | **88%** | **95%** | **80%** |

The Windows machines' sessions change many more files per compaction (about 38 on the PC), so files are where packs still lose facts. On 0.2.4, which listed one file per line, the PC's pack kept 79% (files 70%) and summary + repair 88%; 0.2.5 groups files by folder, which took files to 81% in fewer tokens. Rules, errors, goals and delegations are at 100% on every machine; the plan (tasks) is at 91% on the laptop. Codex sessions on these machines are not counted: recent Codex versions record a compaction with an empty summary (the history is trimmed instead), so there is no summary text to score.

## 6. Changed decisions: does the agent get the latest?

One change per synthetic session, in seven families (a value, the same subject, naming what it replaces, a reversal, more detail, one word said as a change, Arabic). The old statement is either pinned before the session (the cross-session case) or said earlier in it; later the user changes it, behind a lead-in like "btw" or "Small correction:". Look-alike rules that are really separate, and questions, are the controls. Scored on the pack, and for pins on what is stored after the Stop hook and the next turn's pack. *Correct* means the new value is there and the old one appears only as history.

| Phrasings | Changes | Correct in the pack | Correct in the stored pin | Separate rules dropped | False "may be outdated" flags |
|---|---:|---:|---:|---:|---:|
| **Unseen set** (written after the fixes, run once) | 56 | 100% | 100% | 0 of 20 | 3 of 20 |
| Second set, first run (before its misses were fixed) | 56 | 75% | | | |
| Compacks 0.2.9 (before this feature), unseen set | 56 | 0% | 0% | 0 of 20 | 0 of 20 |

The second set's first run found two gaps: lead-ins without a colon ("btw …", "Change of plan, …") and multi-word values ("Netlify" → "Cloudflare Pages"). Both were fixed, then a third set was written and run once. On the 150 largest real sessions on this server, the two rule replacements it made were right and every flag pointed at a real later change; the wrong replacements earlier versions of the rules made there are now tests.

## 7. Wording: decisions, dead ends and rules however they are phrased

One sentence per long session, said by the agent (decisions, dead ends) or the user (rules), five sessions per phrasing; negatives (questions, hedges, hypotheticals, other people's experience) must stay out of the labeled sections. On a set written after the others were passing, whose misses were not tuned on:

| | In its section | Anywhere in the pack | 0.4.1, in the pack |
|---|---:|---:|---:|
| Decisions | 5/30 | 30/30 | 5/30 |
| Dead ends | 20/30 | 30/30 | 10/30 |
| Rules | 5/10 | 10/10 | 10/10 |
| Negatives kept out of the labeled sections | 30/30 | | 30/30 |

Labeling by rules still misses wording it hasn't seen, so the agent's report at the end of each turn is now kept word for word (its asserted sentences, the last four turns), as the user's messages already were: whatever it chose or gave up on reaches the next context in its own words. A sentence counts as a decision, dead end or rule only when it asserts something: questions, hedges, hypotheticals and other people's stories never do. Dead ends need two signals together (it failed, and it was dropped or tried), in English and in Arabic by root. Cost, on this server's real compactions: the repair grows from a median 2192 to 2636 tokens, and the 4000-token pack keeps 370/388 changed files instead of 377/388, because changed files now show their full path (an agent searching the pack for a path finds it).

## 8. Wording, harder: statements in the middle of a session

Section 7 put each statement in the agent's last message, where the verbatim turn reports keep it anyway. Here it sits mid-turn, with more agent messages and five more turns after it, so it only survives if it is recognized; some dead ends are split across three messages (approach, failure, giving up). Each set was run once before the fixes it led to; those first runs are the numbers to quote.

| Set (first run) | Dead ends | Decisions | Rules | Negatives kept out |
|---|---:|---:|---:|---:|
| h4, this release | 20/50 | 35/40 | 20/20 | 35/40 |
| h4, 0.5.0 | 20/50 | 25/40 | 20/20 | 25/40 |
| h5, this release | 15/50 | | | 25/30 |
| h7, final rules | 35/50 | | | 30/30 |
| h7, 0.5.0 | 25/50 | | | 25/30 |

On h3 (written first, then developed against) 0.5.0 scored 0/50 dead ends and 0/40 decisions; this release scores 50/50 and 35/40 there, but that set is no longer unseen. **Known gap, stated plainly:** dead-end recall on wording never seen is about 70% on the last set, short of 80%. What remains is vocabulary: an outcome said in words no family holds ("blurry", "غلط", "dropped connections") in the middle message of a split dead end. False positives on the negatives (code comments, other companies' choices, questions, hypotheticals, quoted docs) are 0 of 30 on that set. On this server's 150 largest real sessions the number of dead ends found stays close to 0.5.0's (91 → 98): looser joins were tried and dropped because, on real agent prose, they mostly glued status lines together.

Changed-decision styles reported at 0 (deploy target, Arabic override, pin update, reversals, a version bump): 4/36 marked on 0.5.0, 28/36 marked (12 replaced, 16 flagged 'may be outdated'), 8 unmarked: old values the agent itself stated. Controls: 0 of 24 dropped, 2 flagged.

**Independent check of 0.6.0** (another judge, all-new templates, every fact under 30 later turns): dead ends present 413/1000, labeled 94/1000; fresh Arabic labeled: decisions 20/200, dead ends 20/200, rules 80/200 (template-binary); changed decisions, old one marked or gone: 28/200; repin and overrides 0/20; false positives 40/400, only quoted speech (0.6.1: quotes don't count); no regression (suite A 100%, budget-800 99.84%, 95MB pack 0.383s / search 0.412s). Their conclusion, which this page agrees with: what reaches the agent is carried by the verbatim user messages and turn reports; labeling by rules recognizes what it was built on and stays phrase-shaped on new wording. Compacks treats labels as best effort; for labels that follow meaning, `compacks distill` (with `COMPACKS_LLM`) adds a model's reading as a checked delta.

## 9. Secrets

Redaction is structural now: a provider prefix plus an opaque body (`pypi-…`, `SG.….…`, `dop_v1_…`, any `word_…`), a long token mixing digits, capitals and lowercase, and any value named as a secret (key, token, password, مفتاح, توكن, كلمة سر), with paths, file names, URLs, UUIDs, SHAs and versions kept whole. Leaks: **0 of 750** test secrets across 42 formats (including 28 invented providers); false redactions on identifiers: 0 of 22. Surfaces: pack, verbatim turn reports, pins, archive (as before) and now search results, search across sessions and expand. On real sessions: 80 largest sessions here: redactions in packs went from 20 to 56; reviewed: API-key headers, tunnel --token values, proxy passwords, invite tokens, auth headers and an Arabic 'بالكي دا …' key now caught; long Google Drive file ids are also redacted (an id indistinguishable from a token). Independent check of 0.6.0: 11/720 leaked (1.5%) across pack/search/expand, 80 formats x 9; 0/90 on previously leaking formats; 32/33 unseen provider prefixes clean; 240/240 benign identifiers untouched; pin echo 80/80 leaked (fixed in 0.6.1). Fixed since: pin echo (CLI and MCP reply) now prints the stored, redacted text; Airtable-style pat<14>.<64hex>, base64 starting with '/' after 'key:', and letters-only random-case values after مفتاح/توكن/كلمة السر are caught (tests: named_secrets_of_any_shape); search snippets are redacted before Arabic text is lowercased and normalized (case-folding had made tokens look like words); values named in Arabic (مفتاح النشر، المفتاح السري، كلمة المرور، رمز الوصول، التوكن بتاعنا …) are redacted whatever their shape; credential query parameters (sig, X-Amz-Signature, auth, token, key …) and tokens used as URL user names, keeping the URL; shape families: dapi<hex>-2, sdk-<uuid>, key<14>, grouped license keys, *-Key headers, docker auth, seed phrases; SSH public keys, pk_live_ publishable keys and sha512- integrity hashes are never redacted (tests: named_secrets_urls_and_shape_families, no_surface_leaks_a_secret_in_any_case).

A review for 0.6.3 found 16 more shapes that leaked (passwords people type, credentials on a command line, webhook URLs, PGP
keys, cookies and others); each is now a test. Known limit: a password that is an ordinary word ("the password is
swordfish") cannot be told from "the password is wrong".

## 10. Speed

`compacks pack` on this server's real Claude Code sessions, the published
0.6.2 and 0.6.3 Linux binaries (hooks have a 20 s limit):

| Session | 0.6.2 | 0.6.3 |
|---|---:|---:|
| 157 MB, 30822 lines | 99.5 s | about 6 s |
| 107 MB | 8.5 s | 5.2 s |
| 68 MB | 8.5 s | 2.6 s |
| 11 MB, many rules and pins | 14.7 s | 1.0 s |
| 300 random sessions: median / 95th percentile | 56 ms / 1036 ms | 89 ms / 481 ms |

The speed change alone was checked for identical output: the same pack JSON as 0.6.2 on 820 real transcripts, with and without
pins, except one where 0.6.2 crashes.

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
