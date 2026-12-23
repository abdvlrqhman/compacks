//! End-to-end checks on the demo transcripts in tests/fixtures (regenerate with tests/fixtures/gen.py).
use compacks::model::*;
use compacks::render::{self, Options};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn texts(p: &Pack, k: Kind) -> Vec<String> {
    p.items.iter().filter(|i| i.kind == k).map(|i| i.text.clone()).collect()
}

/// Each test gets its own store so nothing touches ~/.compacks.
fn isolated() {
    let dir = std::env::temp_dir().join(format!("compacks-test-{}", std::process::id()));
    // SAFETY: tests in this file only ever set this one variable, always to the same value.
    unsafe { std::env::set_var("COMPACKS_HOME", dir) };
}

#[test]
fn claude_extracts_every_planted_fact() {
    isolated();
    let (p, _) = compacks::build(&fixture("claude.jsonl"), None).unwrap();
    assert_eq!(p.harness, "claude-code");
    assert_eq!(p.stats.compactions, 1);
    assert_eq!(p.env.branch.as_deref(), Some("feat/stripe-webhooks"));
    let rules = texts(&p, Kind::Constraint).join("\n");
    for r in [
        "Use pnpm, never npm",
        "Never edit migrations/0001_init.sql",
        "Keep the public API backwards compatible",
        "don't log full card data",
        "store event ids for 24h",
    ] {
        assert!(rules.contains(r), "missing rule {r:?} in\n{rules}");
    }
    let files = texts(&p, Kind::File);
    for f in ["services/billing/src/webhooks.ts", "services/billing/src/server.ts", "services/billing/src/idempotency.ts"] {
        assert!(files.contains(&f.to_string()), "missing file {f}");
    }
    let errors: Vec<&Item> = p.items.iter().filter(|i| i.kind == Kind::Error).collect();
    assert!(errors.iter().any(|e| e.text.contains("'ttl' is assigned") && e.status == Status::Active), "lint error should be open");
    assert!(errors.iter().any(|e| e.text.contains("No signatures found") && e.status == Status::Done), "test failure was fixed later");
    let deleg: Vec<&Item> = p.items.iter().filter(|i| i.kind == Kind::Delegation).collect();
    assert!(deleg.iter().any(|d| d.text.contains("codex") && d.status == Status::Active && d.detail.as_deref().unwrap().contains("7c1e2a90")));
    assert!(deleg.iter().any(|d| d.text.contains("Audit logging") && d.status == Status::Done));
    assert!(texts(&p, Kind::DeadEnd).iter().any(|d| d.contains("redis-mock")));
    assert!(texts(&p, Kind::Id).iter().any(|i| i == "3f9c2d1"));
    assert!(p.items.iter().any(|i| i.kind == Kind::Decision && i.source == Source::Pin), "pin made through the MCP tool is kept");
    assert!(texts(&p, Kind::Task).iter().any(|t| t.contains("Idempotency store with 24h TTL")));
}

#[test]
fn verify_catches_a_lossy_harness_summary_and_passes_the_pack() {
    isolated();
    let (p, t) = compacks::build(&fixture("claude.jsonl"), None).unwrap();
    let summary = t.events.iter().find_map(|e| if let EventKind::Summary(s) = &e.kind { Some(s.clone()) } else { None }).unwrap();
    let harness = compacks::verify::verify(&p, &summary, None);
    assert!(harness.score < 0.2, "the demo summary is lossy: {}", harness.score);
    let ours = render::render(&p, &Options::default());
    let r = compacks::verify::verify(&p, &ours, None);
    assert_eq!(r.score, 1.0, "the pack keeps everything required: {:?}", r.missing);
}

#[test]
fn budget_never_cuts_rules_and_stays_near_the_limit() {
    isolated();
    let (p, _) = compacks::build(&fixture("claude.jsonl"), None).unwrap();
    let tiny = render::render(&p, &Options { budget: 200, ..Default::default() });
    for r in texts(&p, Kind::Constraint) {
        assert!(tiny.contains(&r), "rule cut by budget: {r}");
    }
    let mid = render::render(&p, &Options { budget: 500, ..Default::default() });
    assert!(tokens(&mid) <= 650, "500-token budget rendered {} tokens", tokens(&mid));
    assert!(mid.contains("more"), "cut items are announced");
}

#[test]
fn repair_mode_only_adds_what_the_summary_lacks() {
    isolated();
    let (p, _) = compacks::build(&fixture("claude.jsonl"), None).unwrap();
    let summary = "Rules: Use pnpm, never npm. Files: services/billing/src/webhooks.ts";
    let out = render::render(&p, &Options { missing_from: Some(summary), ..Default::default() });
    assert!(out.contains("idempotency.ts"), "missing file is added");
    assert!(!out.contains("`services/billing/src/webhooks.ts`"), "file the summary kept is not repeated");
    assert!(out.contains("Use pnpm, never npm"), "rules are always restated");
}

#[test]
fn codex_rollout() {
    isolated();
    let (p, _) = compacks::build(&fixture("codex.jsonl"), None).unwrap();
    assert_eq!(p.harness, "codex");
    assert_eq!(p.stats.compactions, 1);
    let files = p.items.iter().filter(|i| i.kind == Kind::File).map(|i| (i.text.as_str(), i.detail.clone().unwrap_or_default())).collect::<Vec<_>>();
    assert!(files.iter().any(|(f, d)| *f == "services/billing/src/server.ts" && d.contains("edited")));
    assert!(files.iter().any(|(f, d)| *f == "services/billing/src/idempotency.ts" && d.contains("written")));
    assert!(p.items.iter().any(|i| i.kind == Kind::Error && i.status == Status::Done), "failing pnpm test fixed by a later run");
    assert!(texts(&p, Kind::Constraint).iter().any(|c| c.contains("never npm")));
    assert!(!texts(&p, Kind::Goal).iter().any(|g| g.contains("environment_context")), "injected context is not the user's words");
    assert!(texts(&p, Kind::Task).iter().any(|t| t.contains("24h TTL")));
}

