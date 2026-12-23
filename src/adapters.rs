//! Readers that turn each harness's transcript into the same `Event` stream.
//! Claude Code `.jsonl` (also DevDash's ACP transcripts, which are Claude-shaped), Codex CLI rollouts,
//! and plain message arrays (OpenAI chat / Responses, Anthropic Messages) for everything else.
use crate::model::{Event, EventKind};
use regex_lite::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Claude,
    Codex,
    /// `opencode session export <id>` JSON.
    OpenCode,
    /// Antigravity's step log (`brain/<id>/.system_generated/logs/transcript.jsonl`).
    Antigravity,
    Messages,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Claude => "claude-code",
            Format::Codex => "codex",
            Format::OpenCode => "opencode",
            Format::Antigravity => "antigravity",
            Format::Messages => "messages",
        }
    }
    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "claude" | "claude-code" | "devdash" => Some(Format::Claude),
            "codex" => Some(Format::Codex),
            "opencode" => Some(Format::OpenCode),
            "antigravity" | "agy" => Some(Format::Antigravity),
            "messages" | "openai" | "anthropic" => Some(Format::Messages),
            _ => None,
        }
    }
}

pub struct Transcript {
    pub format: Format,
    pub events: Vec<Event>,
    /// Size of the source in bytes (for stats).
    pub bytes: usize,
}

/// Tool output kept per event. Longer output is cut here so huge transcripts stay light in memory.
const MAX_OUTPUT: usize = 32 * 1024;

fn cap(mut s: String) -> String {
    if s.len() > MAX_OUTPUT {
        let mut at = MAX_OUTPUT;
        while !s.is_char_boundary(at) {
            at -= 1;
        }
        let total = s.len();
        s.truncate(at);
        s.push_str(&format!("\n… [{} more bytes]", total - at));
    }
    s
}

/// Read a transcript file. JSONL formats are streamed line by line.
pub fn load(path: &Path, format: Option<Format>) -> Result<Transcript, String> {
    load_filtered(path, format, &|_| true)
}

/// Like `load`, but JSONL lines for which `keep` is false are skipped before parsing (search across many
/// large transcripts only needs the lines that could match).
pub fn load_filtered(path: &Path, format: Option<Format>, keep: &dyn Fn(&str) -> bool) -> Result<Transcript, String> {
    use std::io::{BufReader, Read};
    let err = |e: std::io::Error| format!("cannot read {}: {e}", path.display());
    if path.as_os_str() == "-" {
        let mut raw = String::new();
        std::io::stdin().read_to_string(&mut raw).map_err(err)?;
        return Ok(parse(&raw, format.unwrap_or_else(|| detect(&raw))));
    }
    let mut f = fs::File::open(path).map_err(err)?;
    let bytes = f.metadata().map(|m| m.len() as usize).unwrap_or(0);
    let mut head = vec![0u8; 64 * 1024];
    let k = f.read(&mut head).map_err(err)?;
    let format = format.unwrap_or_else(|| detect(&String::from_utf8_lossy(&head[..k])));
    let f = fs::File::open(path).map_err(err)?;
    let lines = Lines { r: BufReader::new(f) }.enumerate().filter(|(_, l)| keep(l));
    let events = match format {
        Format::Claude => claude(lines),
        Format::Codex => codex(lines),
        Format::Antigravity => antigravity(lines),
        Format::OpenCode => opencode(&fs::read_to_string(path).map_err(err)?),
        Format::Messages => messages(&fs::read_to_string(path).map_err(err)?),
    };
    Ok(Transcript { format, events, bytes })
}

/// Lines longer than this (pasted images, base64 blobs) are skipped without being held in memory.
const MAX_LINE: usize = 8 * 1024 * 1024;

/// A file's lines, read chunk by chunk: a line over MAX_LINE yields "" (numbering stays right) and is never buffered.
struct Lines<R> {
    r: R,
}

