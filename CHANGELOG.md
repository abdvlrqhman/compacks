# Changelog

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
