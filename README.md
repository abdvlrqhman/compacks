<p align="center">
  <img src="assets/hero.png" alt="Compacks: compaction that keeps what matters" width="100%">
</p>

<p align="center">
  <a href="https://github.com/abdvlrqhman/compacks/actions/workflows/ci.yml"><img src="https://github.com/abdvlrqhman/compacks/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-07e1fe?labelColor=03070b" alt="Apache-2.0"></a>
  <img src="https://img.shields.io/badge/one%20binary-~2%20MB-07e1fe?labelColor=03070b" alt="one binary, about 2 MB">
  <img src="https://img.shields.io/badge/built%20with-Rust-07e1fe?labelColor=03070b" alt="Rust">
  <a href="https://spacie.net"><img src="https://img.shields.io/badge/by-Spacie-07e1fe?labelColor=03070b" alt="by Spacie"></a>
</p>

When an agent's context window fills up, the harness **compacts** it: the conversation is replaced by a model-written
summary. One compaction later, the rules you set, the files it changed, the error it was fixing, the approach that
already failed and the task it handed to another agent are gone or blurred, and the agent carries on without them.

**Compacks puts them back.** It reads the session's full transcript (which every harness keeps on disk), extracts the
working state as typed facts with exact provenance, and hands the agent what its summary left out, usually in
under a second, without a model call, in any harness.

<p align="center"><img src="assets/diagrams/benchmark.png" alt="What survives a compaction: on 46 judged real compactions Claude Code + Compacks 100%, Compacks pack 99%, Claude Code summary 80%; on 254 compactions across 3 machines 95%, 88% and 23%; published compaction prompts 55–91%, Compacks 99%; changed decisions: Compacks 100%, before 0%" width="100%"></p>

**Every benchmark, together.** How much of the working state the agent still has after a compaction:

| Benchmark | Harness summary | Compacks pack (no model) | Summary + Compacks repair |
|---|---:|---:|---:|
| **All real compactions:** 254 on 3 machines, 9204 facts, word-for-word | 23% | **88%** | **95%** |
| &nbsp;&nbsp;Linux dev server, 48 compactions | 54% | 99% | 100% |
| &nbsp;&nbsp;Windows laptop, 174 compactions | 20% | 87% | 94% |
| &nbsp;&nbsp;Windows PC, 32 compactions | 12% | 87% | 93% |
| Real compactions scored by a model judge (paraphrase counts), 46 on the server | 80% | **99%** | **100%** |
| Every published compaction prompt, same 10 windows, same model, judged | 55–91% (best: Goose) | **99%** | |
| Planted facts: 540 in 45 synthetic sessions, two phrasing sets never used for tuning | | **100%** | |
| **Changed decisions:** 56 changes on our unseen phrasings, the agent gets the latest (0.2.9: 0%) | | **100%** | |
| **Decisions and dead ends in wording no rule knows:** 60 unseen sentences, still in the pack (0.4.1: 25%) | | **100%** | |
| Live sessions in Claude Code, Codex and OpenCode: 8 facts quizzed after compacting | 8/8 | | 8/8 |
| **Secrets:** 750 test secrets in 42 formats, 28 of them invented providers (none may reach the agent). Later review found 16 more shapes that did, fixed in 0.6.3 | | **0 leaked** | |

<sub>**Read these with care:** the list of facts comes from Compacks' own extractor, so its near-100% scores mostly show that
what it finds reaches the agent; what it never recognizes is not counted against it. Only the harness summary was scored by a
model judge; the pack's number is exact matching. The harness summary is Claude Code's own unless named. Method, raw numbers and how to re-run it on your own sessions
(`compacks report`): <a href="docs/benchmarks.md">docs/benchmarks.md</a>.</sub>

## Install

```sh
# macOS · Linux
curl -fsSL https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.sh | sh
```

```powershell
# Windows (PowerShell)
irm https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.ps1 | iex
```

That puts one binary in `~/.compacks/bin`, adds it to your PATH, and runs `compacks init`, which finds the agents on
your machine and wires each of them in (every config it touches is merged, never replaced, and backed up once).
Running it again repairs and updates that wiring. With Rust: `cargo install --git https://github.com/abdvlrqhman/compacks`,
then `compacks init`.

Or let your agent do it: paste this into Claude Code, Codex, Cursor or any coding agent.

```text
Install Compacks on this machine for me: follow https://raw.githubusercontent.com/abdvlrqhman/compacks/main/docs/agent-install.md
```

It installs, wires every agent it finds, checks the result and tells you what changed and how to undo it
([the instructions it follows](docs/agent-install.md)).