impl<R: std::io::BufRead> Iterator for Lines<R> {
    type Item = String;
    fn next(&mut self) -> Option<String> {
        let (mut line, mut over, mut any) = (Vec::new(), false, false);
        loop {
            let Ok(buf) = self.r.fill_buf() else { return None };
            if buf.is_empty() {
                return any.then(|| if over { String::new() } else { String::from_utf8_lossy(&line).into_owned() });
            }
            any = true;
            let end = buf.iter().position(|&b| b == b'\n');
            let chunk = &buf[..end.unwrap_or(buf.len())];
            if !over && line.len() + chunk.len() > MAX_LINE {
                over = true;
                line = Vec::new();
            } else if !over {
                line.extend_from_slice(chunk);
            }
            let used = end.map(|i| i + 1).unwrap_or(buf.len());
            self.r.consume(used);
            if end.is_some() {
                return Some(if over { String::new() } else { String::from_utf8_lossy(&line).into_owned() });
            }
        }
    }
}

pub fn parse(raw: &str, format: Format) -> Transcript {
    let lines = || raw.lines().map(String::from).enumerate();
    let events = match format {
        Format::Claude => claude(lines()),
        Format::Codex => codex(lines()),
        Format::Antigravity => antigravity(lines()),
        Format::OpenCode => opencode(raw),
        Format::Messages => messages(raw),
    };
    Transcript { format, events, bytes: raw.len() }
}

/// Guess the format from the first lines.
pub fn detect(raw: &str) -> Format {
    let t = raw.trim_start();
    if t.starts_with('[') {
        return Format::Messages;
    }
    if t.starts_with('{') && t.contains("\"messages\"") && t.contains("\"info\"") && t.contains("\"projectID\"") {
        return Format::OpenCode;
    }
    for line in t.lines().take(20) {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            // A first line longer than what was read (Codex writes its whole instructions there).
            if line.starts_with('{') && line.chars().take(300).collect::<String>().contains("\"session_meta\"") {
                return Format::Codex;
            }
            continue;
        };
        if v.get("messages").is_some() {
            return Format::Messages;
        }
        if v.get("payload").is_some() && v.get("type").is_some() {
            return Format::Codex;
        }
        if v.get("step_index").is_some() && v.get("type").is_some() {
            return Format::Antigravity;
        }
        if v.get("sessionId").is_some() || v.get("uuid").is_some() || v.get("parentUuid").is_some() {
            return Format::Claude;
        }
        if v.get("role").is_some() {
            return Format::Messages;
        }
    }
    if serde_json::from_str::<Value>(t).is_ok_and(|v| v.get("messages").is_some()) {
        return Format::Messages;
    }
    Format::Claude
}

/// Text of a content field: a string, or blocks with `text`.
pub fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b.get("text").and_then(Value::as_str).or_else(|| b.as_str())).collect::<Vec<_>>().join("\n"),
        Value::Object(_) => v.get("text").or_else(|| v.get("content")).or_else(|| v.get("output")).map(text_of).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Remove harness-injected notes (`<system-reminder>` and friends) from a user message.
pub fn strip_injected(t: &str) -> String {
    let mut s = t.to_string();
    for tag in ["system-reminder", "environment_context", "user_instructions", "ide_selection", "ide_opened_file"] {
        let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
        while let Some(a) = s.find(&open) {
            match s[a..].find(&close) {
                Some(b) => s.replace_range(a..a + b + close.len(), ""),
                None => break,
            }
        }
    }
    static DEVDASH_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<devdash-[\w-]+\b[^>]*/>").unwrap());
    DEVDASH_TAG.replace_all(&s, "").trim().to_string()
}

/// Messages a harness sends in the user's name that the user never typed.
fn machine(t: &str) -> bool {
    const PREFIXES: [&str; 14] = [
        "<command-name>",
        "<command-message>",
        "<local-command-",
        "<task-notification>",
        "<bash-",
        "<user-prompt-submit-hook>",
        "Caveat: The messages below",
        "[Request interrupted",
        "Base directory for this skill:",
        "# AGENTS.md",
        "<INSTRUCTIONS>",
        "<permissions",
        "This session is being continued from a previous conversation",
        "(DevDash)",
    ];
    let t = t.trim_start();
    // A delegated session opens with its task, relayed by DevDash: that brief is the session's goal.
    if t.starts_with("(DevDash) A task from") {
        return false;
    }
    t.is_empty() || PREFIXES.iter().any(|p| t.starts_with(p))
}

