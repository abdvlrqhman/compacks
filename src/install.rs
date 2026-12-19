//! `compacks init`: wire Compacks into the harnesses on this machine in one command.
//! Every file it changes is backed up once (`<file>.compacks-backup`) and merged, never replaced;
//! running it twice changes nothing.
use crate::store::home_dir;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn ok(msg: &str) {
    println!("  {} {}", crate::ui::cyan("✓"), crate::ui::text(msg));
}

fn note(msg: &str) {
    println!("  {}", crate::ui::muted(msg.trim_start()));
}

pub const AGENT_INSTRUCTIONS: &str = include_str!("../plugins/AGENT_INSTRUCTIONS.md");

pub const HARNESSES: [&str; 5] = ["claude", "codex", "gemini", "opencode", "cursor"];

/// How MCP configs should call us (run directly, no shell): `compacks` when it is on PATH, else this binary's
/// full path, with forward slashes (Windows accepts them everywhere).
fn exe() -> String {
    let on_path =
        std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(if cfg!(windows) { "compacks.exe" } else { "compacks" }).is_file()));
    if on_path {
        return "compacks".into();
    }
    std::env::current_exe().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| "compacks".into())
}

/// The same for a hook command, which a shell runs (on Windows Claude Code uses Git Bash, where backslashes vanish):
/// forward slashes, quoted when it has spaces.
pub fn shell_word(cmd: &str) -> String {
    let c = cmd.replace('\\', "/");
    if c.contains(' ') { format!("\"{c}\"") } else { c }
}

fn read_json(p: &Path) -> Result<Value, String> {
    match fs::read_to_string(p) {
        Ok(t) if !t.trim().is_empty() => {
            serde_json::from_str(&t).map_err(|e| format!("{} is not plain JSON ({e}); add Compacks by hand, see docs/install.md", p.display()))
        }
        _ => Ok(json!({})),
    }
}

fn write(p: &Path, data: &str, dry: bool) -> Result<(), String> {
    if dry {
        println!("--- would write {} ---\n{data}", p.display());
        return Ok(());
    }
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let backup = PathBuf::from(format!("{}.compacks-backup", p.display()));
    if p.exists() && !backup.exists() {
        fs::copy(p, &backup).map_err(|e| e.to_string())?;
    }
    fs::write(p, data).map_err(|e| e.to_string())
}

fn write_json(p: &Path, v: &Value, dry: bool) -> Result<(), String> {
    write(p, &(serde_json::to_string_pretty(v).unwrap() + "\n"), dry)
}

/// Claude Code (and Codex, whose hooks use the same shape): which events, matcher, timeout (s).
const HOOKS: [(&str, &str, u64); 4] = [("PreCompact", "", 90), ("SessionStart", "startup|clear|compact", 20), ("Stop", "", 20), ("SubagentStart", "", 20)];

/// Add Compacks' hooks, or repair ones an earlier install wrote (another path, Windows backslashes): any hook
/// command that runs `compacks … hook` is rewritten to `cmd`.
fn add_hooks(settings: &mut Value, cmd: &str) -> bool {
    let want = format!("{} hook", shell_word(cmd));
    let ours = |c: &str| c.contains("compacks") && c.trim_end().ends_with(" hook");
    let hooks = settings.as_object_mut().unwrap().entry("hooks").or_insert_with(|| json!({}));
    let mut changed = false;
    for (event, matcher, timeout) in HOOKS {
        let list = hooks.as_object_mut().unwrap().entry(event).or_insert_with(|| json!([]));
        let mut found = false;
        for h in list.as_array_mut().into_iter().flatten().flat_map(|g| g["hooks"].as_array_mut().into_iter().flatten()) {
            if h["command"].as_str().is_some_and(ours) {
                found = true;
                if h["command"] != json!(want) {
                    h["command"] = json!(want);
                    changed = true;
                }
            }
        }
        if !found {
            let mut group = json!({ "hooks": [{ "type": "command", "command": want, "timeout": timeout }] });
            if !matcher.is_empty() {
                group["matcher"] = json!(matcher);
            }
            if let Some(a) = list.as_array_mut() {
                a.push(group);
                changed = true;
            }
        }
    }
    changed
}

/// Run the `claude` CLI; on Windows through cmd, which also finds its `claude.cmd` shim.
fn claude(args: &[&str]) -> bool {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "claude"]);
        c
    } else {
        std::process::Command::new("claude")
    };
    c.args(args).output().is_ok_and(|o| o.status.success())
}

fn mcp_entry(cmd: &str) -> Value {
    json!({ "command": cmd, "args": ["mcp"] })
}

