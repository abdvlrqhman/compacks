//! `compacks report`: how much your harness's own compactions lost, across every session on this machine, and what
//! Compacks keeps instead. Numbers only: no transcript text leaves this command, so the output can be shared.
use crate::model::*;
use crate::render::{self, Options, required};
use crate::verify::verify;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize)]
pub struct Kept {
    pub kept: usize,
    pub median_tokens: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub sessions: usize,
    pub compactions: usize,
    /// Required facts created since each compaction's previous one (the same measure as docs/benchmarks.md).
    pub facts: usize,
    pub by_harness: BTreeMap<String, usize>,
    /// The harness's own summary, the Compacks pack (4000-token budget), and the summary plus Compacks' repair.
    pub native: Kept,
    pub pack: Kept,
    pub summary_plus_repair: Kept,
    /// kind -> (kept by the summary, kept by the pack, total)
    pub by_kind: BTreeMap<String, (usize, usize, usize)>,
    /// Everything since each session started, through every compaction so far: (required, summary kept, pack kept).
    pub cumulative: (usize, usize, usize),
}

/// Transcripts on this machine that may hold compactions: Claude Code, Codex, DevDash.
pub fn discover() -> Vec<PathBuf> {
    let mut files = vec![];
    for e in std::fs::read_dir(crate::store::claude_dir().join("projects")).into_iter().flatten().flatten() {
        crate::store::walk(&e.path(), &mut files, 0);
    }
    crate::store::walk(&crate::store::codex_dir().join("sessions"), &mut files, 3);
    crate::store::walk(&crate::store::home_dir().join(".local/share/devdash/sessions"), &mut files, 0);
    files
}

/// The file mentions a compaction somewhere (checked line by line, without parsing).
fn has_compaction(p: &Path) -> bool {
    let found = std::cell::Cell::new(false);
    let _ = crate::adapters::load_filtered(p, None, &|l: &str| {
        if !found.get() && (l.contains("\"isCompactSummary\":true") || l.contains("\"type\":\"compacted\"") || l.contains("\"type\":\"summary\"")) {
            found.set(true);
        }
        false
    });
    found.get()
}

fn median(mut v: Vec<usize>) -> usize {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

pub fn report(files: &[PathBuf]) -> Totals {
    let mut t = Totals::default();
    let (mut nt, mut pt, mut rt) = (vec![], vec![], vec![]);
    for path in files.iter().filter(|p| has_compaction(p)) {
        let Ok(tr) = crate::adapters::load(path, None) else { continue };
        let ev = &tr.events;
        let bounds: Vec<usize> = ev.iter().enumerate().filter_map(|(i, e)| matches!(&e.kind, EventKind::Summary(s) if s.len() > 300).then_some(i)).collect();
        let mut prev = 0usize;
        let mut counted = false;
        for (k, &i) in bounds.iter().enumerate() {
            let EventKind::Summary(summary) = &ev[i].kind else { continue };
            // What the harness had in context: everything since its previous compaction.
            let window = &ev[prev..i];
            prev = i + 1;
            if !window.iter().any(|e| matches!(e.kind, EventKind::User(_))) {
                continue;
            }
            let mut wpack = crate::extract::extract(window, tr.format.name());
            if k > 0 {
                wpack.items.retain(|it| it.kind != Kind::Goal); // a later window's first message isn't the goal
            }
            let full = crate::extract::extract(&ev[..i], tr.format.name());
            let pack = render::render(&full, &Options { budget: 4000, ..Default::default() });
            let repair = render::render(&full, &Options { budget: 4000, missing_from: Some(summary), ..Default::default() });
            let (n, p) = (verify(&wpack, summary, None), verify(&wpack, &pack, None));
            let r = verify(&wpack, &format!("{summary}\n{repair}"), None);
            t.compactions += 1;
            counted = true;
            *t.by_harness.entry(tr.format.name().to_string()).or_default() += 1;
            t.facts += n.required;
            t.native.kept += n.kept;
            t.pack.kept += p.kept;
            t.summary_plus_repair.kept += r.kept;
            nt.push(tokens(summary));
            pt.push(tokens(&pack));
            rt.push(tokens(&repair));
            let (hs, hp) = (render::normalize(summary), render::normalize(&pack));
            for it in wpack.items.iter().filter(|it| required(it)) {
                let e = t.by_kind.entry(format!("{:?}", it.kind).to_lowercase()).or_default();
                e.0 += render::kept(it, &hs) as usize;
                e.1 += render::kept(it, &hp) as usize;
                e.2 += 1;
            }
            let c = verify(&full, summary, None);
            t.cumulative.0 += c.required;
            t.cumulative.1 += c.kept;
            t.cumulative.2 += verify(&full, &pack, None).kept;
        }
        t.sessions += counted as usize;
    }
    t.native.median_tokens = median(nt);
    t.pack.median_tokens = median(pt);
    t.summary_plus_repair.median_tokens = median(rt);
    t
}
