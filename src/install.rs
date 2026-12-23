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

pub const HARNESSES: [&str; 6] = ["claude", "codex", "gemini", "opencode", "cursor", "antigravity"];

/// How hooks and MCP configs call us: always an absolute path, never a bare `compacks`. The PATH `init` runs with says
/// nothing about the PATH a harness starts hooks and MCP servers with later (an app or terminal opened before the PATH
/// change). The installed copy in ~/.compacks/bin wins over a dev build or a download elsewhere. Forward slashes:
/// Windows accepts them everywhere, and Git Bash eats backslashes.
fn exe() -> String {
    let installed = home_dir().join(".compacks").join("bin").join(if cfg!(windows) { "compacks.exe" } else { "compacks" });
    let p = if installed.is_file() { installed } else { std::env::current_exe().unwrap_or(installed) };
    p.to_string_lossy().replace('\\', "/")
}

/// A command an older Compacks wrote with the bare name, which fails when the harness's PATH lacks our folder.
fn bare(c: &str) -> bool {
    matches!(c.split_whitespace().next(), Some("compacks" | "compacks.exe"))
}

/// `[mcp_servers.compacks]` in Codex's config.toml pointed at `cmd`, or None when it already is (or isn't there).
fn codex_fix(cur: &str, cmd: &str) -> Option<String> {
    let at = cur.find("[mcp_servers.compacks]")?;
    // Its own table only: the next `command` may belong to another server.
    let end = cur[at..].find("\n[").map_or(cur.len(), |i| at + i);
    let line = cur[at..end].lines().find(|l| l.trim_start().starts_with("command"))?;
    let want = format!("command = {}", json!(cmd));
    (line.trim() != want).then(|| format!("{}{}{}", &cur[..at], cur[at..end].replacen(line, &want, 1), &cur[end..]))
}

/// Point entries an older Compacks wrote with a bare `compacks` at the absolute path. `compacks update` (and so the
/// daily self-update) runs this; it only rewrites our own existing entries and adds nothing.
pub fn repair() -> Vec<String> {
    let home = home_dir();
    let cmd = exe();
    let mut fixed = vec![];
    let claude_settings = home.join(".claude").join("settings.json");
    if let Ok(mut s) = read_json(&claude_settings) {
        let hooks = s["hooks"].as_object().into_iter().flat_map(|o| o.values()).filter_map(Value::as_array).flatten();
        let has_bare =
            hooks.flat_map(|g| g["hooks"].as_array().into_iter().flatten()).any(|h| h["command"].as_str().is_some_and(|c| bare(c) && c.ends_with(" hook")));
        if has_bare && add_hooks(&mut s, &cmd) && write_json(&claude_settings, &s, false).is_ok() {
            fixed.push(format!("Claude Code hooks in {}", claude_settings.display()));
        }
    }
    let user_mcp = read_json(&home.join(".claude.json")).unwrap_or_default();
    if user_mcp["mcpServers"]["compacks"]["command"].as_str().is_some_and(bare)
        && claude(&["mcp", "remove", "--scope", "user", "compacks"])
        && claude(&["mcp", "add", "--scope", "user", "compacks", "--", &cmd, "mcp"])
    {
        fixed.push("Claude Code MCP server (user scope)".into());
    }
    let codex = home.join(".codex").join("config.toml");
    if let Some(next) = fs::read_to_string(&codex).ok().filter(|t| t.contains("command = \"compacks")).and_then(|t| codex_fix(&t, &cmd)) {
        if write(&codex, &next, false).is_ok() {
            fixed.push(format!("Codex MCP server in {}", codex.display()));
        }
    }
    for p in [home.join(".gemini").join("settings.json"), home.join(".cursor").join("mcp.json"), home.join(".config").join("opencode").join("opencode.json")] {
        let Ok(mut m) = read_json(&p) else { continue };
        let mut hit = false;
        for ptr in ["/mcpServers/compacks/command", "/mcp/servers/compacks/command/0"] {
            if let Some(c) = m.pointer_mut(ptr).filter(|c| c.as_str().is_some_and(bare)) {
                *c = json!(cmd);
                hit = true;
            }
        }
        if hit && write_json(&p, &m, false).is_ok() {
            fixed.push(format!("MCP server in {}", p.display()));
        }
    }
    fixed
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
        // Only a missing or empty file starts fresh: one that can't be read must not be replaced.
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("cannot read {} ({e}); left as it is", p.display())),
        _ => Ok(json!({})),
    }
    .and_then(|v: Value| if v.is_object() { Ok(v) } else { Err(format!("{} is not a JSON object; left as it is", p.display())) })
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
        let Some(hooks) = hooks.as_object_mut() else { return false };
        let list = hooks.entry(event).or_insert_with(|| json!([]));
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

