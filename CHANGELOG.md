# Changelog

## 0.6.3

A full review: every item was reproduced on 0.6.2 first and has a test unless noted.

**Speed**
- **Long sessions finish.** A 157 MB session took 99 s, past the hooks' 20 s limit, so nothing was restored; now about 6 s.
  Same output as 0.6.2 on 820 real transcripts.

**Crashes.** An Arabic teammate note, a file path or an Arabic subject cut inside a letter stopped the whole program. All
three are fixed, and an error in one hook, MCP call or HTTP request no longer ends the process.

**Secrets**
- A sentence that replaced a pin reached the pack, `~/.compacks` and `hooks.log` unredacted.
- Keys were redacted after long text was cut, so part of a key at the cut survived.
- `distill` sent the raw transcript to the model command, and stored its "next step" as is.
- OpenCode exports were cached raw; they are redacted now and removed after 7 days.
- New shapes: short passwords ("the password is hunter2"), quoted ones with spaces, `--password`, `curl -u`, `mysql -p`,
  `sshpass -p`, `redis://:pw@`, passwords holding an `@`, Slack, Discord and Telegram URLs, PGP private keys, cookies.
- Installers, the plugin launcher and the npm launcher verify the release's checksum (only `compacks update` did). The updater
  no longer puts `GH_TOKEN` on a command line. CI actions are pinned by commit. (Checked by hand.)
- Quoted text can't close the `<compact-pack>` block or the reminder around it.

**Wrong facts in packs**
- Background agents were listed as done while still running; failed and killed ones are named as such.
- Several commands in one message got each other's results. `grep` finding nothing is no longer an open error, and errors
  say what failed instead of "Exit code 1".
- `/srv/app-old/x` was shown as `old/x` in `/srv/app`. A greeting is no longer the goal, and a long goal is never dropped.
- A pasted README or code block could replace your pins.
- A new session's brief repeated pins and brought back retired ones.
- A hook whose transcript was missing used another session's; the CLI inside Claude Code reads its own session.

**Files**
- `init` replaced a settings file it could not read, and one bad config stopped the other agents from being wired.
- Checkpoints grew with every turn (now 20 per session); two writers could corrupt a pack; files are private from the first byte.
- With an empty `HOME` or `COMPACKS_HOME`, memory was written into the project folder. (Checked by hand.)
- A failing `distill` model cost you the snapshot before a compaction.
- The plugin's MCP config moved out of the repository root, where opening this repo in Claude Code failed to start it.
- `compacks <command> --help` prints help instead of running the command.

## 0.6.2

From the independent check of 0.6.1:

- **Search leaked case-folded tokens.** Arabic lines were lowercased and normalized before the snippet was redacted,
  which made some tokens look like words. Search now redacts first.
- **Secrets named in Arabic** (مفتاح النشر:، المفتاح السري، كلمة المرور، رمز الوصول، التوكن بتاعنا …), with a few plain
  words between, are redacted whatever the value looks like: letters only, hex, digits.
- **URL credentials:** signature, auth, token and key query parameters (presigned S3/GCS/Azure links, OAuth) and a
  token used as a URL's user name; the URL and its harmless parameters (utm_*, page, id) stay.
- **More shapes by family:** letters glued to a long hex body (dapi…-2), a secret-ish word glued to an opaque body
  (key…), a secret-ish prefix on a UUID (sdk-…), grouped license keys, `*-Key:` headers, docker-config `auth`, seed
  phrases after their name.
- **Public material is never redacted:** SSH public keys, `pk_live_`/`pk_test_` publishable keys, `sha512-`
  integrity hashes.
