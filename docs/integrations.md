# Integrations

Compacks is built to be embedded by harnesses and orchestrators (DevDash, t3code, your own agent loop). Four surfaces,
one engine.

## 1. CLI and stdin

```sh
compacks pack session.jsonl --json                   # the pack as JSON
compacks pack session.jsonl --summary summary.md     # repair mode: only what summary.md lacks
cat messages.json | compacks pack - --format messages
compacks handoff "Load-test the endpoint" --transcript session.jsonl
compacks verify session.jsonl --summary summary.md --json
```

`--format`: `claude` (Claude Code `.jsonl`, DevDash ACP transcripts), `codex` (rollouts), `opencode`
(`opencode session export` JSON), `antigravity` (its step log), `messages` (OpenAI chat / Responses or Anthropic
Messages arrays, `{messages: [...]}` or JSONL). Auto-detected when left out.

**Whose words are whose.** Only the owner's messages become rules. A message an orchestrator relays from a teammate
is recognized by DevDash's "This message is from … a teammate" note; for teammates without a note, list their
message uuids in `COMPACKS_NOT_OWNER` (comma-separated, or `@/path/to/file` with one per line), or per session in
`<session-id>.not-owner` files in `COMPACKS_NOT_OWNER_DIR` (default `~/.local/share/devdash/sessions`). A uuid
matches a line's own `uuid`, a queued message's `attachment.source_uuid`, or any of a merged prompt's
`mergedSendUuids`; one match makes the whole message not the owner's.

**Which sessions are the project's.** `search --all` takes every transcript whose recorded cwd is under the folder,
its main checkout, its current git worktrees, or a prefix listed in `COMPACKS_PROJECT_DIRS` (a path list). An
orchestrator that creates and removes worktrees should add its worktree root there, so sessions from worktrees
removed since are still found. Transcripts that record no cwd count when they name one of those folders near their
start. On the CLI, `search --all --max-ms N` returns what it found within N ms and says how far it got.

## 2. HTTP

`compacks serve` listens on `127.0.0.1:$PORT` (default 7377). All bodies are JSON; `transcript` is the transcript's text.

| Route | Body | Returns |
|---|---|---|
| `POST /v1/pack` | `transcript`, `format?`, `budget?` (4000), `summary?` (repair mode) | `pack`, `text`, `report` |
| `POST /v1/handoff` | `transcript`, `task`, `budget?` (2000) | `text` |
| `POST /v1/search` | `transcript`, `query`, `limit?` (12) | `hits: [{n, label, snippet}]` |
| `GET /health` | | `ok`, `version` |

## 3. MCP (stdio)

`compacks mcp`. Tools:

| Tool | Arguments | |
|---|---|---|
| `compacks_pack` | `budget?` | the working state of this session |
| `compacks_search` | `query`, `limit?`, `all?`, `max_ms?` | search this session (or every session of the project, within `max_ms`, default 20 000) |
| `compacks_expand` | `n`, `around?` or `id` | the exact text of transcript event ‹n›, or of an archive entry |
| `compacks_pin` | `kind`, `text`, `why?`, `scope?`, `replaces?` | keep something across compactions and sessions; an earlier pin it changes is replaced automatically |
| `compacks_handoff` | `task`, `budget?` | a brief for delegating `task` |
| `compacks_verify` | `text` | which required facts a summary or brief lacks |

The server finds the session's transcript from its working folder (newest Claude Code, Codex, DevDash or OpenCode
session there). With several sessions in one folder, set `COMPACKS_TRANSCRIPT` to the right one.

## The archive

Memory from elsewhere that should be findable but never injected (an older memory store, notes, past session
cards) goes in the project's archive:

```sh
compacks archive import old-memory.jsonl     # {id, kind, text, detail?, at?, session_id?, agent?, files?} per line
compacks archive list --json --limit 100
compacks archive remove <id> [<id>…]
compacks archive clear
```

Import is idempotent by id and redacts secrets. `at` is Unix seconds or milliseconds. Entries appear in project-wide
search (`search --all`, `compacks_search {all: true}`) mixed in by date with transcript hits, marked `archive:<kind>
<id>`, with up to half of the results (at most 8) kept for them; when too few match every word, entries matching at
least half of the words fill in, marked `(partial: m/n words)`. `compacks expand <id>` or `compacks_expand {id}`
shows the whole entry. Packs, handoff briefs and the startup
brief never include them: that's what pins are for.

## 4. Lifecycle hooks

`compacks hook` reads the hook JSON (Claude Code and Codex share the shape) on stdin and prints the hook response:

```json
{ "hook_event_name": "SessionStart", "source": "compact", "session_id": "…", "transcript_path": "…", "cwd": "…" }
```

```json
{ "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": "<compact-pack …>…</compact-pack>" } }
```

It never blocks the harness: on any error it prints nothing and exits 0 (details in `~/.compacks/hooks.log`).

## 5. Rust library

```rust
use compacks::render::{render, Options};
let (pack, transcript) = compacks::build(Path::new("session.jsonl"), None)?;   // or build_from_str(&raw, None)
let repair = render(&pack, &Options { budget: 3000, missing_from: Some(&summary), ..Default::default() });
let report = compacks::verify::verify(&pack, &summary, None);
let brief = compacks::handoff(&pack, "Load-test the endpoint", 2000);
```

## Orchestrators (DevDash, t3code, …)

An orchestrator that sees every session can do what a single harness can't:

1. Detect compaction for every harness it runs (an explicit event, or a token drop of more than a third between turns).
2. Call `compacks pack <transcript> --summary <the harness's new summary>` and inject the result as the next turn's context.
3. Before delegating, prepend `compacks handoff "<task>"` to the child's task; when the child finishes, pin its result
   to the parent's session (`compacks pin note … --session`).

## The pack format

```json
{
  "v": 1, "session": "…", "harness": "claude-code", "transcript": "/path/to/session.jsonl",
  "env": { "cwd": "/repo", "branch": "feat/x" },
  "items": [
    { "id": "constraint-1a2b3c4d", "kind": "constraint", "text": "Use pnpm, never npm", "refs": [0], "status": "active", "source": "extract", "weight": 100 },
    { "id": "file-…", "kind": "file", "text": "src/server.ts", "detail": "edited 2×, read 1×", "refs": [2, 15], "status": "active", "source": "extract", "weight": 70 }
  ],
  "narrative": "…",
  "stats": { "events": 412, "tokens": 98123, "compactions": 2 }
}
```

`kind`: constraint, goal, decision, dead_end, delegation, task, file, error, command, id, ask, note.
`source`: extract (read from the transcript), pin, llm (from `distill`), child. `refs` are event numbers in the
transcript (`compacks expand n`). Ids are stable hashes of kind + text, so packs diff and merge cleanly.
