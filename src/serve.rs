//! `compacks serve`: a small HTTP API for server-side use and for harnesses in any language.
//! std only, one thread per connection, bound to 127.0.0.1 by default.
//!
//!   POST /v1/pack     {"transcript": "<jsonl or JSON text>", "format"?: "claude|codex|messages", "budget"?: 4000, "summary"?: "<harness summary>"}
//!                     → {"pack": {...}, "text": "...", "report": {...}}
//!   POST /v1/handoff  {"transcript": "...", "task": "...", "budget"?: 2000} → {"text": "..."}
//!   POST /v1/search   {"transcript": "...", "query": "...", "limit"?: 12} → {"hits": [{"n", "label", "snippet"}]}
//!   GET  /health
use crate::adapters::Format;
use crate::render::{self, Options};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const MAX_BODY: usize = 256 * 1024 * 1024;
const MAX_HEAD: u64 = 64 * 1024;
const MAX_CONNECTIONS: usize = 32;

pub fn run(addr: &str) -> Result<(), String> {
    let l = TcpListener::bind(addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    eprintln!("compacks: listening on http://{addr}");
    static OPEN: AtomicUsize = AtomicUsize::new(0);
    for s in l.incoming().flatten() {
        // Past the limit a client is refused, not queued: each connection may hold a large transcript in memory.
        if OPEN.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            OPEN.fetch_sub(1, Ordering::SeqCst);
            let mut s = s;
            let _ = write!(s, "HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        }
        std::thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(s)));
            OPEN.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

fn handle(mut s: TcpStream) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    s.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut r = BufReader::new(s.try_clone()?).take(MAX_HEAD);
    let mut first = String::new();
    r.read_line(&mut first)?;
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let parts: Vec<&str> = first.split_whitespace().collect();
    let (method, path) = (parts.first().copied().unwrap_or(""), parts.get(1).copied().unwrap_or(""));
    let (code, body) = if len > MAX_BODY {
        (413, json!({ "error": "body too large" }))
    } else {
        // Read as it arrives: a client only announcing a large body must not get that much memory.
        r.set_limit(len as u64);
        let mut buf = vec![];
        r.read_to_end(&mut buf)?;
        route(method, path, &buf)
    };
    let text = body.to_string();
    write!(
        s,
        "HTTP/1.1 {code} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        if code == 200 { "OK" } else { "Error" },
        text.len()
    )
}

pub fn route(method: &str, path: &str, body: &[u8]) -> (u16, Value) {
    if method == "GET" && path == "/health" {
        return (200, json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }));
    }
    if method != "POST" {
        return (404, json!({ "error": "not found" }));
    }
    let Ok(req) = serde_json::from_slice::<Value>(body) else { return (400, json!({ "error": "body must be JSON" })) };
    let raw = match &req["transcript"] {
        Value::String(s) => s.clone(),
        Value::Null => return (400, json!({ "error": "missing transcript" })),
        other => other.to_string(),
    };
    let format = req["format"].as_str().and_then(Format::parse);
    let num = |k: &str, d: u64| req[k].as_u64().unwrap_or(d) as usize;
    let (pack, t) = crate::build_from_str(&raw, format);
    match path {
        "/v1/pack" => {
            let summary = req["summary"].as_str();
            let text = render::render(&pack, &Options { budget: num("budget", 4000), missing_from: summary, ..Default::default() });
            let report = crate::verify::verify(&pack, summary.unwrap_or(&text), None);
            (200, json!({ "pack": pack, "text": text, "report": report }))
        }
        "/v1/handoff" => (200, json!({ "text": crate::handoff(&pack, req["task"].as_str().unwrap_or(""), num("budget", 2000)) })),
        "/v1/search" => {
            let hits: Vec<Value> = crate::search(&t.events, req["query"].as_str().unwrap_or(""), num("limit", 12))
                .into_iter()
                .map(|h| json!({ "n": h.n, "label": h.label, "snippet": h.snippet }))
                .collect();
            (200, json!({ "hits": hits }))
        }
        _ => (404, json!({ "error": "not found" })),
    }
}
