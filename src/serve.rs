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

const MAX_BODY: usize = 256 * 1024 * 1024;

pub fn run(addr: &str) -> Result<(), String> {
    let l = TcpListener::bind(addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    eprintln!("compacks: listening on http://{addr}");
    for s in l.incoming().flatten() {
        std::thread::spawn(move || {
            let _ = handle(s);
        });
    }
    Ok(())
}

fn handle(mut s: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(s.try_clone()?);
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
        let mut buf = vec![0; len];
        r.read_exact(&mut buf)?;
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