fn push_user(out: &mut Vec<Event>, n: usize, raw: &str) {
    // DevDash marks a teammate's message: their words, but never the owner's rules.
    if raw.trim_start().starts_with("<system-reminder>This message is from") && raw.chars().take(400).collect::<String>().contains("teammate") {
        out.push(Event { n, kind: EventKind::System(format!("teammate: {}", strip_injected(raw))) });
        return;
    }
    let t = strip_injected(raw);
    if !machine(&t) {
        out.push(Event { n, kind: EventKind::User(t) });
    } else if !t.is_empty() {
        out.push(Event { n, kind: EventKind::System(t) });
    }
}

fn meta(out: &mut Vec<Event>, n: usize, last: &mut (Option<String>, Option<String>), cwd: Option<&str>, branch: Option<&str>, session: Option<&str>) {
    let cur = (cwd.map(String::from), branch.filter(|b| !b.is_empty()).map(String::from));
    if cur.0.is_some() && cur != *last {
        *last = cur.clone();
        out.push(Event { n, kind: EventKind::Meta { cwd: cur.0, branch: cur.1, session: session.map(String::from) } });
    }
}

fn ids(list: &str) -> impl Iterator<Item = String> + '_ {
    list.split(|c: char| c == ',' || c.is_whitespace()).filter(|u| !u.is_empty()).map(String::from)
}

/// Message uuids an orchestrator says are not the owner's (full-access teammates carry no note):
/// `COMPACKS_NOT_OWNER` = uuids separated by commas or whitespace, or `@file` with one per line. Per session, a
/// `<session-id>.not-owner` file in `COMPACKS_NOT_OWNER_DIR` (default: DevDash's ~/.local/share/devdash/sessions).
fn not_owner() -> HashSet<String> {
    let v = std::env::var("COMPACKS_NOT_OWNER").unwrap_or_default();
    match v.strip_prefix('@') {
        Some(file) => ids(&fs::read_to_string(file).unwrap_or_default()).collect(),
        None => ids(&v).collect(),
    }
}

