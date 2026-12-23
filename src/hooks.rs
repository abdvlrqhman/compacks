//! `compacks hook`: one entry point for the lifecycle hooks of Claude Code and Codex (same JSON on stdin,
//! same JSON on stdout). It never blocks the harness: on any error it prints nothing and exits 0.
//!
//! - `PreCompact`: snapshot the pack before the harness compacts (and optionally distill it).
//! - `SessionStart` (source `compact`) / `PostCompact`: read the harness's fresh summary, and inject only
//!   what it left out (repair, not replace).
//! - `SessionStart` (startup / clear): inject the project's pinned memory from earlier sessions.
//! - `Stop`: keep the pack warm after every turn; every N events, distill in the background.
//! - `SubagentStart`: give the subagent the parent's rules, pins, decisions and dead ends.
use crate::model::*;
use crate::render::{self, Options};
use crate::{store, verify};
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};

fn env_num(k: &str, d: usize) -> usize {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

pub fn run() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    // The hooks of a model command `distill` started: that session is Compacks' own, not the user's.
    if std::env::var_os(crate::distill::DISTILLING).is_some() {
        return;
    }
    let r = std::panic::catch_unwind(|| handle(&input)).unwrap_or_else(|_| Err("internal error in a hook (please report it)".into()));
    match r {
        Ok(Some(out)) => println!("{out}"),
        Ok(None) => {}
        Err(e) => log(&e),
    }
}

fn log(msg: &str) {
    use std::io::Write;
    let p = store::root().join("hooks.log");
    let _ = std::fs::create_dir_all(store::root());
    // Started over at 256 KB: it is for finding out what just went wrong.
    let small = std::fs::metadata(&p).map_or(true, |m| m.len() < 256 * 1024);
    if let Ok(mut f) = store::open_private(&p, small) {
        let _ = writeln!(f, "{}", crate::redact::redact(msg));
        store::private(&p);
    }
}

fn context(event: &str, text: String) -> String {
    json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": text } }).to_string()
}

