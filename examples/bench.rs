//! Benchmark on real transcripts: for every compaction a harness did, which facts did its own summary
//! keep, and which does the Compacks pack keep? Also writes the pre-compaction windows so other methods
//! (published compaction prompts, memory systems) can be scored on exactly the same input.
//!
//!   cargo run --release --example bench -- <out_dir> <transcript.jsonl>...
//!
//! Writes <out_dir>/native.jsonl (one line per compaction, numbers only: no transcript text) and
//! <out_dir>/windows/<id>.txt + <id>.pack.json (the window as plain text, and its facts).
use compacks::model::*;
use compacks::render::{self, Options, required};
use compacks::verify::verify;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const WINDOW_CHARS: usize = 100_000;

fn by_kind(pack: &Pack, text: &str) -> BTreeMap<String, (usize, usize)> {
    let hay = one_line(text).to_lowercase();
    let mut m: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for it in pack.items.iter().filter(|i| required(i) && i.status != Status::Superseded) {
        let e = m.entry(format!("{:?}", it.kind).to_lowercase()).or_default();
        e.1 += 1;
        if render::kept(it, &hay) {
            e.0 += 1;
        }
    }
    m
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = Path::new(&args[0]);
    fs::create_dir_all(out.join("windows")).unwrap();
    let mut native = String::new();
    for path in &args[1..] {
        let Ok(t) = compacks::adapters::load(Path::new(path), None) else { continue };
        let ev = &t.events;
        let bounds: Vec<usize> = ev.iter().enumerate().filter_map(|(i, e)| matches!(&e.kind, EventKind::Summary(s) if s.len() > 300).then_some(i)).collect();
        let mut prev = 0usize;
        for (k, &i) in bounds.iter().enumerate() {
            let EventKind::Summary(summary) = &ev[i].kind else { continue };
            // What the harness had in its context: everything since its previous compaction.
            let window = &ev[prev..i];
            prev = i + 1;
            if window.iter().filter(|e| matches!(e.kind, EventKind::User(_))).count() == 0 {
                continue;
            }
            let id = format!("{:08x}-{k:02}", fnv(path) as u32);
            let mut wpack = compacks::extract::extract(window, t.format.name());
            // A window's first message is only the session's goal when the window starts the session.
            if k > 0 {
                wpack.items.retain(|i| i.kind != Kind::Goal);
            }
            let full = compacks::extract::extract(&ev[..i], t.format.name());
            let ours = render::render(&full, &Options { budget: 4000, ..Default::default() });
            let ours2k = render::render(&full, &Options { budget: 2000, ..Default::default() });
            let n = verify(&wpack, summary, None);
            // Where the window ends in the source (local only, for running other systems on the same cut), and its facts.
            fs::write(out.join("windows").join(format!("{id}.src.json")), json!({ "path": path, "line": ev[i].n }).to_string()).unwrap();
            let wfacts: Vec<serde_json::Value> = wpack.items.iter().filter(|i| required(i)).map(|i| json!({ "kind": i.kind, "text": i.text })).collect();
            fs::write(out.join("windows").join(format!("{id}.wfacts.json")), serde_json::to_string(&wfacts).unwrap()).unwrap();
            fs::write(out.join("windows").join(format!("{id}.ours.txt")), &ours).unwrap();
            fs::write(out.join("windows").join(format!("{id}.ours800.txt")), render::render(&full, &Options { budget: 800, ..Default::default() })).unwrap();
            // What the hook actually injects after a compaction: only what the harness summary left out.
            fs::write(
                out.join("windows").join(format!("{id}.repair.txt")),
                render::render(&full, &Options { budget: 4000, missing_from: Some(summary), ..Default::default() }),
            )
            .unwrap();
            // Facts the native summary lost by exact match, for the semantic judge (paraphrase counts as kept there).
            let lost: Vec<serde_json::Value> = n.missing.iter().map(|m| json!({ "kind": m.kind, "text": m.text })).collect();
            fs::write(out.join("windows").join(format!("{id}.native-lost.json")), serde_json::to_string(&lost).unwrap()).unwrap();
            let o = verify(&wpack, &ours, None);
            let o2 = verify(&wpack, &ours2k, None);
            // cumulative: everything since the session started (the "telephone game" across compactions)
            let cum = verify(&full, summary, None);
            let window_tokens: usize = window.iter().map(|e| tokens(&e.kind.text())).sum();
            native.push_str(
                &json!({
                    "id": id, "harness": t.format.name(), "compaction": k + 1, "window_events": window.len(), "window_tokens": window_tokens,
                    "required": n.required,
                    "native": { "kept": n.kept, "tokens": tokens(summary), "by_kind": by_kind(&wpack, summary) },
                    "compacks": { "kept": o.kept, "tokens": tokens(&ours), "by_kind": by_kind(&wpack, &ours) },
                    "compacks_2k": { "kept": o2.kept, "tokens": tokens(&ours2k) },
                    "cumulative": { "required": cum.required, "native_kept": cum.kept, "compacks_kept": verify(&full, &ours, None).kept },
                })
                .to_string(),
            );
            native.push('\n');
            // The window for prompt-based methods: its newest WINDOW_CHARS of text, and the facts in exactly that text.
            let mut used = 0;
            let start = window.iter().rposition(|e| {
                used += e.kind.text().len() + 24;
                used > WINDOW_CHARS
            });
            let slice = &window[start.map(|s| s + 1).unwrap_or(0)..];
            let text: String = slice.iter().map(|e| format!("[{}] {}\n", e.kind.label(), clip(&e.kind.text(), 4000))).collect();
            let spack = compacks::extract::extract(slice, t.format.name());
            fs::write(out.join("windows").join(format!("{id}.txt")), text).unwrap();
            let mut spack = spack;
            if start.is_some() || k > 0 {
                spack.items.retain(|i| i.kind != Kind::Goal);
            }
            // The facts each method must keep, as plain text, for the judge.
            let facts: Vec<serde_json::Value> =
                spack.items.iter().filter(|i| required(i)).map(|i| json!({ "id": i.id, "kind": i.kind, "text": i.text })).collect();
            fs::write(out.join("windows").join(format!("{id}.facts.json")), serde_json::to_string(&facts).unwrap()).unwrap();
            fs::write(out.join("windows").join(format!("{id}.summary.txt")), summary).unwrap();
            fs::write(out.join("windows").join(format!("{id}.pack.json")), serde_json::to_string(&spack).unwrap()).unwrap();
            fs::write(out.join("windows").join(format!("{id}.compacks.txt")), render::render(&spack, &Options { budget: 4000, ..Default::default() })).unwrap();
        }
    }
    fs::write(out.join("native.jsonl"), native).unwrap();
}