- **Replacing pins and rules, precisely:** same subject and attribute with a different value is replaced; a
  different subject, attribute or scope ("api port" vs "admin port", "staging" vs "production deploy target", "the
  auth module" vs "the billing module") leaves both, unflagged, and a change word gates neither. A renamed value
  ("billing-old" → "billing-new") is replaced; a broader old rule is not replaced by a narrower one. Controls: 0
  touched on every set.
- Single-quoted speech is not a claim; a pasted README (its section names) is not the user's rules.

## 0.6.1

From the independent check of 0.6.0:

- **Security: `compacks pin` echoed a secret back.** Stored pins and packs were redacted, but the CLI's confirmation
  line and the MCP tool's reply printed the text as given. Pins are now redacted on the way in, and every echo shows
  the stored text.
- More secret shapes: longer provider prefixes (Airtable `pat<14>.<64 hex>`), base64 that starts with `/` after
  `key:` (no longer taken for a path), and random-case letters after مفتاح / توكن / كلمة السر.
- Your own short messages are labeled too ("go with 2", "we tried X, it kept crashing, so we dropped it"); long ones
  (pasted logs, reports, briefs) stay verbatim only.
- Quoted speech («…», “…”) is not a claim.
- Pinning a new value for the same thing marks the old pin "may be outdated" for later sessions.

Stated plainly, as the independent judge found: what reaches the agent is carried by the verbatim user messages and
turn reports; labeling by rules stays phrase-shaped on wording it was not built on. Labels are best effort; `distill`
adds a model's reading for labels that follow meaning.

## 0.6.0

From a second independent stress test (of 0.5.0). Structural changes, not phrase lists:

- **Secrets, structurally.** A provider prefix plus an opaque body (`pypi-…`, `SG.….…`, `dop_v1_…`, any `word_…`), a long
  token mixing digits, capitals and lowercase, and any value named as a secret (key, token, password, مفتاح, توكن,
  كلمة سر) are redacted; paths, file names, URLs, UUIDs, SHAs and versions are kept whole. 0 of 750 test secrets leak
  across 42 formats (28 of them invented providers); 0 of 22 identifiers touched.
- **Every surface is redacted:** search results, search across sessions and `expand` (the exact transcript text an
  agent reads back) went out unredacted before.
- **Code is not a claim:** fenced blocks, indented code and comment lines never yield decisions or dead ends.
- **Other people's choices are not ours:** "Stripe moved away from X", "our competitors chose X", "their team decided"
  are not decisions or dead ends; "Removed it and went back" (a verb first) still is.
- **Dead ends told across messages:** an attempt in one agent message, the failure in the next, giving up in a third
  is one dead end, when the later message points back to it. Tried-then-gave-up counts without a reason; short and
  pronoun-led sentences ("Dropped.", "شيلناه.") carry the sentence before them; narration ("Checking …") and reports of
  success never count.
- **Arabic by root with affixes:** tense prefixes (هن، بن، ح) and person suffixes (نا، ت، وا، ينا), the imperfect's
  dropped alef (هنعتمد), more choice roots (ثبت، حدد، مشي مع، اشتغل بـ).
- **Changed decisions:** a reversal by an opposite verb (enable / turn off, run / stop running) replaces the old
  statement; the same subject with a changed value, or with a change cue (now, لأ, bump), flags it "may be outdated"
  in rules and decisions too, not only pins.

Known gaps, plainly: dead-end recall on never-seen wording is about 70% (35/50 on the last unseen set, first run;
0.5.0: 25/50), short of 80%; what misses is an outcome in words no family holds, mid-way through a split dead end.
Changed values the agent itself stated are not marked when the user changes them (8 of 36 on the styles above).

## 0.5.0

From an independent stress test of 0.4.1: dead ends stuck at 32%, unseen Arabic decisions at 20%, half the negatives
(questions, hypotheticals, other teams' experience) recorded as decisions or dead ends, and changed decisions marked in
only 20 of 100 cases on new styles.

- **Only assertions count.** Questions, hedges, hypotheticals and other people's stories are never decisions, dead ends
  or rules.
- **Dead ends are two signals together** (it failed; it was dropped or tried), not one phrase; Arabic by root.
- **The agent's turn-end reports are kept word for word** (last four turns), like the user's messages: decisions and
  dead ends in wording no rule knows still reach the next context. Unseen wording: 30/30 decisions and 30/30 dead ends
  in the pack (0.4.1: 5/30, 10/30); labeling them is still partial (5/30, 20/30). Cost: the repair the hook injects
  grows about 20% (median 2192 → 2636 tokens on this server's compactions).
- **Changed decisions:** the user's later words replace the agent's earlier decisions too, not only rules; "X, not Y"
  corrections and "ignore / forget the old X" count; the agent's kept reports are marked "changed later" when replaced.
- **Changed files show their full path** again (files only read stay grouped by folder), so searching the pack for a
  path finds it.
- Decisions recognized more strictly on real sessions: "picked up", "until you decide", and instructions to the user no
  longer count.
- New benchmark: `eval/phrasings.py` (docs/benchmarks.md §7).

## 0.4.2

- `compacks init antigravity`: the MCP server in the Antigravity app (`~/.gemini/antigravity/mcp_config.json`) and,
  through `agy mcp add`, the Antigravity CLI. Found automatically by `compacks init`.
- docs/agent-install.md: the installing agent now wires itself too (by `init`, or by adding the MCP server to its own
  config when `init` doesn't know its harness), and says its tools appear from its next session.

## 0.4.1

- `compacks update` right after a release: a release is published first and its binaries upload over the next couple of
  minutes. Updating in that window said "the release has no compacks-….zip"; it now says the release is still being
  published, and the daily background update retries in an hour instead of the next day.

## 0.4.0

Versions now count up one minor step per release (0.4, 0.5 … 0.99), then 1.0.

- Newer wins, measured: a new benchmark (`eval/changes.py`, docs/benchmarks.md §6) of changed decisions in seven
  families. On phrasings never used to build it: 56 of 56 changes correct, in the pack and in the stored pin; no separate
  rule dropped (0.2.9: 0 of 56).
- What that benchmark fixed: lead-ins are looked past (`btw …`, `Small correction: …`, `Change of plan, …`); a short
  changed span counts, not just one word (`Netlify` → `Cloudflare Pages`); a rule set earlier in the session is replaced
  by anything the user says later, not only by another rule; the old message is marked `changed later`; identifiers only
  the old statement used are dropped with it; a pin stored from a statement is no longer flagged against that statement.
- Wrong replacements found on real sessions are now tests: generic words in "replace … with", and "These are …" read
  as a subject.
- `compacks report` scores sessions in parallel (same numbers; 22.8 s → 6.7 s on the server).
- Rebench of everything (README table, chart, docs): 254 real compactions on 3 machines, summary 23%, pack 88%,
  summary + repair 95%; planted facts 100% (the scorer now reads files grouped by folder); live OpenCode test wired with
  the 2.x config.

## 0.3.0

- **Newer wins.** When a pinned decision or value changes, packs, later sessions and delegated agents get the latest,
  with `was: …` beside it. The user's own newer words in a session update the pin (Stop, PreCompact and post-compaction
  hooks store it); pinning a new value replaces the old pin; a newer rule in the transcript hides the older one it
  replaces. Deterministic, no model: value changed, same subject, "instead of / no longer / replace … with / بدل",
  reversed, more detail, or one word changed with a change word. Uncertain matches are flagged "may be outdated" and
  kept. Replaced pins stay as history: `compacks pins --history`.
- `compacks pin` and the MCP pin tool say what a new pin replaced, and which earlier pins look similar.
- Benchmarks: every machine together in the README (252 compactions on 3 machines: summary 22%, Compacks pack 88%,
  summary + repair 95%), and in the benchmark image.

## 0.2.9

- Packs are reproducible: identifiers that tie on rank were ordered by a per-run hash, so two runs over the same
  transcript could keep a different 16 (seen as a one-token difference between two `compacks report` runs).
- Benchmarks: a third machine (a Windows laptop, 174 compactions): harness summary 20%, Compacks pack 87%,
  summary + repair 94%.

## 0.2.8

- Hooks and MCP entries always use the full path to compacks, never the bare name. `init` used to write `compacks hook`
  when compacks was on its own PATH, which failed in harnesses started before the PATH change ("compacks: command not
  found" at session start). `compacks update`, and so the daily self-update, repoints existing bare entries in
  Claude Code (hooks and user MCP), Codex, Gemini CLI, Cursor and OpenCode.

## 0.2.7

- `compacks path` says plainly whether compacks is already on PATH or isn't the installed copy (a dev or cargo build).
- Benchmarks: the Windows PC re-run on 0.2.6. The pack keeps 87% of facts (was 79%) and summary + repair 93% (was 88%);
  files are at 81% (was 70%).

## 0.2.6

- Compacks puts its folder (`~/.compacks/bin`) on your PATH itself: `compacks init`, `compacks update` and the daily
  self-update all do it, so installs that never got it fix themselves. Windows: HKCU\Environment\Path, kept as
  REG_EXPAND_SZ so `%USERPROFILE%` entries keep working (the old installer wrote REG_SZ), then a settings-change
  broadcast for new terminals. macOS/Linux: one line in the shell's startup file. New: `compacks path`.
- The installers use that instead of their own PATH code.

## 0.2.5

- Files are listed grouped by folder (`src/billing/` webhooks.ts (new), server.ts (edited), …), so a session that
  changes hundreds of files keeps them all within the budget. A synthetic 300-file session: 213 → 332 of 332 facts,
  in 28% fewer tokens. On the 45 real compactions: files kept 94% → 97%, the pack 98% → 99%.
- verify counts a file as kept when its folder and name are both present.

## 0.2.4

- Windows: the installer works while an agent is running Compacks (its MCP server): the running `compacks.exe` is
  renamed aside instead of overwritten, which Windows refuses ("Access to the path … is denied").
- Self-update: when the previous old binary is still running, the current one is parked under another name.

## 0.2.3

- `compacks report [--json]`: every compaction in this machine's Claude Code, Codex and DevDash history, and what
  the harness summary, the Compacks pack and summary + repair kept, overall, by kind and across whole sessions.
  Numbers only, so the output is safe to share.
- `compacks init`: a Claude Code MCP server added earlier counts as done ("already added"), not as a failure.
- Arabic: rules, decisions and dead ends are recognized in Arabic (formal and the common dialects); `؟` ends a
  sentence. More English dead-end and decision phrasings too.
- The token budget reserves a share per section (errors, files, plan, delegations, decisions, dead ends, …) before
  filling the rest by weight, so a session with hundreds of changed files can't push its open errors out. Tool
  errors that aren't commands rank higher.
- An older rule that closely matches a newer one is marked "older: a newer rule above may replace it"; rules are
  listed newest first and the section says a newer rule wins.
- Redaction catches Google API keys of non-standard length.
- On the 45 real compactions: pack 97% → 98% (76 Arabic rules now counted), changed files 92% → 94%.

## 0.2.2

Every install path checked against the real agent CLIs (see docs/install.md):
- Windows: hook commands use forward slashes and quotes (Claude Code runs hooks through Git Bash, which ate the
  backslashes: `C:Usersabdvl.compacksbincompacks.exe: command not found`). Running `compacks init` again repairs
  hooks an earlier version wrote.
- Windows: `compacks init` registers the Claude Code MCP server itself (through `cmd`, which finds `claude.cmd`).
- The installers put Compacks on PATH right away: PowerShell for the current window too; `install.sh` in your shell
  profile (bash, zsh, fish, or ~/.profile).
- OpenCode: the MCP server is written under `mcp.servers` (OpenCode 2.x).
- Codex plugin: hooks only. Codex doesn't start MCP servers from plugins; the MCP server comes from `compacks init codex`.
- Claude Code plugin: icon; the plugin launcher also finds `compacks.exe`.
- README: one Install block per OS; the unpublished `npx` route removed.

## 0.2.1

- Archive hits get their own share of project-wide search results (up to half, at most 8), so many recent transcript
  hits can't crowd them out; unused room goes to the other side.
- When fewer archive entries match every word than fit, entries matching at least half of the words fill in, most
  matched words first, marked `(partial: m/n words)`.
- Files Compacks writes (packs, checkpoints, pins, the archive, the hooks log) are created readable by their owner
  only (0600), in owner-only folders (0700). `$COMPACKS_HOME` itself is left as it is.

## 0.2.0

- **Archive**: memory brought in from elsewhere (an older memory store, notes, past session cards) that is searchable
  and expandable but never injected into packs, briefs or handoffs. Per project, next to the pins
  (`projects/<name>-<hash>/archive.jsonl`).
  - `compacks archive import <file.jsonl>`: entries `{id, kind, text, detail?, at?, session_id?, agent?, files?}`;
    idempotent by id (importing again updates in place); redacted on the way in.
  - `compacks archive list [--json] [--limit N]`, `remove <id>…`, `clear`.
  - Project-wide search (`search --all`, MCP `compacks_search` with `all: true`) returns archive entries mixed in by
    date with transcript hits, Arabic-normalized; `compacks expand <id>` / MCP `compacks_expand {id}` shows one.

## 0.1.5

- `search --all` is far cheaper on large histories: ASCII terms are matched in place (no copy per line), lines over
  8 MB (pasted images, blobs) are skipped without being buffered. A rare-word search over 1.2 GB of transcripts:
  24 s / 369 MB → 5.4 s / 22 MB.
- Time budget: `search --all --max-ms N` (MCP `compacks_search` `max_ms`, default 20 s) stops when it runs out and
  says how many sessions it searched, newest first.
- Transcripts that record no cwd (older DevDash ones) count as the project's when they name one of its folders near
  their start, as before 0.1.4.

## 0.1.4

- Not-owner ids also match a queued message's `attachment.source_uuid` and a merged prompt's `mergedSendUuids`
  (Claude Code stores both under a new line uuid). Any not-owner id in a message makes the whole message not the
  owner's.
- Per-session not-owner lists: `<session-id>.not-owner` files in `COMPACKS_NOT_OWNER_DIR` (default DevDash's
  `~/.local/share/devdash/sessions`), so `search --all` over other sessions honours them too.
- `search --all` finds sessions by their recorded cwd under the project's folders, including worktrees removed since
  (add an orchestrator's worktree root with `COMPACKS_PROJECT_DIRS`). No more file caps.

## 0.1.3

Fixes from integrating Compacks into DevDash:
- A teammate's note in one content block now covers the rest of that message (it was read as the owner's rules).
- `COMPACKS_NOT_OWNER`: message uuids (comma-separated, or `@file`) that are not the owner's, for teammates an
  orchestrator doesn't mark in the text.
- Pins are redacted before they are stored.
- `search --all` also reads DevDash's own transcripts and Antigravity's step logs; it parses only lines that can
  match and reads just the first line of Codex rollouts: 3.1 s / 468 MB → 0.33 s / 7.5 MB on a large project. The
  same fix speeds up finding the current session on every MCP call.
- A delegated session's opening "(DevDash) A task from …" brief is its goal.
- DevDash's inline `<devdash-…/>` tags are stripped from the user's words.
- New reader: Antigravity's step log (`brain/<id>/.system_generated/logs/transcript.jsonl`).

## 0.1.2

- Search normalizes Arabic on both sides (tashkeel and tatweel stripped, أإآ→ا, ى→ي, ة→ه, article and one-letter
  prefixes off when four letters remain), matching DevDash's memory search.

## 0.1.1

- Self-update downloads release assets through the GitHub API, so it also works while the repository is private
  (with `GH_TOKEN` set).
- The installer and the plugin launcher fall back to the GitHub CLI when a plain download isn't allowed.

## 0.1.0

First release.

- Readers for Claude Code, Codex, OpenCode, DevDash ACP and OpenAI / Anthropic message arrays.
- Deterministic extraction: rules (verbatim), every user message, decisions, dead ends, delegations, plan, files,
  errors with fixed/unresolved status, identifiers; secrets redacted.
- Budgeted, cache-stable rendering with a repair mode; verify linter; optional model distill with path checks.
- Hooks (Claude Code, Codex), MCP server (6 tools), HTTP API, CLI, Rust library.
- Pins (project or session, replaceable), search across every session of a project, last-session brief.
- `compacks init` for Claude Code, Codex, Gemini CLI, OpenCode, Cursor; plugins for Claude Code, Codex, Gemini CLI.
- Self-update from GitHub releases.
- Benchmarks on 45 real compactions, every published compaction prompt, and planted-fact sessions.
