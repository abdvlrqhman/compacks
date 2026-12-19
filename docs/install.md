# Install

One command installs the binary and wires every agent it finds:

```sh
curl -fsSL https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.sh | sh      # macOS, Linux
irm https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.ps1 | iex           # Windows
```

Or get the binary any other way (`npx compacks`, `cargo install --git https://github.com/abdvlrqhman/compacks`, a release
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

`compacks init codex` adds the MCP server to `~/.codex/config.toml`. For automatic restore after a compaction,
install the plugin, which brings the same lifecycle hooks as Claude Code:

```sh
codex plugin marketplace add abdvlrqhman/compacks
codex plugin add compacks@compacks
```

Then open `/hooks` in Codex once to review and trust them.

## OpenCode

`compacks init opencode` adds the MCP server to `~/.config/opencode/opencode.json` and a short standing instruction
(call `compacks_pack` after a compaction, pin rules and decisions, add a handoff brief when delegating). Compacks
reads OpenCode sessions through `opencode session export`.

## Gemini CLI, Cursor, Goose, any MCP client

`compacks init gemini` / `compacks init cursor` add the MCP server. For anything else, register
`compacks mcp` as a stdio MCP server. Gemini CLI can also install the extension:
`gemini extensions install https://github.com/abdvlrqhman/compacks`.

## Antigravity

Register the MCP server: `agy mcp add compacks compacks mcp`. Compacks reads Antigravity's step logs
(`~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl`; pass one with `--transcript`) and,
for sessions run through DevDash, DevDash's own transcripts. `search --all` covers both.

## Updating

Compacks updates itself from this repository's releases: at most once a day, at session start, in the background,
checksum-verified. `compacks update` does it now; `compacks update --check` only looks. `COMPACKS_NO_UPDATE=1` turns
the automatic check off. Installs owned by cargo are left to cargo.

## Uninstall

Restore the `*.compacks-backup` files `init` made (or delete the `compacks` entries from those configs), then remove
`~/.compacks`.