fn not_owner_file(session: &str) -> HashSet<String> {
    let dir = std::env::var_os("COMPACKS_NOT_OWNER_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| crate::store::home_dir().join(".local/share/devdash/sessions"));
    let name: String = session.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    ids(&fs::read_to_string(dir.join(format!("{name}.not-owner"))).unwrap_or_default()).collect()
}

fn claude(lines: impl Iterator<Item = (usize, String)>) -> Vec<Event> {
    let mut out = Vec::new();
    let mut last = (None, None);
    let mut others = not_owner();
    let mut sessions_read: HashSet<String> = HashSet::new();
    for (n, line) in lines {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
        if v.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        meta(&mut out, n, &mut last, s("cwd"), s("gitBranch"), s("sessionId"));
        if let Some(sid) = s("sessionId").filter(|sid| !sessions_read.contains(*sid)) {
            sessions_read.insert(sid.to_string());
            others.extend(not_owner_file(sid));
        }
        // A message taken mid-turn is stored under a new line uuid with the sent id in attachment.source_uuid, and
        // merged prompts keep the extra ids in mergedSendUuids: any of them marks the message as not the owner's.
        let merged = [&v["mergedSendUuids"], &v["attachment"]["mergedSendUuids"]];
        let theirs = [s("uuid"), v["attachment"]["source_uuid"].as_str()].into_iter().flatten().any(|u| others.contains(u))
            || merged.iter().flat_map(|m| m.as_array().into_iter().flatten()).filter_map(Value::as_str).any(|u| others.contains(u));
        let user = |out: &mut Vec<Event>, t: &str| {
            if theirs { out.push(Event { n, kind: EventKind::System(format!("teammate: {}", strip_injected(t))) }) } else { push_user(out, n, t) }
        };
        match ty {
            "summary" => {
                if let Some(t) = s("summary") {
                    out.push(Event { n, kind: EventKind::Summary(t.to_string()) });
                }
            }
            "attachment" => {
                let a = &v["attachment"];
                if a.get("type").and_then(Value::as_str) == Some("queued_command") {
                    user(&mut out, &text_of(&a["prompt"]));
                }
            }
            "user" | "assistant" => {
                let content = &v["message"]["content"];
                if v.get("isCompactSummary").and_then(Value::as_bool) == Some(true) {
                    out.push(Event { n, kind: EventKind::Summary(text_of(content)) });
                    continue;
                }
                if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                if let Value::String(t) = content {
                    if ty == "user" {
                        user(&mut out, t)
                    } else {
                        out.push(Event { n, kind: EventKind::Assistant(t.clone()) })
                    }
                    continue;
                }
                // A user message's text blocks are one message: a teammate note in the first block covers the rest.
                let mut said: Vec<&str> = vec![];
                for b in content.as_array().into_iter().flatten() {
                    match b.get("type").and_then(Value::as_str).unwrap_or("") {
                        "text" => {
                            let t = b["text"].as_str().unwrap_or("");
                            if ty == "user" {
                                said.push(t)
                            } else if !t.trim().is_empty() {
                                out.push(Event { n, kind: EventKind::Assistant(t.to_string()) })
                            }
                        }
                        "tool_use" => out.push(Event {
                            n,
                            kind: EventKind::ToolCall {
                                id: b["id"].as_str().unwrap_or("").into(),
                                name: b["name"].as_str().unwrap_or("").into(),
                                input: b["input"].clone(),
                            },
                        }),
                        "tool_result" => out.push(Event {
                            n,
                            kind: EventKind::ToolResult {
                                id: b["tool_use_id"].as_str().unwrap_or("").into(),
                                output: cap(text_of(&b["content"])),
                                error: b["is_error"].as_bool().unwrap_or(false),
                            },
                        }),
                        _ => {}
                    }
                }
                if !said.is_empty() {
                    user(&mut out, &said.join("\n"));
                }
            }
            _ => {}
        }
    }
    out
}

/// Antigravity: one JSON step per line (USER_INPUT, PLANNER_RESPONSE with tool_calls, GENERIC tool output in call
/// order, SYSTEM_MESSAGE). Tool outputs carry no call id, so each is paired with the oldest call still waiting.
fn antigravity(lines: impl Iterator<Item = (usize, String)>) -> Vec<Event> {
    let mut out = Vec::new();
    let mut waiting = std::collections::VecDeque::new();
    for (n, line) in lines {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let content = v["content"].as_str().unwrap_or("");
        match v["type"].as_str().unwrap_or("") {
            "USER_INPUT" => push_user(&mut out, n, &content.replace("<USER_REQUEST>", "").replace("</USER_REQUEST>", "")),
            "PLANNER_RESPONSE" => {
                if !content.trim().is_empty() {
                    out.push(Event { n, kind: EventKind::Assistant(content.into()) });
                }
                for (k, c) in v["tool_calls"].as_array().into_iter().flatten().enumerate() {
                    // Argument values that are JSON in a string (plans, task lists) are unpacked.
                    let input = match &c["args"] {
                        Value::Object(m) => Value::Object(
                            m.iter()
                                .map(|(key, val)| {
                                    let val = val
                                        .as_str()
                                        .filter(|t| t.starts_with(['[', '{']))
                                        .and_then(|t| serde_json::from_str(t).ok())
                                        .unwrap_or_else(|| val.clone());
                                    (key.clone(), val)
                                })
                                .collect(),
                        ),
                        other => other.clone(),
                    };
                    let id = format!("{n}-{k}");
                    waiting.push_back(id.clone());
                    out.push(Event { n, kind: EventKind::ToolCall { id, name: c["name"].as_str().unwrap_or("").into(), input } });
                }
            }
            "GENERIC" => {
                if let Some(id) = waiting.pop_front() {
                    let (output, failed) = codex_output(&Value::String(content.into()));
                    let error = failed || v["status"].as_str().is_some_and(|s| s != "DONE");
                    out.push(Event { n, kind: EventKind::ToolResult { id, output: cap(output), error } });
                }
            }
            "SYSTEM_MESSAGE" if !content.is_empty() => out.push(Event { n, kind: EventKind::System(cap(content.into())) }),
            _ => {}
        }
    }
    out
}

/// Codex tool output: a string, a list of text parts, or JSON with `output` and `metadata.exit_code`.
fn codex_output(v: &Value) -> (String, bool) {
    let text = match v {
        Value::String(s) => s.clone(),
        other => text_of(other),
    };
    if let Ok(j) = serde_json::from_str::<Value>(&text) {
        if let Some(o) = j.get("output").and_then(Value::as_str) {
            let code = j["metadata"]["exit_code"].as_i64().unwrap_or(0);
            return (o.to_string(), code != 0);
        }
    }
    let error = text.lines().take(3).any(|l| {
        let l = l.trim();
        (l.starts_with("Exit code:") || l.starts_with("Process exited with code")) && !l.ends_with(" 0")
    });
    (text, error)
}

fn codex(lines: impl Iterator<Item = (usize, String)>) -> Vec<Event> {
    let mut out = Vec::new();
    let mut last = (None, None);
    for (n, line) in lines {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let p = &v["payload"];
        let ps = |k: &str| p.get(k).and_then(Value::as_str);
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "session_meta" => {
                let branch = p["git"]["branch"].as_str();
                meta(&mut out, n, &mut last, ps("cwd"), branch, ps("id").or(ps("session_id")));
            }
            "turn_context" => {
                let branch = last.1.clone();
                meta(&mut out, n, &mut last, ps("cwd"), branch.as_deref(), None)
            }
            "compacted" => {
                if let Some(m) = ps("message").filter(|m| !m.is_empty()) {
                    out.push(Event { n, kind: EventKind::Summary(m.to_string()) });
                }
            }
            "response_item" => match ps("type").unwrap_or("") {
                "message" => {
                    let t = text_of(&p["content"]);
                    match ps("role") {
                        Some("user") => push_user(&mut out, n, &t),
                        Some("assistant") if !t.trim().is_empty() => out.push(Event { n, kind: EventKind::Assistant(t) }),
                        _ => {}
                    }
                }
                "function_call" | "custom_tool_call" | "local_shell_call" => {
                    let input = match p.get("arguments").or(p.get("input")).or(p.get("action")) {
                        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::String(s.clone())),
                        Some(o) => o.clone(),
                        None => Value::Null,
                    };
                    let name = ps("name").unwrap_or(if ps("type") == Some("local_shell_call") { "shell" } else { "" });
                    out.push(Event { n, kind: EventKind::ToolCall { id: ps("call_id").unwrap_or("").into(), name: name.into(), input } });
                }
                "function_call_output" | "custom_tool_call_output" | "local_shell_call_output" => {
                    let (output, error) = codex_output(&p["output"]);
                    out.push(Event { n, kind: EventKind::ToolResult { id: ps("call_id").unwrap_or("").into(), output: cap(output), error } });
                }
                _ => {}
            },
            _ => {}
        }
    }
    out
}