/// Run an agent's CLI (`claude`, `agy`); on Windows through cmd, which also finds `.cmd` shims.
fn cli(name: &str, args: &[&str]) -> bool {
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", name]);
        c
    } else {
        std::process::Command::new(name)
    };
    c.args(args).output().is_ok_and(|o| o.status.success())
}

fn claude(args: &[&str]) -> bool {
    cli("claude", args)
}

fn odd(p: &Path) -> String {
    format!("{} has an unexpected shape; add Compacks by hand, see docs/install.md", p.display())
}

fn mcp_entry(cmd: &str) -> Value {
    json!({ "command": cmd, "args": ["mcp"] })
}

pub fn init(which: &[String], project: bool, dry: bool) -> Result<(), String> {
    let home = home_dir();
    let detected: Vec<&str> = HARNESSES
        .iter()
        .copied()
        .filter(|h| match *h {
            "claude" => home.join(".claude").exists(),
            "codex" => home.join(".codex").exists(),
            "gemini" => home.join(".gemini").exists(),
            "opencode" => home.join(".config").join("opencode").exists() || home.join(".local").join("share").join("opencode").exists(),
            "cursor" => home.join(".cursor").exists(),
            "antigravity" => home.join(".gemini").join("antigravity").exists() || home.join(".gemini").join("antigravity-cli").exists(),
            _ => false,
        })
        .collect();
    let targets: Vec<&str> = if which.is_empty() || which.iter().any(|w| w == "all") { detected.clone() } else { which.iter().map(String::as_str).collect() };
    if targets.is_empty() {
        println!("No supported harness found. Name one: compacks init claude|codex|gemini|opencode|cursor|antigravity");
    }
    // One agent's unreadable config must not keep the others from being wired.
    let failed: Vec<String> = targets.into_iter().filter_map(|h| wire(h, project, dry).err()).collect();
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n  ")) }
}