pub fn init(which: &[String], project: bool, dry: bool) -> Result<(), String> {
    let home = home_dir();
    let cwd = std::env::current_dir().unwrap_or_default();
    let cmd = exe();
    let detected: Vec<&str> = HARNESSES
        .iter()
        .copied()
        .filter(|h| match *h {
            "claude" => home.join(".claude").exists(),
            "codex" => home.join(".codex").exists(),
            "gemini" => home.join(".gemini").exists(),
            "opencode" => home.join(".config").join("opencode").exists() || home.join(".local").join("share").join("opencode").exists(),
            "cursor" => home.join(".cursor").exists(),
            _ => false,
        })
        .collect();
    let targets: Vec<&str> = if which.is_empty() || which.iter().any(|w| w == "all") { detected.clone() } else { which.iter().map(String::as_str).collect() };
    if targets.is_empty() {
        println!("No supported harness found. Name one: compacks init claude|codex|gemini|opencode|cursor");
    }
    for h in targets {
        match h {
            "claude" => {
                let settings_path = if project { cwd.join(".claude").join("settings.json") } else { home.join(".claude").join("settings.json") };
                let mut s = read_json(&settings_path)?;
                if add_hooks(&mut s, &cmd) {
                    write_json(&settings_path, &s, dry)?;
                    ok(&format!("Claude Code: hooks (PreCompact, SessionStart, Stop, SubagentStart) in {}", settings_path.display()));
                } else {
                    ok(&format!("Claude Code: hooks already in {}", settings_path.display()));
                }
                // MCP: project scope is a plain file; user scope belongs to the `claude` CLI.
                if project {
                    let p = cwd.join(".mcp.json");
                    let mut m = read_json(&p)?;
                    m.as_object_mut().unwrap().entry("mcpServers").or_insert_with(|| json!({}))["compacks"] = mcp_entry(&cmd);
                    write_json(&p, &m, dry)?;
                    ok(&format!("Claude Code: MCP server in {}", p.display()));
                } else if !dry && claude(&["mcp", "add", "--scope", "user", "compacks", "--", &cmd, "mcp"]) {
                    ok("Claude Code: MCP server added (user scope)");
                } else if !dry && claude(&["mcp", "get", "compacks"]) {
                    ok("Claude Code: MCP server already added");
                } else {
                    note(&format!("  Claude Code MCP: run `claude mcp add --scope user compacks -- {cmd} mcp`"));
                }
            }
            "codex" => {
                let p = home.join(".codex").join("config.toml");
                let cur = fs::read_to_string(&p).unwrap_or_default();
                if cur.contains("[mcp_servers.compacks]") {
                    ok(&format!("Codex: MCP server already in {}", p.display()));
                } else {
                    let block = format!("\n[mcp_servers.compacks]\ncommand = {}\nargs = [\"mcp\"]\n", json!(cmd));
                    write(&p, &(cur + &block), dry)?;
                    ok(&format!("Codex: MCP server in {}", p.display()));
                }
                note("  Codex hooks: install the plugin for automatic restore after compaction (see docs/install.md#codex)");
            }
            "gemini" | "cursor" => {
                let p = if h == "gemini" { home.join(".gemini").join("settings.json") } else { home.join(".cursor").join("mcp.json") };
                let mut m = read_json(&p)?;
                m.as_object_mut().unwrap().entry("mcpServers").or_insert_with(|| json!({}))["compacks"] = mcp_entry(&cmd);
                write_json(&p, &m, dry)?;
                ok(&format!("{}: MCP server in {}", if h == "gemini" { "Gemini CLI" } else { "Cursor" }, p.display()));
            }
            "opencode" => {
                let p = home.join(".config").join("opencode").join("opencode.json");
                let mut m = read_json(&p)?;
                // OpenCode 2.x: MCP servers live under mcp.servers (1.x put them straight under mcp).
                let mcp = m.as_object_mut().unwrap().entry("mcp").or_insert_with(|| json!({}));
                if let Some(o) = mcp.as_object_mut() {
                    o.remove("compacks"); // an entry an older Compacks wrote in the 1.x shape
                }
                mcp.as_object_mut().unwrap().entry("servers").or_insert_with(|| json!({}))["compacks"] = json!({ "type": "local", "command": [cmd, "mcp"] });
                // OpenCode has no compaction hook to restore from, so it gets standing instructions instead.
                let guide = crate::store::root().join("AGENT_INSTRUCTIONS.md");
                write(&guide, AGENT_INSTRUCTIONS, dry)?;
                let list = m.as_object_mut().unwrap().entry("instructions").or_insert_with(|| json!([]));
                let g = json!(guide.to_string_lossy());
                if let Some(a) = list.as_array_mut().filter(|a| !a.contains(&g)) {
                    a.push(g);
                }
                write_json(&p, &m, dry)?;
                ok(&format!("OpenCode: MCP server in {}", p.display()));
            }
            other => note(&format!("  unknown harness `{other}` (known: {})", HARNESSES.join(", "))),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hook_commands_survive_git_bash_and_old_entries_are_repaired() {
        assert_eq!(shell_word(r"C:\Users\abdvl\.compacks\bin\compacks.exe"), "C:/Users/abdvl/.compacks/bin/compacks.exe");
        assert_eq!(shell_word(r"C:\Users\Jane Doe\compacks.exe"), "\"C:/Users/Jane Doe/compacks.exe\"");
        let mut s = json!({ "hooks": { "SessionStart": [{ "matcher": "startup", "hooks": [{ "type": "command", "command": r"C:\Users\abdvl\.compacks\bin\compacks.exe hook" }] }],
                                       "Stop": [{ "hooks": [{ "type": "command", "command": "other-tool" }] }] } });
        assert!(add_hooks(&mut s, r"C:\Users\abdvl\.compacks\bin\compacks.exe"));
        let text = s.to_string();
        assert!(!text.contains(r"C:\\Users"), "old backslash entry rewritten: {text}");
        assert_eq!(s["hooks"]["SessionStart"][0]["hooks"].as_array().unwrap().len(), 1, "repaired in place, not duplicated");
        assert!(text.contains("other-tool"), "other hooks kept");
        assert!(!add_hooks(&mut s, r"C:\Users\abdvl\.compacks\bin\compacks.exe"), "second run changes nothing");
    }
}