pub fn handle(input: &str) -> Result<Option<String>, String> {
    let v: Value = serde_json::from_str(input).map_err(|e| format!("hook input is not JSON: {e}"))?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    let event = s("hook_event_name");
    let cwd = PathBuf::from(if s("cwd").is_empty() { "." } else { s("cwd") });
    // Guess only when the harness names no transcript: a named one that isn't written yet must not become another
    // session's.
    let transcript = match s("transcript_path") {
        "" => store::find_transcript(&cwd),
        t => Some(PathBuf::from(t)).filter(|p| p.exists()),
    };
    let budget = env_num("COMPACKS_BUDGET", 3000);
    if event == "SessionStart" {
        crate::update::maybe_background();
    }

    match (event, s("source")) {
        ("SessionStart", "startup" | "clear" | "") => {
            // Project pins, plus where the last session in this project left off: its goal and what was still open.
            let mut items = store::pins(&cwd, None);
            let sid = Some(s("session_id")).filter(|x| !x.is_empty());
            if let Some(last) = store::last_pack(&cwd, sid) {
                let left: Vec<Item> = last
                    .items
                    .into_iter()
                    .filter(|i| {
                        // (Its pins are not repeated: the project's current ones are above, and a retired one must stay gone.)
                        i.status == Status::Active
                            && i.source != Source::Pin
                            && !items.iter().any(|p| p.id == i.id)
                            && matches!(i.kind, Kind::Goal | Kind::Task | Kind::Error | Kind::Delegation | Kind::DeadEnd | Kind::Decision)
                    })
                    .map(|mut i| {
                        i.weight -= 10;
                        i.detail = Some(format!("last session{}", i.detail.map(|d| format!(" · {d}")).unwrap_or_default()));
                        i
                    })
                    .collect();
                items.extend(left);
            }
            if items.is_empty() {
                return Ok(None);
            }
            let pack = Pack { v: PACK_VERSION, harness: "memory".into(), items, ..Default::default() };
            let text = render::render(&pack, &Options { budget: budget.min(1500), ..Default::default() }).replacen(
                "Your context was compacted. Below is the working state, read straight from the transcript",
                "Memory from earlier sessions in this project (Compacks): pinned rules and decisions, and what the last session left open",
                1,
            );
            Ok(Some(context("SessionStart", text)))
        }
        ("SessionStart", "compact") | ("PostCompact", _) => {
            let path = transcript.ok_or("no transcript")?;
            let (pack, t) = crate::build(&path, None)?;
            store::save_pack(&pack)?;
            changed(&pack);
            let summary = t.events.iter().rev().find_map(|e| if let EventKind::Summary(s) = &e.kind { Some(s.clone()) } else { None });
            let text = render::render(&pack, &Options { budget, missing_from: summary.as_deref(), ..Default::default() });
            if let Some(sum) = &summary {
                let r = verify::verify(&pack, sum, None);
                log(&format!("{event}: harness summary kept {}/{} required items; injected the rest", r.kept, r.required));
            }
            Ok(Some(context(if event == "PostCompact" { "PostCompact" } else { "SessionStart" }, text)))
        }
        ("PreCompact", _) => {
            let path = transcript.ok_or("no transcript")?;
            let (mut pack, t) = crate::build(&path, None)?;
            if std::env::var("COMPACKS_DISTILL_ON_COMPACT").is_ok_and(|v| v == "1") {
                if let Ok(cmd) = std::env::var("COMPACKS_LLM") {
                    // The model is a bonus: when it fails, the pack is saved all the same.
                    let prompt = crate::distill::prompt(&pack, &crate::distill::recent_text(&t.events, 40_000));
                    let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
                    let done = crate::distill::run(&cmd, &prompt, std::time::Duration::from_secs(50)).and_then(|r| crate::distill::apply(&mut pack, &r, &src));
                    if let Err(e) = done {
                        log(&format!("distill: {e}"));
                    }
                }
            }
            store::save_pack(&pack)?;
            changed(&pack);
            Ok(None)
        }
        ("Stop", _) => {
            let path = transcript.ok_or("no transcript")?;
            let (pack, _) = crate::build(&path, None)?;
            store::save_pack(&pack)?;
            changed(&pack);
            maybe_distill_in_background(&pack, &path);
            Ok(None)
        }
        ("SubagentStart", _) => {
            let pack = match transcript {
                Some(p) => crate::build(&p, None)?.0,
                None => Pack { v: PACK_VERSION, harness: "memory".into(), items: store::pins(&cwd, None), ..Default::default() },
            };
            let task = [s("agent_type"), s("description"), s("prompt")].join(" ");
            let brief = crate::handoff(&pack, task.trim(), env_num("COMPACKS_HANDOFF_BUDGET", 1500));
            if pack.items.iter().any(|i| i.must_keep() || matches!(i.kind, Kind::Decision | Kind::DeadEnd)) {
                Ok(Some(context("SubagentStart", brief)))
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    }
}

/// Every `COMPACKS_DISTILL_EVERY` new events (default 80), refresh the model half in a detached
/// process so the next compaction finds a ready pack ("sleep-time" upkeep). Only with `COMPACKS_LLM` set.
fn maybe_distill_in_background(pack: &Pack, transcript: &Path) {
    if std::env::var("COMPACKS_LLM").is_err() {
        return;
    }
    let mark = store::root().join("sessions").join(store::session_key(pack)).join("distilled_at");
    let last: usize = std::fs::read_to_string(&mark).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    if pack.stats.events < last + env_num("COMPACKS_DISTILL_EVERY", 80) {
        return;
    }
    let _ = store::write_atomic(&mark, &pack.stats.events.to_string());
    if let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me)
            .args(["distill", &transcript.to_string_lossy(), "--quiet"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

/// Pins the user's newer words replaced: stored, so later sessions and delegated agents start from the latest.
fn changed(pack: &Pack) {
    for (old, new) in crate::supersede::persist(pack) {
        log(&format!("pin updated: “{old}” → “{new}”"));
    }
}
