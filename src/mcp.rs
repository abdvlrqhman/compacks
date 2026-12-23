//! `compacks mcp`: a Model Context Protocol server over stdio (JSON-RPC 2.0, one message per line).
//! Works in any harness that speaks MCP: Claude Code, Codex, Gemini CLI, OpenCode, Cursor, Goose, ...
use crate::model::*;
use crate::render::{self, Options};
use crate::store;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn tools() -> Value {
    let s = |props: Value, req: &[&str]| json!({ "type": "object", "properties": props, "required": req });
    json!([
        { "name": "compacks_pack", "description": "Your working state from this session's full transcript: the user's rules (verbatim), goal, decisions, dead ends, delegated work, plan, files, open errors, exact ids. Call it after a compaction, or whenever you are unsure what was already decided or tried.",
          "inputSchema": s(json!({ "budget": { "type": "integer", "description": "Max tokens (default 4000)" } }), &[]) },
        { "name": "compacks_search", "description": "Search the full session transcript, including everything compaction removed. All words must match. Returns event numbers ‹n› with snippets.",
          "inputSchema": s(json!({ "query": { "type": "string" }, "limit": { "type": "integer" }, "all": { "type": "boolean", "description": "Search every earlier session of this project too" }, "max_ms": { "type": "integer", "description": "Time budget for all:true (default 20000); partial results past it" } }), &["query"]) },
        { "name": "compacks_expand", "description": "The exact original text of transcript event ‹n› (from a pack or a search), optionally with neighbours; or of an archive entry by its id (search results marked archive:).",
          "inputSchema": s(json!({ "n": { "type": "integer" }, "around": { "type": "integer", "description": "Events on each side (default 0)" }, "id": { "type": "string", "description": "An archive entry's id instead of n" } }), &[]) },
        { "name": "compacks_pin", "description": "Pin something that must survive every compaction: a rule the user set, a decision and why, a dead end and why it failed, a fact. Scope 'project' (default) reaches every future session in this project; 'session' only this one. A pin that changes an earlier one (a new value, 'X instead of Y') replaces it automatically; the reply says what it replaced or found similar.",
          "inputSchema": s(json!({ "kind": { "type": "string", "enum": ["constraint", "decision", "dead_end", "note", "task", "id"] }, "text": { "type": "string" }, "why": { "type": "string" }, "scope": { "type": "string", "enum": ["project", "session"] }, "replaces": { "type": "string", "description": "id or exact text of an earlier pin this one replaces" } }), &["kind", "text"]) },
        { "name": "compacks_handoff", "description": "A brief to paste into a task you delegate to another agent: the user's rules, pins, decisions, dead ends, and the files/errors/ids related to the task.",
          "inputSchema": s(json!({ "task": { "type": "string" }, "budget": { "type": "integer" } }), &["task"]) },
        { "name": "compacks_verify", "description": "Check a summary or handoff you wrote: which required facts (rules, goal, changed files, open errors, running delegations, plan) it is missing, and any file paths it invented.",
          "inputSchema": s(json!({ "text": { "type": "string" } }), &["text"]) }
    ])
}

fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}

fn session() -> Result<(Pack, crate::adapters::Transcript), String> {
    let path = std::env::var_os("COMPACKS_TRANSCRIPT")
        .map(PathBuf::from)
        .or_else(|| store::find_transcript(&cwd()))
        .ok_or("no transcript found for this folder (set COMPACKS_TRANSCRIPT)")?;
    crate::build(&path, None)
}