/// Wire one harness.
fn wire(h: &str, project: bool, dry: bool) -> Result<(), String> {
    let (home, cwd, cmd) = (home_dir(), std::env::current_dir().unwrap_or_default(), exe());
    {
        match h {
            "claude" => {
                let settings_path = if project { cwd.join(".claude").join("settings.json") } else { home.join(".claude").join("settings.json") };
                let mut s = read_json(&settings_path)?;
                if s["enabledPlugins"]["compacks@compacks"] == json!(true) {
                    // Both would inject every restore twice.
                    ok("Claude Code: the Compacks plugin is on and brings its own hooks and MCP server");
                    return Ok(());
                }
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
                    m.as_object_mut()
                        .unwrap()
                        .entry("mcpServers")
                        .or_insert_with(|| json!({}))
                        .as_object_mut()
                        .ok_or_else(|| odd(&p))?
                        .insert("compacks".into(), mcp_entry(&cmd));
                    write_json(&p, &m, dry)?;
                    ok(&format!("Claude Code: MCP server in {}", p.display()));
                } else if !dry && {
                    // An older entry with the bare name: replace it, since `mcp add` won't overwrite.
                    if read_json(&home.join(".claude.json")).unwrap_or_default()["mcpServers"]["compacks"]["command"].as_str().is_some_and(bare) {
                        claude(&["mcp", "remove", "--scope", "user", "compacks"]);
                    }
                    claude(&["mcp", "add", "--scope", "user", "compacks", "--", &cmd, "mcp"])
                } {
                    ok("Claude Code: MCP server added (user scope)");
                } else if !dry && claude(&["mcp", "get", "compacks"]) {
                    ok("Claude Code: MCP server already added");
                } else {
                    note(&format!("  Claude Code MCP: run `claude mcp add --scope user compacks -- {cmd} mcp`"));
                }
            }
            "codex" => {
                let p = home.join(".codex").join("config.toml");
                let cur = match fs::read_to_string(&p) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("cannot read {} ({e}); left as it is", p.display())),
                    r => r.unwrap_or_default(),
                };
                if let Some(next) = codex_fix(&cur, &cmd) {
                    write(&p, &next, dry)?;
                    ok(&format!("Codex: MCP server updated in {}", p.display()));
                } else if cur.contains("[mcp_servers.compacks]") {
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
                m.as_object_mut()
                    .unwrap()
                    .entry("mcpServers")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or_else(|| odd(&p))?
                    .insert("compacks".into(), mcp_entry(&cmd));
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
                mcp.as_object_mut().ok_or_else(|| odd(&p))?.entry("servers").or_insert_with(|| json!({}))["compacks"] =
                    json!({ "type": "local", "command": [cmd, "mcp"] });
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
            "antigravity" => {
                // The desktop app reads ~/.gemini/antigravity/mcp_config.json; the CLI (`agy`) keeps its own and has `agy mcp add`.
                let app = home.join(".gemini").join("antigravity");
                let mut done = false;
                if app.exists() {
                    let p = app.join("mcp_config.json");
                    let mut m = read_json(&p)?;
                    m.as_object_mut()
                        .unwrap()
                        .entry("mcpServers")
                        .or_insert_with(|| json!({}))
                        .as_object_mut()
                        .ok_or_else(|| odd(&p))?
                        .insert("compacks".into(), mcp_entry(&cmd));
                    write_json(&p, &m, dry)?;
                    ok(&format!("Antigravity: MCP server in {}", p.display()));
                    done = true;
                }
                if !dry && cli("agy", &["mcp", "add", "compacks", &cmd, "mcp"]) {
                    ok("Antigravity CLI: MCP server added (agy mcp add)");
                    done = true;
                }
                if !done {
                    note(&format!("  Antigravity: run `agy mcp add compacks {cmd} mcp`, or add it in the app's MCP settings"));
                }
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

    #[test]
    fn bare_commands_are_repointed_to_the_full_path() {
        assert!(exe().contains('/'), "never the bare name, even with compacks on PATH: {}", exe());
        let mut s = json!({ "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "compacks hook" }] }] } });
        assert!(add_hooks(&mut s, "C:/Users/abdvl/.compacks/bin/compacks.exe"));
        assert_eq!(s["hooks"]["Stop"][0]["hooks"][0]["command"], "C:/Users/abdvl/.compacks/bin/compacks.exe hook");
        assert!(bare("compacks hook") && bare("compacks.exe mcp") && !bare("sh \"${CLAUDE_PLUGIN_ROOT}/bin/compacks-run\" hook"));
        let toml = "[x]\na = 1\n\n[mcp_servers.compacks]\ncommand = \"compacks\"\nargs = [\"mcp\"]\n";
        let fixed = codex_fix(toml, "/home/u/.compacks/bin/compacks").unwrap();
        assert!(fixed.contains("command = \"/home/u/.compacks/bin/compacks\"") && fixed.contains("[x]\na = 1"));
        assert!(codex_fix(&fixed, "/home/u/.compacks/bin/compacks").is_none(), "second run changes nothing");
    }

    #[test]
    fn unreadable_configs_and_other_servers_are_left_alone() {
        let p = std::env::temp_dir().join(format!("compacks-install-{}.json", std::process::id()));
        for bad in [&b"{\"model\":\"opus\",\"x\":\"\xff\"}"[..], b"[]", b"{ /* note */ }"] {
            fs::write(&p, bad).unwrap();
            assert!(read_json(&p).is_err(), "must not start fresh over {:?}", String::from_utf8_lossy(bad));
        }
        fs::remove_file(&p).unwrap();
        assert_eq!(read_json(&p).unwrap(), json!({}), "a missing file starts fresh");
        // Our table has no command: the next server's is not ours to change.
        let toml = "[mcp_servers.compacks]\nurl = \"http://x\"\n\n[mcp_servers.other]\ncommand = \"other\"\n";
        assert!(codex_fix(toml, "/bin/compacks").is_none());
    }
}