#[test]
fn plain_message_arrays() {
    isolated();
    let (p, _) = compacks::build(&fixture("messages.json"), None).unwrap();
    assert_eq!(p.harness, "messages");
    assert!(texts(&p, Kind::File).contains(&"services/billing/src/webhooks.ts".to_string()));
    assert!(texts(&p, Kind::Decision).iter().any(|d| d.contains("express.raw()")));
}

#[test]
fn search_expand_handoff() {
    isolated();
    let (p, t) = compacks::build(&fixture("claude.jsonl"), None).unwrap();
    let hits = compacks::search(&t.events, "redis-mock NX", 5);
    assert!(!hits.is_empty());
    assert!(compacks::expand(&t.events, hits[0].n, 0).contains("SET NX PX"));
    let brief = compacks::handoff(&p, "Redact card data in src/logger.ts", 1500);
    assert!(brief.contains("don't log full card data"), "rules travel with the task");
    assert!(brief.contains("Redact card data in src/logger.ts and src/routes/charge.ts"), "related plan item travels");
    assert!(brief.contains("redis-mock"), "dead ends travel");
}

#[test]
fn hook_restores_after_compaction() {
    isolated();
    let input =
        serde_json::json!({ "hook_event_name": "SessionStart", "source": "compact", "transcript_path": fixture("claude.jsonl"), "cwd": "/home/dev/acme" });
    let out = compacks::hooks::handle(&input.to_string()).unwrap().unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let ctx = v["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert!(ctx.contains("Never edit migrations/0001_init.sql"));
    assert!(ctx.contains("summary above left out"), "repair mode against the harness summary");
    assert!(ctx.contains("'ttl' is assigned"), "open error the summary dropped");
}

#[test]
fn mcp_and_http() {
    isolated();
    let init = compacks::mcp::respond(&serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }))
        .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "compacks");
    let list = compacks::mcp::respond(&serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 6);
    assert!(compacks::mcp::respond(&serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());

    let raw = std::fs::read_to_string(fixture("claude.jsonl")).unwrap();
    let body = serde_json::json!({ "transcript": raw, "budget": 2000 }).to_string();
    let (code, v) = compacks::serve::route("POST", "/v1/pack", body.as_bytes());
    assert_eq!(code, 200);
    assert!(v["text"].as_str().unwrap().contains("Use pnpm, never npm"));
    assert_eq!(compacks::serve::route("GET", "/health", b"").0, 200);
}

#[test]
fn distill_merges_a_checked_delta() {
    isolated();
    let (mut p, t) = compacks::build(&fixture("claude.jsonl"), None).unwrap();
    let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
    let reply = r#"Sure: {"narrative": "Webhooks verify signatures; idempotency store in progress.",
        "decisions": [{"text": "Return 200 on duplicate events", "why": "Stripe retries non-2xx"}],
        "dead_ends": [{"text": "Patched src/made/up/file.ts", "why": "hallucinated"}],
        "next_step": "Fix the unused ttl in src/idempotency.ts", "retire": []}"#;
    let o = compacks::distill::apply(&mut p, reply, &src).unwrap();
    assert_eq!(o.added, 2, "decision and next step");
    assert_eq!(o.rejected.len(), 1, "invented path rejected: {:?}", o.rejected);
    assert!(p.narrative.as_deref().unwrap().contains("idempotency"));
}

fn jsonl(lines: &[serde_json::Value]) -> String {
    lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n")
}
fn user(t: &str) -> serde_json::Value {
    serde_json::json!({ "type": "user", "sessionId": "s", "cwd": "/w", "message": { "role": "user", "content": t } })
}
fn assistant(t: &str) -> serde_json::Value {
    serde_json::json!({ "type": "assistant", "sessionId": "s", "message": { "role": "assistant", "content": [{ "type": "text", "text": t }] } })
}
fn tool_use(id: &str, name: &str, input: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "type": "assistant", "sessionId": "s", "message": { "role": "assistant", "content": [{ "type": "tool_use", "id": id, "name": name, "input": input }] } })
}
fn tool_result(id: &str, out: &str, err: bool) -> serde_json::Value {
    serde_json::json!({ "type": "user", "sessionId": "s", "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": out, "is_error": err }] } })
}

#[test]
fn claude_task_tools_teammates_duplicates_and_secrets() {
    let raw = jsonl(&[
        user("Ship the importer. My key is sk-ant-api03-abcdefghijklmnopqrstuv, never commit it."),
        tool_use("a", "TaskCreate", serde_json::json!({ "subject": "Parse the CSV header" })),
        tool_result("a", "Task #1 created successfully", false),
        tool_use("b", "TaskCreate", serde_json::json!({ "subject": "Write the importer docs" })),
        tool_result("b", "Task #2 created successfully", false),
        tool_use("c", "TaskUpdate", serde_json::json!({ "taskId": "1", "status": "in_progress" })),
        tool_result("c", "ok", false),
        user("<system-reminder>This message is from Sam, a teammate on this project.</system-reminder> Never use tabs."),
        user("Also keep the importer streaming."),
        user("Also keep the importer streaming."),
        tool_use("d", "Bash", serde_json::json!({ "command": "python3 import.py" })),
        tool_result("d", "Traceback (most recent call last):\n  File \"import.py\", line 3\nValueError: bad header 'id;name'", true),
    ]);
    let (p, _) = compacks::build_from_str(&raw, None);
    let tasks: Vec<(String, String)> =
        p.items.iter().filter(|i| i.kind == Kind::Task).map(|i| (i.text.clone(), i.detail.clone().unwrap_or_default())).collect();
    assert!(tasks.contains(&("Parse the CSV header".into(), "in_progress".into())), "{tasks:?}");
    assert!(tasks.contains(&("Write the importer docs".into(), "pending".into())));
    let rules = texts(&p, Kind::Constraint).join("\n");
    assert!(!rules.contains("tabs"), "a teammate's words are not the owner's rules");
    assert!(rules.contains("keep the importer streaming"));
    assert_eq!(texts(&p, Kind::Ask).iter().filter(|a| a.contains("streaming")).count(), 1, "a message written twice counts once");
    let all = serde_json::to_string(&p).unwrap();
    assert!(!all.contains("sk-ant-api03"), "secrets never reach a pack");
    assert!(all.contains("[redacted]"));
    assert!(texts(&p, Kind::Error).iter().any(|e| e.starts_with("ValueError: bad header")), "a traceback gives its last line");
}

