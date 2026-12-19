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