fn call(name: &str, a: &Value) -> Result<String, String> {
    let num = |k: &str, d: u64| a.get(k).and_then(Value::as_u64).unwrap_or(d) as usize;
    let st = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("");
    match name {
        "compacks_pack" => {
            let (pack, _) = session()?;
            store::save_pack(&pack)?;
            Ok(render::render(&pack, &Options { budget: num("budget", 4000), ..Default::default() }))
        }
        "compacks_search" => {
            if a.get("all").and_then(Value::as_bool) == Some(true) {
                // MCP callers are usually killed at around a minute: answer within 20 s by default.
                return Ok(crate::search_all(&cwd(), st("query"), num("limit", 12), Some(std::time::Duration::from_millis(num("max_ms", 20_000) as u64))));
            }
            let (_, t) = session()?;
            let hits = crate::search(&t.events, st("query"), num("limit", 12));
            Ok(if hits.is_empty() {
                "no matches".into()
            } else {
                hits.iter().map(|h| format!("‹{}› {}: {}", h.n, h.label, h.snippet)).collect::<Vec<_>>().join("\n")
            })
        }
        "compacks_expand" => {
            if let Some(id) = a.get("id").and_then(Value::as_str) {
                return crate::archive::get(&cwd(), id).map(|e| crate::archive::show(&e)).ok_or_else(|| format!("no archive entry {id}"));
            }
            let (_, t) = session()?;
            Ok(crate::expand(&t.events, num("n", 0), num("around", 0)))
        }
        "compacks_pin" => {
            let kind = Kind::parse(st("kind")).ok_or("unknown kind")?;
            if st("text").trim().is_empty() {
                return Err("text is empty".into());
            }
            let mut item = Item::new(kind, one_line(st("text"))).detail(st("why")).source(Source::Pin).weight(95);
            let here = session().ok();
            let key = here.as_ref().map(|(p, _)| store::session_key(p));
            if let (Some(k), Some((_, t))) = (&key, &here) {
                item.from = Some(format!("{k}#{}", t.events.len())); // what the user says after this is newer
            }
            let scope = if st("scope") == "session" { store::Scope::Session } else { store::Scope::Project };
            let done = crate::pin(&cwd(), key.as_deref(), scope, &item, Some(st("replaces")))?;
            let mut out = format!("pinned ({}, {}): {}", st("kind"), if scope == store::Scope::Session { "session" } else { "project" }, done.stored.text);
            for r in &done.retired {
                out.push_str(&format!("\nreplaced (kept as history): {}", r.text));
            }
            for m in &done.similar {
                out.push_str(&format!("\nsimilar earlier pin, kept: {} [{}] (pin again with replaces={} if this one replaces it)", m.text, m.id, m.id));
            }
            Ok(out)
        }
        "compacks_handoff" => {
            let pack = match session() {
                Ok((p, _)) => p,
                Err(_) => Pack { v: PACK_VERSION, harness: "memory".into(), items: store::pins(&cwd(), None), ..Default::default() },
            };
            Ok(crate::handoff(&pack, st("task"), num("budget", 2000)))
        }
        "compacks_verify" => {
            let (pack, t) = session()?;
            let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
            serde_json::to_string_pretty(&crate::verify::verify(&pack, st("text"), Some(&src))).map_err(|e| e.to_string())
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

pub fn respond(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "compacks", "version": VERSION },
            "instructions": "Compacks keeps your working state across context compactions. After a compaction, or when unsure what was decided or tried, call compacks_pack. Pin rules, decisions and dead ends with compacks_pin. Before delegating, add compacks_handoff's brief to the task."
        }),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let p = &msg["params"];
            // A bug in one call must not end the server: the agent would lose every tool for the rest of the session.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| call(p["name"].as_str().unwrap_or(""), &p["arguments"])));
            match r.unwrap_or_else(|_| Err("compacks: internal error on this call (please report it); the other tools still work".into())) {
                Ok(t) => json!({ "content": [{ "type": "text", "text": t }] }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            }
        }
        "ping" => json!({}),
        _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("method not found: {method}") } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub fn run() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let r: Vec<Value> = batch.iter().filter_map(respond).collect();
                if r.is_empty() { None } else { Some(Value::Array(r)) }
            }
            Ok(m) => respond(&m),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } })),
        };
        if let Some(r) = reply {
            let _ = writeln!(out, "{r}");
            let _ = out.flush();
        }
    }
}