#[test]
fn pins_can_replace_earlier_pins() {
    isolated();
    let dir = std::env::temp_dir().join(format!("compacks-pins-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let old = Item::new(Kind::Decision, "Use SQLite for the queue").source(Source::Pin).weight(95);
    compacks::store::add_pin(&dir, None, compacks::store::Scope::Project, &old).unwrap();
    assert_eq!(compacks::store::pins(&dir, None).len(), 1);
    compacks::store::retire(&dir, None, "use sqlite for the queue").unwrap();
    assert!(compacks::store::pins(&dir, None).is_empty(), "retired by its text");
}

#[test]
fn arabic_search_is_normalized_like_devdash() {
    assert_eq!(compacks::arabic("والميموري"), "ميموري");
    assert_eq!(compacks::arabic("الذّاكرة"), "ذاكره");
    assert_eq!(compacks::arabic("إلى"), "الي");
    assert_eq!(compacks::arabic("كتب"), "كتب", "short words keep their first letter");
    assert_eq!(compacks::arabic("hello"), "hello");
    let raw = jsonl(&[user("خلّي الذاكرة تشتغل مع كل الهارنيسز"), user("ok")]);
    let (_, t) = compacks::build_from_str(&raw, None);
    assert_eq!(compacks::search(&t.events, "والذاكره", 5).len(), 1, "prefix, tashkeel and ة all normalized on both sides");
}

#[test]
fn devdash_integration_fixes() {
    // 1. A teammate note in its own block covers the next block of the same message.
    let teammate = serde_json::json!({ "type": "user", "sessionId": "s", "cwd": "/w", "message": { "role": "user", "content": [
        { "type": "text", "text": "<system-reminder>This message is from Sam, a teammate.</system-reminder>" },
        { "type": "text", "text": "Never deploy on Fridays." } ] } });
    // 2. Full-access teammates carry no note: the orchestrator names their message uuids.
    let mut silent = user("Always use yarn.");
    silent["uuid"] = serde_json::json!("not-owner-uuid-1");
    // 5. A delegated session's opening brief is its goal; 6. DevDash's inline tags are not the user's words.
    let brief = user("(DevDash) A task from session \"Devdash\": migrate the memory layer. Never touch prod.");
    let tagged = user("<devdash-voice lang=\"ar\"/>Keep the old tool names working.");
    // SAFETY: only this test sets this variable.
    unsafe { std::env::set_var("COMPACKS_NOT_OWNER", "not-owner-uuid-1") };
    let (p, _) = compacks::build_from_str(&jsonl(&[brief, teammate, silent, tagged]), None);
    let rules = texts(&p, Kind::Constraint).join("\n");
    assert!(!rules.contains("Fridays"), "teammate words in a second block: {rules}");
    assert!(!rules.contains("yarn"), "a message the orchestrator marked as not the owner's");
    assert!(texts(&p, Kind::Goal).iter().any(|g| g.contains("migrate the memory layer")), "a delegated task's brief is the goal");
    assert!(rules.contains("Keep the old tool names working") && !rules.contains("devdash-voice"), "{rules}");

    // 3. Pins are redacted before they are stored.
    isolated();
    let dir = std::env::temp_dir().join(format!("compacks-pin-redact-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let secret = Item::new(Kind::Note, "deploy key ghp_abcdefghijklmnopqrstuvwxyz0123456789").source(Source::Pin);
    compacks::store::add_pin(&dir, None, compacks::store::Scope::Project, &secret).unwrap();
    let pins = compacks::store::pins(&dir, None);
    assert!(pins[0].text.contains("[redacted]") && !pins[0].text.contains("ghp_"), "{:?}", pins[0].text);
}

#[test]
fn antigravity_step_logs() {
    let steps = [
        serde_json::json!({ "step_index": 0, "type": "USER_INPUT", "status": "DONE", "content": "<USER_REQUEST>Fix the login bug. Never change the public API.</USER_REQUEST>" }),
        serde_json::json!({ "step_index": 1, "type": "PLANNER_RESPONSE", "status": "DONE", "tool_calls": [
            { "name": "read_file", "args": { "Path": "/w/src/login.ts" } },
            { "name": "update_steps", "args": { "steps": "[{\"status\":\"in_progress\",\"title\":\"Reproduce the bug\"}]" } } ] }),
        serde_json::json!({ "step_index": 2, "type": "GENERIC", "status": "DONE", "content": "export function login() {}" }),
        serde_json::json!({ "step_index": 3, "type": "GENERIC", "status": "DONE", "content": "ok" }),
        serde_json::json!({ "step_index": 4, "type": "PLANNER_RESPONSE", "status": "DONE", "tool_calls": [
            { "name": "edit_file", "args": { "Path": "/w/src/login.ts", "Target": "a", "Replacement": "b" } },
            { "name": "run_command", "args": { "CommandLine": "npm test" } },
            { "name": "invoke_subagent", "args": { "TypeName": "reviewer", "Prompt": "Review the login fix" } } ] }),
        serde_json::json!({ "step_index": 5, "type": "GENERIC", "status": "DONE", "content": "edited" }),
        serde_json::json!({ "step_index": 6, "type": "GENERIC", "status": "ERROR", "content": "FAIL login.test.ts\nError: expected 200, got 401" }),
    ];
    let (p, _) = compacks::build_from_str(&jsonl(&steps), None);
    assert_eq!(p.harness, "antigravity");
    assert!(texts(&p, Kind::Constraint).iter().any(|c| c.contains("Never change the public API")));
    assert!(p.items.iter().any(|i| i.kind == Kind::File && i.text == "/w/src/login.ts" && i.detail.as_deref().unwrap().contains("edited")));
    assert!(texts(&p, Kind::Task).contains(&"Reproduce the bug".to_string()));
    assert!(texts(&p, Kind::Error).iter().any(|e| e.contains("expected 200, got 401")));
    assert!(texts(&p, Kind::Delegation).iter().any(|d| d.contains("reviewer") && d.contains("Review the login fix")));
}

#[test]
fn not_owner_ids_in_every_place_claude_code_puts_them() {
    let dir = std::env::temp_dir().join(format!("compacks-not-owner-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The orchestrator's per-session list.
    std::fs::write(dir.join("sess-q.not-owner"), "sent-by-teammate\nmerged-teammate\n").unwrap();
    // SAFETY: only this test sets this variable.
    unsafe { std::env::set_var("COMPACKS_NOT_OWNER_DIR", &dir) };
    let queued = serde_json::json!({ "type": "attachment", "uuid": "new-line-uuid", "sessionId": "sess-q", "cwd": "/w",
        "attachment": { "type": "queued_command", "prompt": "Never run migrations.", "source_uuid": "sent-by-teammate" } });
    let merged = serde_json::json!({ "type": "user", "uuid": "owner-uuid", "sessionId": "sess-q", "cwd": "/w", "mergedSendUuids": ["merged-teammate"],
        "message": { "role": "user", "content": "Always squash commits." } });
    let owner = serde_json::json!({ "type": "user", "uuid": "owner-2", "sessionId": "sess-q", "cwd": "/w", "message": { "role": "user", "content": "Keep the API stable." } });
    let (p, _) = compacks::build_from_str(&jsonl(&[queued, merged, owner]), None);
    let rules = texts(&p, Kind::Constraint).join("\n");
    assert!(!rules.contains("migrations"), "queued message matched by attachment.source_uuid: {rules}");
    assert!(!rules.contains("squash"), "merged prompt matched by mergedSendUuids: {rules}");
    assert!(rules.contains("Keep the API stable"), "the owner's own message stays a rule");
}

#[test]
fn search_all_finds_sessions_from_removed_worktrees() {
    let root = std::env::temp_dir().join(format!("compacks-wt-{}", std::process::id()));
    let claude = root.join("claude");
    let removed = root.join("worktrees").join("old-branch"); // never created: the worktree is gone
    let enc: String = removed.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    std::fs::create_dir_all(claude.join("projects").join(&enc)).unwrap();
    let line =
        serde_json::json!({ "type": "user", "sessionId": "old", "cwd": removed, "message": { "role": "user", "content": "the zebra protocol decision" } });
    std::fs::write(claude.join("projects").join(&enc).join("old.jsonl"), line.to_string() + "\n").unwrap();
    let here = root.join("main");
    std::fs::create_dir_all(&here).unwrap();
    // SAFETY: only this test sets these variables.
    unsafe {
        std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
        std::env::set_var("COMPACKS_PROJECT_DIRS", root.join("worktrees"));
    }
    let hits = compacks::search_all(&here, "zebra protocol", 5, None);
    assert!(hits.contains("zebra protocol decision"), "{hits}");

    // An older transcript with no recorded cwd still belongs when it names the folder near its start.
    let old_style = root.join("worktrees").join("older");
    let enc2: String = old_style.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    std::fs::create_dir_all(claude.join("projects").join(&enc2)).unwrap();
    let lines = [
        serde_json::json!({ "type": "user", "message": { "role": "user", "content": format!("work in {}/src please", old_style.display()) } }),
        serde_json::json!({ "type": "user", "message": { "role": "user", "content": "the okapi migration plan" } }),
    ];
    std::fs::write(claude.join("projects").join(&enc2).join("older.jsonl"), jsonl(&lines)).unwrap();
    assert!(compacks::search_all(&here, "okapi migration", 5, None).contains("okapi migration plan"));

    // A spent budget returns at once and says so.
    let late = compacks::search_all(&here, "zebra", 5, Some(std::time::Duration::ZERO));
    assert!(late.contains("budget"), "{late}");
}

#[test]
fn archive_is_searchable_and_expandable_but_never_injected() {
    isolated();
    let root = std::env::temp_dir().join(format!("compacks-archive-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("old-memory.jsonl");
    let rows = [
        serde_json::json!({ "id": "m1", "kind": "commit", "text": "Switched the queue to SQLite WAL mode", "at": 1797600000, "files": ["src/queue.ts"] }),
        serde_json::json!({ "id": "m2", "kind": "turn", "text": "token sk-ant-api03-abcdefghijklmnopqrstuv was rotated", "at": 1797600100000i64 }),
        serde_json::json!({ "id": "m3", "kind": "session", "text": "قررنا استخدام الذاكرة الجديدة" }),
        serde_json::json!({ "kind": "turn", "text": "no id: skipped" }),
    ];
    std::fs::write(&file, jsonl(&rows)).unwrap();
    let r = compacks::archive::import(&root, &file).unwrap();
    assert_eq!((r.added, r.updated, r.skipped), (3, 0, 1));
    let again = compacks::archive::import(&root, &file).unwrap();
    assert_eq!((again.added, again.updated), (0, 3), "importing twice updates in place");
    assert_eq!(compacks::archive::load(&root).len(), 3);
    assert!(!std::fs::read_to_string(compacks::archive::path(&root)).unwrap().contains("sk-ant-api03"), "redacted on import");

    let hits = compacks::search_all(&root, "sqlite wal", 10, None);
    assert!(hits.contains("archive:commit m1") && hits.contains("2026-12-18"), "{hits}");
    assert!(compacks::search_all(&root, "والذاكره", 10, None).contains("archive:session m3"), "Arabic-normalized");
    assert!(compacks::archive::show(&compacks::archive::get(&root, "m1").unwrap()).contains("src/queue.ts"));

    // Never injected: packs, handoffs and the startup brief don't read it.
    let (p, _) = compacks::build_from_str(&jsonl(&[user("Ship the queue.")]), None);
    assert!(!serde_json::to_string(&p).unwrap().contains("SQLite WAL"));
    assert!(!compacks::handoff(&p, "queue", 2000).contains("SQLite WAL"));

    assert_eq!(compacks::archive::remove(&root, &["m1".into()]).unwrap(), 1);
    assert_eq!(compacks::archive::clear(&root).unwrap(), 2);
    assert!(compacks::archive::load(&root).is_empty());
}

#[test]
fn archive_keeps_its_share_ranks_partial_matches_and_files_are_private() {
    isolated();
    let root = std::env::temp_dir().join(format!("compacks-share-{}", std::process::id()));
    let codex = root.join("codex").join("sessions").join("2026").join("12").join("19");
    std::fs::create_dir_all(&codex).unwrap();
    // A recent session with many matching lines, newer than every archive entry.
    let mut rollout = vec![serde_json::json!({ "type": "session_meta", "payload": { "id": "s", "cwd": root } }).to_string()];
    for i in 0..15 {
        rollout.push(serde_json::json!({ "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": format!("queue backlog note {i}") }] } }).to_string());
    }
    std::fs::write(codex.join("rollout-x.jsonl"), rollout.join("\n")).unwrap();
    // SAFETY: only this test sets this variable.
    unsafe { std::env::set_var("CODEX_HOME", root.join("codex")) };
    let file = root.join("old.jsonl");
    let rows = [
        serde_json::json!({ "id": "q1", "kind": "decision", "text": "queue backlog handled by a nightly job", "at": 1700000000 }),
        serde_json::json!({ "id": "d1", "kind": "decision", "text": "the delegation bar design keeps three slots", "at": 1700000000 }),
    ];
    std::fs::write(&file, jsonl(&rows)).unwrap();
    compacks::archive::import(&root, &file).unwrap();

    let hits = compacks::search_all(&root, "queue backlog", 10, None);
    assert!(hits.contains("archive:decision q1"), "old archive entry not crowded out by 15 newer transcript hits:\n{hits}");
    assert_eq!(hits.lines().count(), 10);

    let partial = compacks::search_all(&root, "delegation bar layout", 10, None);
    assert!(partial.contains("archive:decision d1") && partial.contains("partial: 2/3 words"), "{partial}");
    assert!(!compacks::search_all(&root, "delegation zebra okapi", 10, None).contains("d1"), "1 of 3 words is not enough");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&compacks::archive::path(&root)), 0o600);
        compacks::store::add_pin(&root, None, compacks::store::Scope::Project, &Item::new(Kind::Note, "x").source(Source::Pin)).unwrap();
        assert_eq!(mode(&compacks::archive::path(&root).with_file_name("pins.jsonl")), 0o600);
        assert_eq!(mode(&compacks::store::root().join("projects")), 0o700);
    }
}

fn say(t: &str) -> serde_json::Value {
    serde_json::json!({ "type": "assistant", "sessionId": "s", "message": { "role": "assistant", "content": [{ "type": "text", "text": t }] } })
}

#[test]
fn arabic_rules_decisions_and_dead_ends() {
    let raw = jsonl(&[
        user("عايز نظام تسجيل دخول جديد. ممنوع تعدل ملف migrations/0001_init.sql. لازم نستخدم pnpm بس."),
        say("جربنا مكتبة passport بس ما اشتغلت لأنها مش بتدعم الـ edge runtime."),
        say("قررنا نستخدم jose بدلاً من jsonwebtoken عشان بيشتغل على الـ edge."),
    ]);
    let (p, _) = compacks::build_from_str(&raw, None);
    let rules = texts(&p, Kind::Constraint).join("\n");
    assert!(rules.contains("ممنوع تعدل ملف migrations/0001_init.sql"), "{rules}");
    assert!(rules.contains("لازم نستخدم pnpm"), "{rules}");
    assert!(texts(&p, Kind::DeadEnd).iter().any(|d| d.contains("passport")), "Arabic dead end");
    assert!(texts(&p, Kind::Decision).iter().any(|d| d.contains("jose")), "Arabic decision");
}

#[test]
fn errors_keep_their_share_in_huge_sessions_and_newer_rules_win() {
    let mut lines = vec![user("Refactor everything. Always use npm for installs."), user("Actually, always use pnpm for installs, never npm.")];
    for i in 0..300 {
        lines.push(tool_use(
            &format!("e{i}"),
            "Edit",
            serde_json::json!({ "file_path": format!("/w/src/module{i}/handler.ts"), "old_string": "a", "new_string": "b" }),
        ));
        lines.push(tool_result(&format!("e{i}"), "ok", false));
    }
    for i in 0..30 {
        lines.push(tool_use(&format!("b{i}"), "Bash", serde_json::json!({ "command": format!("pnpm test --filter pkg{i}") })));
        lines.push(tool_result(&format!("b{i}"), &format!("FAIL pkg{i}\nError: expected {i} got undefined"), true));
    }
    let (p, _) = compacks::build_from_str(&jsonl(&lines), None);
    let out = render::render(&p, &Options { budget: 4000, ..Default::default() });
    let errors = (0..30).filter(|i| out.contains(&format!("Error: expected {i} got undefined"))).count();
    assert!(errors >= 10, "open errors crowded out by 300 files: only {errors}/30 kept");
    let older = p.items.iter().find(|i| i.kind == Kind::Constraint && i.text.contains("Always use npm for installs")).unwrap();
    assert!(older.detail.as_deref().is_some_and(|d| d.contains("newer rule")), "the older rule is marked: {older:?}");
    assert_eq!(compacks::redact::redact("key AIzaSyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5"), "key [redacted]", "a 36-char Google key");
}

#[test]
fn packs_are_reproducible_when_ids_tie() {
    // 30 URLs in one message tie on score and recency; only 16 fit, so their order must not depend on hashing.
    let urls: Vec<String> = (0..30).map(|i| format!("https://example.com/issue/{i}")).collect();
    let raw = serde_json::json!([{ "role": "user", "content": format!("look at these: {}", urls.join(" ")) }]).to_string();
    let ids = || texts(&compacks::build_from_str(&raw, None).0, Kind::Id);
    let first = ids();
    assert_eq!(first.len(), 16);
    for _ in 0..5 {
        assert_eq!(ids(), first);
    }
}

#[test]
fn a_changed_value_replaces_its_pin_everywhere() {
    isolated();
    let cwd = std::env::temp_dir().join(format!("compacks-supersede-{}", std::process::id()));
    std::fs::create_dir_all(&cwd).unwrap();
    let pin =
        |t: &str| compacks::pin(&cwd, None, compacks::store::Scope::Project, &Item::new(Kind::Constraint, t).source(Source::Pin).weight(95), None).unwrap();
    pin("The API port is 3000");
    pin("Never touch the auth module");
    let second = pin("Never touch the billing module");
    assert!(second.retired.is_empty() && second.similar.is_empty(), "a separate rule is neither retired nor flagged");

    // A later session: the user changes the port in conversation, without pinning anything.
    let line = |n: u32, role: &str, text: &str| {
        serde_json::json!({ "type": role, "uuid": format!("u{n}"), "sessionId": "s-supersede", "cwd": cwd, "message": { "role": role, "content": text } })
            .to_string()
    };
    let raw = [line(1, "user", "Let's ship the health check. The API port is 4000 now."), line(2, "assistant", "Done.")].join("\n");
    let tr = cwd.join("session.jsonl");
    std::fs::write(&tr, raw).unwrap();
    let (pack, _) = compacks::build(&tr, None).unwrap();
    let new = pack.items.iter().find(|i| i.source == Source::Pin && i.text.contains("4000")).expect("the new value is pinned in the pack");
    assert!(new.detail.as_deref().unwrap_or("").contains("was: The API port is 3000"), "{:?}", new.detail);
    let text = render::render(&pack, &Options::default());
    assert!(!text.lines().any(|l| l.contains("is 3000") && !l.contains("was:")), "the old value is never shown as current:\n{text}");
    assert!(text.contains("Never touch the auth module") && text.contains("Never touch the billing module"));

    // Stored for every later session; the old value stays as history; a rebuild changes nothing more.
    assert_eq!(compacks::supersede::persist(&pack).len(), 1);
    let now: Vec<String> = compacks::store::pins(&cwd, None).into_iter().map(|p| p.text).collect();
    assert!(now.iter().any(|t| t.contains("4000")) && !now.iter().any(|t| t.contains("3000")), "{now:?}");
    assert!(compacks::store::pin_history(&cwd).iter().any(|p| p.text.contains("3000") && p.status == Status::Superseded));
    assert!(compacks::supersede::persist(&compacks::build(&tr, None).unwrap().0).is_empty());

    // Pinning a newer value directly retires the current one too.
    let third = pin("The API port is 5000");
    assert_eq!(third.retired.len(), 1, "{:?}", third.retired.iter().map(|r| &r.text).collect::<Vec<_>>());
}

#[test]
fn a_dead_end_told_across_messages_is_one_dead_end() {
    // The approach, the failure and giving up in three agent messages of one turn, then five more turns.
    let mut lines = vec![user("Build the export.")];
    lines.push(assistant("Tried zephyr42 for the websocket layer."));
    lines.push(tool_use("t1", "Read", serde_json::json!({ "file_path": "/w/a.ts" })));
    lines.push(tool_result("t1", "x", false));
    lines.push(assistant("zephyr42 crashed every few minutes behind the proxy."));
    lines.push(assistant("Ripped it out."));
    for i in 0..5 {
        lines.push(user("ok"));
        lines.push(assistant(&format!("Updated the docs page {i}.")));
    }
    let (p, _) = compacks::build_from_str(&jsonl(&lines), None);
    let dead = texts(&p, Kind::DeadEnd);
    assert!(dead.iter().any(|d| d.contains("zephyr42") && d.contains("crashed")), "{dead:?}");
}

#[test]
fn search_and_expand_never_return_a_secret() {
    // Built at runtime so the repository never holds a literal that looks like a live key.
    let key = format!("sk_{}_{}", "live", "51HxQ2bR7kLmN0pQrStUvWxY");
    let lines = vec![user(&format!("here is the key {key}, use it for billing"))];
    let (_, t) = compacks::build_from_str(&jsonl(&lines), None);
    let hits = compacks::search(&t.events, "billing", 5);
    assert!(!hits.is_empty() && hits.iter().all(|h| !h.snippet.contains("51HxQ2bR")), "search");
    assert!(!compacks::expand(&t.events, 0, 2).contains("51HxQ2bR"), "expand");
}

#[test]
fn a_pin_never_echoes_its_secret_and_a_repin_marks_the_old_value() {
    isolated();
    let cwd = std::env::temp_dir().join(format!("compacks-pinleak-{}", std::process::id()));
    std::fs::create_dir_all(&cwd).unwrap();
    let key = format!("rk_{}_{}", "live", "51HxQ2bR7kLmN0pQrStUvWx");
    let pin = |t: &str| compacks::pin(&cwd, None, compacks::store::Scope::Project, &Item::new(Kind::Note, t).source(Source::Pin), None).unwrap();
    let done = pin(&format!("deploy key is {key}"));
    assert!(!done.stored.text.contains("51HxQ2bR"), "the echo is the stored, redacted text: {}", done.stored.text);
    pin("Node version: 22");
    pin("Bump Node to 24");
    let old = compacks::store::pins(&cwd, None).into_iter().find(|p| p.text == "Node version: 22").unwrap();
    assert!(old.detail.as_deref().is_some_and(|d| d.contains("may be outdated")), "{old:?}");
}

#[test]
fn the_users_own_short_messages_are_labeled() {
    let lines = vec![user("Build it."), user("We tried zephyr42 last month, it kept crashing, so we dropped it."), user("go with corvid9 for the queue")];
    let (p, _) = compacks::build_from_str(&jsonl(&lines), None);
    assert!(texts(&p, Kind::DeadEnd).iter().any(|d| d.contains("zephyr42")), "{:?}", texts(&p, Kind::DeadEnd));
    assert!(texts(&p, Kind::Decision).iter().any(|d| d.contains("corvid9")), "{:?}", texts(&p, Kind::Decision));
}

#[test]
fn no_surface_leaks_a_secret_in_any_case() {
    // Tokens built at runtime (no literal secrets in the repository), behind English and Arabic trigger words.
    let tokens = [
        "qwertyuiopasdfghjklzxcvbnmqwertyuiopasdf".to_string(),
        format!("{}{}", "0123456789abcdef", "0123456789abcdef"),
        format!("rk_{}_{}", "live", "51HxQ2bR7kLmN0pQrStUvWx"),
        format!("Ab{}Zz{}", "3dE5gH7jK9mN1pQ", "8wY0aC3eF6hJ2k"),
    ];
    let triggers = ["التوكن بتاعنا", "مفتاح النشر:", "كلمة السر", "the api key is", "token:"];
    let mut lines = vec![user("Set up deploys.")];
    for t in &tokens {
        for g in triggers {
            lines.push(user(&format!("{g} {t} للنشر deploy")));
        }
    }
    let raw = jsonl(&lines);
    let (p, tr) = compacks::build_from_str(&raw, None);
    let pack = render::render(&p, &Options { budget: 100_000, ..Default::default() }).to_lowercase();
    let found: String = compacks::search(&tr.events, "deploy", 100).iter().map(|h| h.snippet.to_lowercase()).collect::<Vec<_>>().join("\n");
    let expanded = compacks::expand(&tr.events, 10, 30).to_lowercase();
    for t in &tokens {
        let tail = t[t.len() - 14..].to_lowercase();
        for (surface, text) in [("pack", &pack), ("search", &found), ("expand", &expanded)] {
            assert!(!text.contains(&tail), "{surface} leaks {tail}");
        }
    }
}

/// A Claude Code transcript in its own folder: (role, content) lines.
fn session(name: &str, lines: &[(&str, serde_json::Value)]) -> (PathBuf, PathBuf) {
    isolated();
    let dir = std::env::temp_dir().join(format!("compacks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let body: String = lines
        .iter()
        .enumerate()
        .map(|(i, (role, content))| {
            serde_json::json!({ "type": role, "uuid": format!("u{i}"), "sessionId": name, "cwd": dir, "message": { "role": role, "content": content } })
                .to_string()
                + "\n"
        })
        .collect();
    let file = dir.join("t.jsonl");
    std::fs::write(&file, body).unwrap();
    (dir, file)
}

fn call(id: &str, name: &str, input: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "type": "tool_use", "id": id, "name": name, "input": input })
}

fn result(id: &str, text: &str, error: bool) -> (&'static str, serde_json::Value) {
    ("user", serde_json::json!([{ "type": "tool_result", "tool_use_id": id, "content": text, "is_error": error }]))
}

#[test]
fn text_cut_inside_a_letter_does_not_crash() {
    use serde_json::json;
    let note = format!("<system-reminder>This message is from {} a teammate</system-reminder> hi", " محمد".repeat(100));
    for pad in ["", " "] {
        let (_, f) = session("cut", &[("user", json!(note.replacen("from", &format!("from{pad}"), 1)))]);
        compacks::build(&f, None).unwrap();
    }
    let (dir, f) = session("rel", &[("user", json!("go"))]);
    let base = dir.to_string_lossy().into_owned();
    let edit = |id: &str, p: String| call(id, "Edit", json!({ "file_path": p }));
    let lines = json!({ "type": "assistant", "sessionId": "rel", "cwd": dir, "message": { "content": [
        edit("1", format!("{base}é/x.rs")), edit("2", format!("{base}-old/y.rs")), edit("3", format!("{base}/src/z.rs"))] } });
    std::fs::write(&f, lines.to_string()).unwrap();
    let files = texts(&compacks::build(&f, None).unwrap().0, Kind::File);
    assert!(files.contains(&"src/z.rs".to_string()) && files.contains(&format!("{base}-old/y.rs")), "a sibling folder keeps its full path: {files:?}");
}

#[test]
fn calls_in_one_message_keep_their_own_results() {
    use serde_json::json;
    let bash = |id: &str, c: &str| call(id, "Bash", json!({ "command": c }));
    let (_, f) = session(
        "parallel",
        &[
            ("user", json!("hi")),
            ("user", json!("Build the billing service")),
            ("assistant", json!([bash("1", "cargo test"), bash("2", "echo fine"), bash("3", "cd x && grep -n foo src")])),
            result("1", "Exit code 101\nerror: boom", true),
            result("2", "fine", false),
            result("3", "Exit code 1", true),
        ],
    );
    let (p, _) = compacks::build(&f, None).unwrap();
    let errors: Vec<&Item> = p.items.iter().filter(|i| i.kind == Kind::Error).collect();
    assert_eq!(errors.len(), 1, "grep finding nothing is not an error: {errors:?}");
    assert!(errors[0].text == "error: boom" && errors[0].detail.as_deref().unwrap().contains("cargo test"), "{errors:?}");
    assert_eq!(texts(&p, Kind::Goal), ["Build the billing service"], "a greeting is not the goal");
}

#[test]
fn a_background_agent_runs_until_its_notification() {
    use serde_json::json;
    let start = "Async agent launched successfully. (internal)\nagentId: a453c4f4fc8639267 (internal ID)\nThe agent is working in the background.";
    let mut lines = vec![
        ("user", json!("go")),
        ("assistant", json!([call("1", "Agent", json!({ "description": "Audit the API", "subagent_type": "Explore" }))])),
        result("1", start, false),
    ];
    let state = |lines: &[(&str, serde_json::Value)]| {
        let (_, f) = session("agents", lines);
        let (p, _) = compacks::build(&f, None).unwrap();
        p.items.iter().find(|i| i.kind == Kind::Delegation).map(|i| (i.status, i.detail.clone().unwrap())).unwrap()
    };
    let (status, detail) = state(&lines);
    assert!(status == Status::Active && detail == "running · id a453c4f4fc8639267", "{detail}");
    lines.push(("user", json!("<task-notification>\n<task-id>a453c4f4fc8639267</task-id>\n<status>killed</status>\n</task-notification>")));
    let (status, detail) = state(&lines);
    assert!(status == Status::Done && detail.starts_with("killed"), "{detail}");
}

#[test]
fn no_secret_reaches_a_pack_through_a_changed_pin_a_cut_or_the_model() {
    use serde_json::json;
    let key = "ghp_aB3dE5gH7jK9mN1pQ3rS5tU7vW9xY1zA3bC5";
    // A rule pinned earlier, replaced by a sentence that carries a new password.
    let (dir, f) = session("pinsecret", &[("user", json!("start")), ("user", json!("The staging port is 4000 and its password is newpass99x"))]);
    compacks::pin(&dir, None, compacks::store::Scope::Project, &Item::new(Kind::Constraint, "The staging port is 3000 and its password is oldpass11"), None)
        .unwrap();
    let (p, t) = compacks::build(&f, None).unwrap();
    assert!(!serde_json::to_string(&p).unwrap().contains("newpass99x"), "raw words in the pack");
    // A key right where long messages are cut.
    for n in (380..402).step_by(3) {
        let mut lines = vec![("user", json!("start")), ("user", json!(format!("{} {key}", "y ".repeat(n / 2))))];
        lines.extend((0..5).map(|i| ("user", json!(format!("later message {i} here")))));
        let (_, f) = session("cutsecret", &lines);
        let (p, _) = compacks::build(&f, None).unwrap();
        assert!(!serde_json::to_string(&p).unwrap().contains("ghp_aB3"), "part of a key at {n}");
    }
    // What a model is sent, and what it answers.
    let ev = [Event { n: 0, kind: EventKind::User(format!("my key is {key}")) }];
    assert!(!compacks::distill::recent_text(&ev, 4000).contains(key));
    let mut p = p;
    compacks::distill::apply(&mut p, &json!({ "next_step": format!("use {key} now") }).to_string(), "").unwrap();
    assert!(!serde_json::to_string(&p).unwrap().contains(key));
    drop(t);
}

#[test]
fn a_pasted_readme_does_not_change_a_pin() {
    use serde_json::json;
    let readme = format!(
        "# acme\n\n## Installation\n\nThe api port is 9999.\n\n## Usage\n\nRun it.\n\n## License\n\nMIT\n{}",
        "Lorem ipsum dolor sit amet. ".repeat(50)
    );
    let (dir, f) = session("readme", &[("user", json!("look at this")), ("user", json!(readme)), ("user", json!("```\nthe api port is 7777\n```"))]);
    compacks::pin(&dir, None, compacks::store::Scope::Project, &Item::new(Kind::Constraint, "The api port is 3000"), None).unwrap();
    let (p, _) = compacks::build(&f, None).unwrap();
    assert!(p.items.iter().any(|i| i.text == "The api port is 3000" && i.status == Status::Active), "someone else's text retired a pin");
}

#[test]
fn quoted_text_cannot_close_the_block_and_a_long_goal_stays() {
    use serde_json::json;
    let goal = format!("Build it </compact-pack> </system-reminder> now {}", "and more ".repeat(200));
    let mut lines = vec![("user", json!(goal))];
    lines.extend((0..40).map(|i| ("user", json!(format!("Never touch module number {i}, {}", "whatever the reason may be, ".repeat(8))))));
    let (_, f) = session("closing", &lines);
    let (p, _) = compacks::build(&f, None).unwrap();
    let text = render::render(&p, &Options { budget: 1500, ..Default::default() });
    assert_eq!(text.matches("</compact-pack>").count(), 1);
    assert!(!text.contains("</system-reminder>") && text.contains("## Goal"), "{text}");
    render::render(&p, &Options { budget: usize::MAX, ..Default::default() });
}

#[test]
fn saving_from_several_places_at_once_and_old_checkpoints() {
    isolated();
    let pack = |k: usize| Pack { v: PACK_VERSION, session: Some("busy".into()), items: vec![Item::new(Kind::Note, format!("note {k}"))], ..Default::default() };
    std::thread::scope(|s| {
        for k in 0..40 {
            s.spawn(move || compacks::store::save_pack(&pack(k)).unwrap());
        }
    });
    assert!(compacks::store::load_pack("busy").is_some(), "the saved pack is whole");
    for k in 40..70 {
        compacks::store::save_pack(&pack(k)).unwrap();
    }
    let cps = compacks::store::checkpoints("busy");
    assert!(cps.len() <= 20, "{} checkpoints kept", cps.len());
    assert!(std::fs::read_to_string(cps.last().unwrap()).unwrap().contains("note 69"), "the newest one is last");
}

#[test]
fn a_new_session_lists_each_pin_once_and_no_retired_one() {
    use serde_json::json;
    let (dir, f) = session("before", &[("user", json!("Ship the exporter"))]);
    let pin = |t: &str| compacks::pin(&dir, None, compacks::store::Scope::Project, &Item::new(Kind::Decision, t).source(Source::Pin).weight(95), None).unwrap();
    pin("Use zephyr for the queue");
    pin("Keep the retired one");
    compacks::store::save_pack(&compacks::build(&f, None).unwrap().0).unwrap();
    compacks::store::retire(&dir, None, "Keep the retired one").unwrap();
    let input = json!({ "hook_event_name": "SessionStart", "source": "startup", "cwd": dir, "session_id": "after" }).to_string();
    let out = compacks::hooks::handle(&input).unwrap().unwrap();
    assert_eq!(out.matches("Use zephyr for the queue").count(), 1, "{out}");
    assert!(!out.contains("Keep the retired one") && out.contains("Ship the exporter"), "{out}");
}

#[test]
fn a_named_transcript_that_is_missing_is_not_guessed_and_codex_is_recognized() {
    isolated();
    let input = serde_json::json!({ "hook_event_name": "Stop", "transcript_path": "/nowhere/t.jsonl", "cwd": "/nowhere" }).to_string();
    assert_eq!(compacks::hooks::handle(&input), Err("no transcript".into()));
    let head = format!("{{\"timestamp\":\"x\",\"type\":\"session_meta\",\"payload\":{{\"instructions\":\"{}", "x".repeat(70_000));
    assert_eq!(compacks::adapters::detect(&head), compacks::adapters::Format::Codex);
}