Prefer a plugin? Use it instead of `compacks init` for that agent (each wires the same hooks):

```text
Claude Code   /plugin marketplace add abdvlrqhman/compacks
              /plugin install compacks@compacks
Codex         codex plugin marketplace add abdvlrqhman/compacks      (hooks; MCP comes from compacks init codex)
              codex plugin add compacks@compacks
Gemini CLI    gemini extensions install https://github.com/abdvlrqhman/compacks
```

Compacks keeps itself up to date from this repository's releases (checked at most once a day, checksum-verified,
off with `COMPACKS_NO_UPDATE=1`). Per-agent details, and which version of each agent every command was checked
against: [docs/install.md](docs/install.md).

## What comes back after a compaction

<p align="center"><img src="assets/screens/pack.png" alt="compacks pack: rules, goal, decisions, dead ends, delegated work, plan, files, open errors, commands, identifiers" width="88%"></p>

| | |
|---|---|
| **Rules you set** | Your own sentences, word for word ("never edit migrations/0001", "use pnpm, not npm"). Never cut by the budget. |
| **Every message you wrote** | Verbatim, newest first, so nothing you asked for depends on a summarizer noticing it. |
| **Decisions and dead ends** | What was chosen and why; what was tried, why it failed, so it isn't tried again. |
| **Delegated work** | Who got which task, its id, branch or folder, and whether it is still running. |
| **Plan, files, errors** | The live todo list, every file changed, every error with whether a later run fixed it. |
| **Exact identifiers** | Commit SHAs, branches, URLs, ports: copied, never paraphrased. |

Every line points at the transcript event it came from (`‹n›`). The agent can expand any of them back to the exact
original text, or search everything compaction removed.

## How it works

<p align="center"><img src="assets/diagrams/architecture.png" alt="Transcripts from every harness go through read, extract, an optional distill, render and verify, into hooks, MCP, CLI, HTTP and a library" width="100%"></p>

- **Extract, don't summarize.** Facts are read straight from the transcript by plain rules: no model, nothing invented,
  nothing paraphrased. A model is optional (`compacks distill`), and only adds a narrative plus decisions with reasons,
  as a small checked delta: anything that names a file the transcript never mentioned is rejected.