/// OpenCode: `{info, messages: [{type: user|assistant|synthetic|compaction…, text, content: [text|reasoning|tool]}]}`.
fn opencode(raw: &str) -> Vec<Event> {
    let Ok(v) = serde_json::from_str::<Value>(raw) else { return vec![] };
    let mut out = Vec::new();
    if let Some(dir) = v["info"]["location"]["directory"].as_str() {
        out.push(Event { n: 0, kind: EventKind::Meta { cwd: Some(dir.into()), branch: None, session: v["info"]["id"].as_str().map(String::from) } });
    }
    for (i, m) in v["messages"].as_array().into_iter().flatten().enumerate() {
        let n = i + 1;
        match m["type"].as_str().unwrap_or("") {
            "user" => push_user(&mut out, n, m["text"].as_str().unwrap_or("")),
            "compaction" | "summary" => out.push(Event { n, kind: EventKind::Summary(text_of(m)) }),
            "synthetic" | "system" => {
                if let Some(t) = m["text"].as_str().filter(|t| !t.is_empty()) {
                    out.push(Event { n, kind: EventKind::System(cap(t.to_string())) });
                }
            }
            "assistant" => {
                for b in m["content"].as_array().into_iter().flatten() {
                    match b["type"].as_str().unwrap_or("") {
                        "text" => {
                            if let Some(t) = b["text"].as_str().filter(|t| !t.trim().is_empty()) {
                                out.push(Event { n, kind: EventKind::Assistant(t.into()) });
                            }
                        }
                        "tool" => {
                            let id = b["id"].as_str().unwrap_or("").to_string();
                            let st = &b["state"];
                            out.push(Event {
                                n,
                                kind: EventKind::ToolCall { id: id.clone(), name: b["name"].as_str().unwrap_or("").into(), input: st["input"].clone() },
                            });
                            let exit = st["metadata"]["exit"].as_i64().unwrap_or(0);
                            let error = st["status"].as_str() == Some("error") || exit != 0;
                            out.push(Event { n, kind: EventKind::ToolResult { id, output: cap(text_of(&st["content"])), error } });
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// OpenAI chat / Responses and Anthropic Messages arrays: `[...]`, `{"messages": [...]}`, or JSONL of messages.
fn messages(raw: &str) -> Vec<Event> {
    let list: Vec<Value> = match serde_json::from_str::<Value>(raw.trim()) {
        Ok(Value::Array(a)) => a,
        Ok(Value::Object(o)) => o.get("messages").or(o.get("input")).and_then(Value::as_array).cloned().unwrap_or_default(),
        _ => raw.lines().filter_map(|l| serde_json::from_str(l).ok()).collect(),
    };
    let mut out = Vec::new();
    for (n, m) in list.iter().enumerate() {
        let role = m.get("role").and_then(Value::as_str).unwrap_or("");
        let ty = m.get("type").and_then(Value::as_str).unwrap_or("");
        // Responses API items
        match ty {
            "function_call" => {
                let input = m["arguments"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
                out.push(Event {
                    n,
                    kind: EventKind::ToolCall { id: m["call_id"].as_str().unwrap_or("").into(), name: m["name"].as_str().unwrap_or("").into(), input },
                });
                continue;
            }
            "function_call_output" => {
                out.push(Event {
                    n,
                    kind: EventKind::ToolResult { id: m["call_id"].as_str().unwrap_or("").into(), output: text_of(&m["output"]), error: false },
                });
                continue;
            }
            _ => {}
        }
        match role {
            "tool" => out.push(Event {
                n,
                kind: EventKind::ToolResult { id: m["tool_call_id"].as_str().unwrap_or("").into(), output: text_of(&m["content"]), error: false },
            }),
            "user" | "assistant" => {
                let content = &m["content"];
                if let Value::String(t) = content {
                    if role == "user" {
                        push_user(&mut out, n, t)
                    } else if !t.trim().is_empty() {
                        out.push(Event { n, kind: EventKind::Assistant(t.clone()) })
                    }
                }
                for b in content.as_array().into_iter().flatten() {
                    match b.get("type").and_then(Value::as_str).unwrap_or("") {
                        "text" | "input_text" | "output_text" => {
                            let t = b["text"].as_str().unwrap_or("");
                            if role == "user" {
                                push_user(&mut out, n, t)
                            } else if !t.trim().is_empty() {
                                out.push(Event { n, kind: EventKind::Assistant(t.into()) })
                            }
                        }
                        "tool_use" => out.push(Event {
                            n,
                            kind: EventKind::ToolCall {
                                id: b["id"].as_str().unwrap_or("").into(),
                                name: b["name"].as_str().unwrap_or("").into(),
                                input: b["input"].clone(),
                            },
                        }),
                        "tool_result" => out.push(Event {
                            n,
                            kind: EventKind::ToolResult {
                                id: b["tool_use_id"].as_str().unwrap_or("").into(),
                                output: text_of(&b["content"]),
                                error: b["is_error"].as_bool().unwrap_or(false),
                            },
                        }),
                        _ => {}
                    }
                }
                for c in m.get("tool_calls").and_then(Value::as_array).into_iter().flatten() {
                    let f = &c["function"];
                    let input = f["arguments"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
                    out.push(Event {
                        n,
                        kind: EventKind::ToolCall { id: c["id"].as_str().unwrap_or("").into(), name: f["name"].as_str().unwrap_or("").into(), input },
                    });
                }
            }
            _ => {}
        }
    }
    out
}
