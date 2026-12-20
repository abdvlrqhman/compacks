# Install Compacks: instructions for an AI agent

You are an AI coding agent, and your user asked you to install Compacks on this machine by giving you this file. Follow
these steps in order, run the commands yourself, and report back at the end. Compacks keeps an agent's working state
(rules, decisions, files, errors, delegated work) through context compactions. It is one small binary, plus hooks and an
MCP server in the user's agents. Source: https://github.com/abdvlrqhman/compacks

## What installing changes

Tell the user this in one or two sentences before step 2:

- One binary goes in `~/.compacks/bin` (Windows: `%USERPROFILE%\.compacks\bin`), and that folder is added to the user's
  PATH (a line in the shell's startup file; on Windows, the user PATH in the registry). No admin rights, no sudo.
- `compacks init` finds the agents installed here (Claude Code, Codex, OpenCode, Gemini CLI, Cursor, Antigravity) and adds Compacks
  to each one's config. Every file it touches is merged, never replaced, and backed up once as `<file>.compacks-backup`.
- From then on it updates itself from GitHub releases, at most once a day, checksum-verified (`COMPACKS_NO_UPDATE=1`
  turns that off).

## 1. Check what is there

```sh
compacks --version
```

If that prints a version, Compacks is already installed: skip to step 3 (running `init` again repairs and updates the
wiring). Otherwise find the operating system: `uname -s` (Linux, Darwin), or on Windows `$env:OS` in PowerShell.

## 2. Install

macOS or Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.sh | sh
```

Windows, from PowerShell (or from any shell through `powershell`):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://raw.githubusercontent.com/abdvlrqhman/compacks/main/install.ps1 | iex"
```

The installer downloads the release for this platform, adds the folder to PATH, and runs `compacks init`. Keep its
output: step 4 reports from it. If the user wants to read the script first, fetch the same URL without piping it into a
shell. With Rust instead: `cargo install --git https://github.com/abdvlrqhman/compacks`, then `compacks init`.

If your sandbox blocks network access or writing outside the project, don't work around it: give the user the
command above to run themselves, and continue from step 3 once they have.

## 3. Verify

Your current shell does not have the new PATH yet, so call the binary by its full path:

```sh
~/.compacks/bin/compacks --version          # Windows: & "$env:USERPROFILE\.compacks\bin\compacks.exe" --version
~/.compacks/bin/compacks init --dry-run     # each agent found and whether it is wired; changes nothing
```

Each `✓` line is an agent that is wired ("already in" once done). A line without `✓` is a step `init` couldn't do
itself and prints for you to do, for example `claude mcp add --scope user compacks -- … mcp` when the `claude` command
isn't reachable, or the Codex plugin for automatic restore after compaction (`codex plugin marketplace add
abdvlrqhman/compacks`, then `codex plugin add compacks@compacks`). Do those, then run the dry run again. For one agent
only: `~/.compacks/bin/compacks init <agent>` (claude, codex, gemini, opencode, cursor).

## 4. Wire yourself too

You, the agent reading this, must end up with Compacks as well: the user gave you this file so you would have it.
Find your own harness in the `init` output. If it has a `✓`, you're done; otherwise:

- If it is one `init` knows (claude, codex, gemini, opencode, cursor, antigravity), run
  `~/.compacks/bin/compacks init <that one>`.
- If it isn't, add Compacks to your own MCP configuration the way your harness documents it: a stdio server named
  `compacks`, command the full path of the binary (`~/.compacks/bin/compacks`, on Windows
  `C:/Users/<user>/.compacks/bin/compacks.exe`, forward slashes), arguments `["mcp"]`. Merge it into the existing
  file, don't replace the file, and keep a copy of the file as it was.

MCP servers load when a session starts, so the Compacks tools (`compacks_pack`, `compacks_search`, `compacks_pin`, …)
appear in your next session, not this one. Say so in your report.

Two optional extras the user may want (ask first, don't do them unasked):

- Claude Code plugin, instead of `init`'s hooks: `/plugin marketplace add abdvlrqhman/compacks`, then
  `/plugin install compacks@compacks`.
- How much their own past compactions lost: `~/.compacks/bin/compacks report` (numbers only, reads local transcripts).

## 5. Report

Tell the user, briefly:

1. The version installed, and which agents are now wired (from step 3), yourself included (step 4).
2. Which config files changed. Each one that existed before has a `.compacks-backup` copy; new ones have none.
3. That hooks and MCP servers load when a session starts: they should restart their agents, and open a new terminal
   for `compacks` to be on PATH.
4. How to undo it: restore the `*.compacks-backup` files (or delete the `compacks` entries), then delete `~/.compacks`.

## Rules for you

- Don't edit agent configs by hand when `compacks init` can do it; `init` merges, backs up and repairs.
- Don't use sudo or admin rights; nothing here needs them.
- Never print, copy or send tokens or credentials. Compacks needs none for public releases.
- If a command fails, show the user the exact output and stop. Don't guess at fixes outside these steps.