- **Newer wins.** Change a decision or a value you pinned (`the port is 3000` → `it's 4000 now`) and every later pack,
  session and delegated agent gets the new one, with `was: 3000` beside it; the pin updates itself, and the old one
  stays as history. Unsure matches are flagged, never dropped. [How it decides](docs/how-it-works.md#memory-across-sessions).
- **Repair, don't replace.** After a compaction the hook reads the harness's own new summary and injects only what it
  left out. Claude Code's summary plus that repair kept 95% of the facts across 254 real compactions on three machines
  (100% on the server's).
- **A budget that can't drop what matters.** Packs fit a token budget; your rules and pins are never cut, everything else
  competes on weight. Sections come in a fixed order so consecutive packs share a prefix, which keeps prompt caches warm.
- **Nothing is lost for good.** The pack is an index into the full transcript, which stays searchable (`compacks_search`)
  and expandable (`compacks_expand`), across every past session of the project too (`search --all`).
- **Light.** One native Rust binary, about 2 MB, no runtime, no database, no daemon. Median 65 ms per pack over 300 real
  sessions (95% under 0.4 s); the largest one here, 157 MB, takes about 4 s.
- **Private.** Everything stays on your machine. Secrets it recognizes (API keys, tokens, passwords, private keys)
  are redacted before anything is stored or injected; a password that is a plain word can still slip through. No telemetry.

The design comes out of a survey of 13 harnesses, the provider APIs, the 2023–2026 research and 16 open-source memory
projects: [research/landscape.md](research/landscape.md). Deeper: [docs/how-it-works.md](docs/how-it-works.md).

## Works with

| Harness | How Compacks plugs in | After a compaction |
|---|---|---|
| **Claude Code** | lifecycle hooks + MCP (`compacks init` or the plugin) | restored automatically |
| **Codex CLI** | MCP + the plugin's hooks | restored automatically (plugin), on demand (MCP) |
| **OpenCode** | MCP + standing instructions | on demand: the agent calls `compacks_pack` |
| **Gemini CLI**, **Cursor**, **Goose**, any MCP client | MCP | on demand |
| **DevDash**, **t3code** and other orchestrators | library, HTTP API, or stdin | whenever the orchestrator asks |

Transcripts it reads: Claude Code `.jsonl`, Codex rollouts, OpenCode exports, Antigravity step logs, DevDash's ACP
transcripts, and plain OpenAI / Anthropic message arrays (anything else can be converted to those).

## Built for delegation

<p align="center"><img src="assets/diagrams/delegation.png" alt="The parent session's rules, decisions and dead ends travel to the child agent in a handoff brief; the parent's pack tracks the task through every compaction" width="100%"></p>

When an agent hands work to another agent, the child starts blind and the parent's next compaction forgets the task
exists. Compacks fixes both ends: the child starts with the parent's rules, decisions and dead ends (automatically on
Claude Code's `SubagentStart`, or `compacks_handoff` for any agent), and the parent's pack keeps every delegated task,
its id and folder, until it is done.

## The CLI

<p align="center"><img src="assets/screens/verify.png" alt="compacks verify: the harness summary kept 2 of 15 facts; the lost ones listed" width="88%"></p>

```text
compacks init                     wire every agent on this machine
compacks verify                   how much did my last compaction lose?
compacks report                   …and every compaction on this machine?
compacks pack [--budget 4000]     the working state, now
compacks search <query> [--all]   search everything, compacted parts and past sessions too
compacks pin decision "…"         keep something across every compaction and session
compacks handoff "<task>"         a brief for delegating that task
compacks distill --llm 'claude -p'  add a narrative with any CLI model
```

Full reference: `compacks --help`.

## For harness and orchestrator builders

Compacks is meant to be embedded. Pick the surface that fits:

```sh
compacks pack transcript.jsonl --json             # CLI: a pack as JSON
cat messages.json | compacks pack - --format messages
compacks serve                                    # HTTP: POST /v1/pack, /v1/handoff, /v1/search
compacks mcp                                      # MCP over stdio: 6 tools
```

```rust
let (pack, transcript) = compacks::build(Path::new("session.jsonl"), None)?;
let text = compacks::render::render(&pack, &Options { budget: 3000, missing_from: Some(&harness_summary), ..Default::default() });
```

The pack format, the hook protocol and the HTTP API: [docs/integrations.md](docs/integrations.md).

## Configuration

| Variable | Default | |
|---|---|---|
| `COMPACKS_BUDGET` | `3000` | tokens the hooks may inject after a compaction |
| `COMPACKS_LLM` | unset | a command for `distill`, e.g. `claude -p`; also enables background upkeep every `COMPACKS_DISTILL_EVERY` (80) events |
| `COMPACKS_HOME` | `~/.compacks` | packs, checkpoints and pins (plain JSON) |
| `COMPACKS_TRANSCRIPT` | newest in this folder | which transcript the MCP server and CLI read |
| `COMPACKS_NO_UPDATE` | unset | `1` turns off the daily self-update check |
| `COMPACKS_PROJECT_DIRS` | unset | extra folders (path list) whose sessions count as this project's, e.g. a worktree root |
| `COMPACKS_NOT_OWNER` / `_DIR` | unset | message uuids that are not the owner's (orchestrators with teammates); see [integrations](docs/integrations.md) |

## FAQ

**Does it replace my harness's compaction?** No. Your harness still compacts the way it does today; Compacks repairs
what that lost. For harnesses that let you replace their compaction prompt, `compacks prompt` prints one built on the
same sections; it scored close to the best published prompts in our tests (83%, Goose's 91%), but nothing a model writes
matches extracting the facts (99%).

**How is this different from claude-mem, Mem0, Letta or Zep?** Those are memory stores: they extract memories with a
model and answer questions about the past at query time, usually behind a service. Compacks fixes the moment
compaction happens, from the transcript itself, with no model and no service, and still covers cross-session recall
(project pins, a brief of where the last session left off, `search --all`).

**What does it cost?** Nothing per use: extraction is local and deterministic. The repair it injects after a
compaction is about 2,000 tokens at the median, smaller than a typical harness summary.

**Does anything leave my machine?** Not on its own: the only network call is the daily update check against this repository's
releases. If you set a model command for `distill`, that command gets the pack and recent transcript, with recognized secrets out.

## Contributing

Issues and pull requests are welcome: [CONTRIBUTING.md](CONTRIBUTING.md). Security reports: [SECURITY.md](SECURITY.md).

<br>

<p align="center">
  <a href="https://spacie.net"><img src="assets/brand/spacie-mark.svg" alt="Spacie" width="44"></a><br>
  <sub>Made by <a href="https://spacie.net">Spacie</a>. Licensed under <a href="LICENSE">Apache-2.0</a>.</sub>
</p>
