# How it works

Compaction fails the same way in every harness: a model is asked to compress 100k–200k tokens of structured work into a
page of prose, under time pressure, at the worst moment. Prose favors the story ("we worked on auth") over the facts an
agent needs to continue (the exact path, the rule, the error string, the id). Each later compaction summarizes the
previous summary, so detail fades with every pass. The [research survey](../research/landscape.md) found the same
failure in all 13 harnesses it looked at, and no portable fix.

Compacks starts from one observation: **the transcript is still on disk.** Every harness writes the full conversation to
a file before it compacts. So the facts don't need to be remembered by a model; they can be read back.

## The pipeline

```text
transcript ──read──▶ events ──extract──▶ pack ──distill (optional)──▶ pack
                                           │
                              render (budget) ──▶ what the agent reads ──verify──▶ report
```

**Read.** One reader per format turns a transcript into the same event stream: the user's words, the agent's replies,
tool calls and results, the harness's own summaries. Text a harness injects in the user's turn (reminders, command
output, a teammate's message relayed by an orchestrator) is kept apart: it is searchable, but never treated as the
user's words. Transcripts are streamed line by line; long tool output is capped per event.

**Extract.** Plain rules, no model. Each item has a kind, its exact text, and the events it came from:

| Kind | Read from |
|---|---|
| rule | the user's sentences with modal, negation, scope or preference words ("never", "only", "instead", "from now on"…) |
| goal, asks | the user's first message; every substantive message after it, verbatim |
| decision, dead end | the agent's own sentences ("decided to…", "didn't work because…"), and every pin |
| delegation | Task / subagent / `delegate_task` calls, their ids and folders, and whether a later event says they finished |
| plan | the last TodoWrite / `update_plan` / TaskCreate–TaskUpdate state |
| file | every read, edit, write and patch, with counts |
| error | failing commands and tools, with the line that says what failed, and whether the same command later succeeded |
| identifier | commit SHAs from git output, branches, URLs, PR numbers, ranked by how often and how recently they came up |

Secrets are redacted from every item before it is stored or shown.

**Distill (optional).** With `COMPACKS_LLM` set, any CLI model adds a short narrative, decisions with reasons and dead
ends the rules missed. It never rewrites the pack: it returns a small JSON delta that is merged in. Anything that names
a file path the transcript never mentions is rejected; earlier model items can be retired by id. This is the
"anchored iterative" pattern from the research, with a check bolted on.

**Render.** A token budget decides what fits. Rules and pins are never cut; everything else competes on weight
(active work over finished work, recent over old). Sections come in a fixed order, least volatile first, so packs from
consecutive compactions share a long prefix and prompt caches stay warm. In **repair** mode (after a compaction) only
what the harness's fresh summary is missing is rendered, plus the rules.

**Verify.** The same facts double as a linter: `compacks verify` reports which required facts a summary kept, which
it lost, and any file path it invented.

## What counts as a decision, a dead end, a rule

- **Only what is asserted.** A question, a hedge or hypothetical ("maybe we should…", "if we had chosen…", "مش متأكد",
  "لو كنا…"), or someone else's experience ("some teams abandoned…") is never recorded as a decision, a dead end or a
  rule, whatever words it uses.
- **Dead ends are two signals together:** something failed (crashed, deadlocked, timed out, too slow, وقع, هنج …) and
  it was dropped or tried (dropped, ripped out, went back to, سيبناه, بطلناه …). Arabic is matched by root after the same
  normalization search uses, so a verb's tenses and suffixes all count.
- **Code and other people don't count.** Fenced code and comment lines are never claims, and neither is someone
  else's choice ("Stripe moved away from X", "their team decided …").
- **A dead end can span messages:** an attempt, then the failure, then giving up, in consecutive agent messages of one
  turn, is one dead end when the later message points back ("it", or the same name).
- **Labels are best effort; presence is the guarantee.** Rules recognize the wording they were built on and stay
  phrase-shaped on wording they weren't (an independent judge measured it: docs/benchmarks.md §8). What the agent needs
  arrives anyway, in your words and its own; for labels that follow meaning, `compacks distill` with `COMPACKS_LLM`
  adds a model's reading as a checked delta.
- **What no rule recognizes still arrives.** The user's messages were always kept word for word; now so is the agent's
  report at the end of each turn (its asserted sentences, the last four turns), so a decision or dead end in wording no
  rule knows reaches the next context in the agent's own words. Measured in
  [benchmarks §7](benchmarks.md#7-wording-decisions-dead-ends-and-rules-however-they-are-phrased).

## Memory across sessions

- **Pins** (`compacks_pin`, `compacks pin`) are project-scoped by default: every later session in the project, and in
  all its git worktrees, gets them at startup. A pin can replace an earlier one (`replaces`).
- **Newer wins.** When you change something you pinned or said earlier, the latest is what every pack, later session and
  delegated agent gets, and the old one is shown as `was: …` beside it. You don't have to re-pin: when your own words in
  a session change a pinned value or decision, the Stop hook updates the pin. Two statements count as the same thing,
  and the newer replaces the older, when:
  - only a value differs: `the API port is 3000` → `… 4000`, a version, a URL;
  - they say different things about the same subject: `the database is Postgres` → `… SQLite`;
  - the newer names what it replaces: `use SQLite instead of Postgres`, `we no longer use Redis`, `replace X with Y`,
    `بدل Postgres`;
  - the newer reverses or extends it: `deploy on Fridays` → `don't deploy on Fridays`; `store sessions in Redis` →
    `… with a 1h TTL`;
  - a short span changed (`host the docs on Netlify` → `… on Cloudflare Pages`), and the newer says it is a change
    (`now`, `instead`, `actually`, `change of plan`, …).

  People rarely state a change bare, so lead-ins are looked past: `btw …`, `Small correction: …`, `Change of plan, …`.
  A rule you set earlier in the same session is replaced the same way by anything you say later: the new wording
  becomes the rule, the old message is marked `changed later ‹n›`, and identifiers only the old one used (an old URL
  or version) are dropped with it.

  Anything less certain (most words shared, or a long pin the newer statement only touches) is flagged `may be
  outdated: newer ‹n› says …` and kept: dropping a rule you still need is worse than showing both. Questions never
  change anything, nor do the agent's own words (only yours update a pin), and dead ends, files and errors are records,
  not choices, so nothing replaces them. Replaced pins stay in the pins file: `compacks pins --history`.

  Measured in [benchmarks §6](benchmarks.md#6-changed-decisions-does-the-agent-get-the-latest): 56 of 56 changes on
  phrasings never used to build it, no separate rule dropped; on the 150 largest real sessions on this server, the
  replacements it made were right and every flag pointed at a real later change.
- **The last session's open work** (its goal, plan, open errors, running delegations) is offered at the next session's start.
- **Search across sessions**: `compacks search --all` / `compacks_search {all: true}` reads every transcript of the
  project, in every checkout and harness, plus its archive.
- **The archive** holds memory imported from elsewhere (an older memory store, notes): searchable and expandable,
  never injected.

## Where state lives

`~/.compacks` (or `$COMPACKS_HOME`): `sessions/<id>/pack.json`, numbered checkpoints (for `compacks diff`), session
pins, and `projects/<name>-<hash>/pins.jsonl`. Plain JSON, readable and diffable.
