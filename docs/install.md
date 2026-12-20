# Install

Every command on this page was run against the real agent CLI on 20 Dec 2026:

| Agent | What was checked |
|---|---|
| Claude Code 2.1.353 | `claude plugin validate` (plugin and marketplace pass); `/plugin marketplace add` + `/plugin install` from GitHub (4 hooks, MCP server); a live session with the plugin: the hooks saved the working state and the agent called `compacks_pack`. `compacks init claude` hooks in a live session. |
| Codex CLI 0.178.0 | `compacks init codex`: a live `codex exec` lists the 6 Compacks tools and calls them. Plugin: `codex plugin marketplace add` + `codex plugin add` install it; Codex does not start MCP servers from plugins, so the plugin ships hooks only. |
| OpenCode 2.6.4 | `compacks init opencode`: a live run lists the 6 tools and loads the standing instructions. |
| Gemini CLI 0.74.1 | `gemini extensions install`: installed from the release, MCP server connected. `compacks init gemini`: configured (Gemini enables it once you trust the folder). |
| Antigravity 1.6.1 | `agy mcp add compacks compacks mcp`: added and enabled. |
| Installers | `install.sh` (download, PATH in the shell profile, idempotent); `install.ps1` on Windows (PowerShell 5.1); `cargo install --git` (32 s). |
| Cursor | not run: `compacks init cursor` writes Cursor's documented `~/.cursor/mcp.json` shape. |

One command installs the binary and wires every agent it finds:

```sh
curl -fsSL https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.sh | sh      # macOS, Linux
irm https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.ps1 | iex           # Windows
```

Or get the binary any other way (`cargo install --git https://github.com/abdvlrqhman/compacks`, a release
archive) and run `compacks init`. `compacks init --dry-run` shows what it would change; `compacks init claude` wires one
harness; `--project` writes to the current repository instead of your user config.

Every file `init` touches is merged, never replaced, and backed up once as `<file>.compacks-backup`.
Running it again changes nothing.

## Claude Code

`compacks init claude` adds four hooks to `~/.claude/settings.json` and registers the MCP server:

| Hook | What Compacks does |
|---|---|
| `PreCompact` | saves the pack just before the harness compacts |
| `SessionStart` (`compact`) | reads Claude Code's new summary and injects only what it left out |
| `SessionStart` (`startup`, `clear`) | injects your project pins and where the last session left off |
| `Stop` | keeps the pack current after every turn (and distills in the background with `COMPACKS_LLM`) |
| `SubagentStart` | gives every subagent your rules, decisions and dead ends |

As a plugin instead: `/plugin marketplace add abdvlrqhman/compacks`, then `/plugin install compacks@compacks`.
The plugin finds the binary on its own (PATH, `~/.compacks/bin`, or a one-time download of the release for your
platform; `COMPACKS_NO_DOWNLOAD=1` forbids the download).

## Codex CLI

`compacks init codex` adds the MCP server to `~/.codex/config.toml`. Codex starts MCP servers with a minimal
environment: settings like `COMPACKS_HOME` go in that entry's `env` table, not your shell. For automatic restore
after a compaction, also install the plugin, which brings the same lifecycle hooks as Claude Code (hooks only; the
MCP server stays the one `init` added):

```sh
codex plugin marketplace add abdvlrqhman/compacks
codex plugin add compacks@compacks
```

Then open `/hooks` in Codex once to review and trust them.

## OpenCode

`compacks init opencode` adds the MCP server to `~/.config/opencode/opencode.json` (under `mcp.servers`, OpenCode 2.x) and a short standing instruction
(call `compacks_pack` after a compaction, pin rules and decisions, add a handoff brief when delegating). Compacks
reads OpenCode sessions through `opencode session export`.

## Gemini CLI, Cursor, Goose, any MCP client

`compacks init gemini` / `compacks init cursor` add the MCP server. Gemini CLI enables user-level MCP servers only in
folders you trust (it asks the first time). For anything else, register
`compacks mcp` as a stdio MCP server. Gemini CLI can also install the extension:
`gemini extensions install https://github.com/abdvlrqhman/compacks`.

## Antigravity

`compacks init antigravity` registers the MCP server: in the desktop app's `~/.gemini/antigravity/mcp_config.json`, and through `agy mcp add` for the CLI. By hand: `agy mcp add compacks ~/.compacks/bin/compacks mcp`. Compacks reads Antigravity's step logs
(`~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl`; pass one with `--transcript`) and,
for sessions run through DevDash, DevDash's own transcripts. `search --all` covers both.

## Updating

Compacks updates itself from this repository's releases: at most once a day, at session start, in the background,
checksum-verified. `compacks update` does it now; `compacks update --check` only looks. `COMPACKS_NO_UPDATE=1` turns
the automatic check off. Installs owned by cargo are left to cargo.

## Uninstall

Restore the `*.compacks-backup` files `init` made (or delete the `compacks` entries from those configs), then remove
`~/.compacks`.
