//! Compacks: compaction that keeps what matters, for any AI agent harness.
//!
//! ```text
//! transcript ──adapters──▶ events ──extract──▶ pack ──distill (optional LLM)──▶ pack
//!                                                │
//!                                   render (budget) ──▶ text the agent reads ──verify──▶ report
//! ```
//! Library entry points: [`build`], [`render::render`], [`verify::verify`], [`search`], [`expand`], [`handoff`].
pub mod adapters;
pub mod archive;
pub mod distill;
pub mod extract;
pub mod hooks;
pub mod install;
pub mod mcp;
pub mod model;
pub mod path;
pub mod redact;
pub mod render;
pub mod report;
pub mod serve;
pub mod store;
pub mod supersede;
pub mod ui;
pub mod update;
pub mod verify;

use adapters::{Format, Transcript};
use model::*;
use std::path::Path;

/// Build the pack for a transcript: extract, then add the pins and earlier model output saved for it.
pub fn build(path: &Path, format: Option<Format>) -> Result<(Pack, Transcript), String> {
    let t = adapters::load(path, format)?;
    let mut pack = extract::extract(&t.events, t.format.name());
    pack.transcript = Some(path.to_string_lossy().into_owned());
    attach(&mut pack);
    supersede::apply(&mut pack, &t.events);
    Ok((pack, t))
}

/// Build a pack from transcript text already in memory (HTTP server, library callers).
pub fn build_from_str(raw: &str, format: Option<Format>) -> (Pack, Transcript) {
    let t = adapters::parse(raw, format.unwrap_or_else(|| adapters::detect(raw)));
    let mut pack = extract::extract(&t.events, t.format.name());
    supersede::apply(&mut pack, &t.events);
    (pack, t)
}

/// Add stored pins (project + session) and keep what `distill` and child agents added earlier.
pub fn attach(pack: &mut Pack) {
    let key = store::session_key(pack);
    let mut known = None;
    if let Some(old) = store::load_pack(&key) {
        known = old.env.project;
        pack.narrative = old.narrative;
        let kept: Vec<Item> = old.items.into_iter().filter(|i| matches!(i.source, Source::Llm | Source::Child)).collect();
        pack.items.extend(kept);
    }
    let cwd = pack.env.cwd.clone().map(std::path::PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    // (Only while the folder is there: a removed worktree no longer says which project it was part of.)
    let project = cwd.exists().then(|| store::project_root(&cwd).to_string_lossy().into_owned());
    pack.env.project = project.or(known);
    pack.items.extend(store::pins(&cwd, Some(&key)));
    extract::dedupe(&mut pack.items);
}

/// What pinning changed: earlier pins the new one surely replaces (retired, kept as history), and ones it may
/// replace (left alone: pass `replaces` to retire one).
pub struct Pinned {
    /// The pin as stored (secrets redacted): echo this, never the input.
    pub stored: Item,
    pub retired: Vec<Item>,
    pub similar: Vec<Item>,
}

/// Pin `item` (and retire `replaces`, an id or exact text, when given).
pub fn pin(cwd: &Path, session: Option<&str>, scope: store::Scope, item: &Item, replaces: Option<&str>) -> Result<Pinned, String> {
    // Redacted before anything else, so every echo of it (CLI, MCP reply) is the stored, redacted text.
    let mut item = item.clone();
    item.text = redact::redact(&item.text);
    item.detail = item.detail.as_deref().map(redact::redact);
    let item = &item;
    let mut out = Pinned { stored: item.clone(), retired: vec![], similar: vec![] };
    let why = format!("replaced by: {}", clip(&item.text, 160));
    if let Some(r) = replaces.filter(|r| !r.trim().is_empty()) {
        out.retired.push(store::retire_with(cwd, session, r, &why)?.0);
    }
    if supersede::replaceable(item.kind) {
        for old in store::pins(cwd, session).into_iter().filter(|p| supersede::replaceable(p.kind) && p.id != item.id) {
            match supersede::compare(&item.text, &old.text) {
                Some(supersede::Match::Sure(_)) => out.retired.push(store::retire_with(cwd, session, &old.id, &why)?.0),
                Some(supersede::Match::Maybe) => {
                    // A probable replacement (a changed value, or a change word) marks the old pin for later sessions.
                    if supersede::probable(&item.text, &old.text) && old.detail.is_none() {
                        let mut marked = old.clone();
                        marked.detail = Some(format!("may be outdated: a newer pin says “{}”", clip(&item.text, 160)));
                        store::add_pin(cwd, session, store::scope_of(session, &marked.id), &marked)?;
                    }
                    out.similar.push(old)
                }
                None => {}
            }
        }
    }
    store::add_pin(cwd, session, scope, item)?;
    Ok(out)
}

pub struct Hit {
    pub n: usize,
    pub label: &'static str,
    pub snippet: String,
}

/// Arabic as searched (same rules as DevDash's memory): no tashkeel or tatweel, one alef, ى as ي, ة as ه, and a
/// word's article or one-letter prefix off when four letters or more are left (والميموري → ميموري). Other text unchanged.
pub fn arabic(t: &str) -> String {
    if !t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        return t.to_string();
    }
    let tashkeel = |c: char| matches!(c, '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06DC}' | '\u{06DF}'..='\u{06E8}' | '\u{06EA}'..='\u{06ED}' | '\u{0640}');
    let letters: String = t
        .chars()
        .filter(|c| !tashkeel(*c))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .collect();
    const PREFIXES: [&str; 11] = ["وال", "بال", "كال", "فال", "لل", "ال", "و", "ف", "ب", "ل", "ك"];
    let is_letter = |c: char| ('\u{0621}'..='\u{064A}').contains(&c);
    let mut out = String::with_capacity(letters.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let n = word.chars().count();
        let cut = PREFIXES.iter().find(|p| word.starts_with(*p) && n - p.chars().count() >= 4).map(|p| p.len()).unwrap_or(0);
        out.push_str(&word[cut..]);
        word.clear();
    };
    for c in letters.chars() {
        if is_letter(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Every event containing all the words of `query` (case-insensitive, Arabic normalized), newest first.
pub fn search(events: &[Event], query: &str, limit: usize) -> Vec<Hit> {
    let terms: Vec<String> = arabic(&query.to_lowercase()).split_whitespace().map(String::from).collect();
    if terms.is_empty() {
        return vec![];
    }
    let mut hits = vec![];
    for e in events.iter().rev() {
        let raw = e.kind.text();
        let low = arabic(&raw.to_lowercase());
        if !terms.iter().all(|t| low.contains(t.as_str())) {
            continue;
        }
        // Redacted before it is lowercased or normalized: case-folding a token first can make it look like a word.
        let raw = redact::redact(&raw);
        let low = arabic(&raw.to_lowercase());
        // Arabic text is matched and quoted in its normalized form; anything else as written.
        let text = if low.len() == raw.to_lowercase().len() { raw } else { low.clone() };
        if !terms.iter().all(|t| low.contains(t.as_str())) {
            continue;
        }
        let at = low.find(terms[0].as_str()).unwrap_or(0);
        let start = text.char_indices().map(|(i, _)| i).take_while(|i| *i + 120 <= at).last().unwrap_or(0);
        let snippet: String = text[start..].chars().take(260).collect();
        hits.push(Hit { n: e.n, label: e.kind.label(), snippet: one_line(&snippet) });
        if hits.len() >= limit {
            break;
        }
    }
    hits
}

/// Case-insensitive ASCII substring test without allocating.
fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else { return true };
    let (lo, up, n) = (first.to_ascii_lowercase(), first.to_ascii_uppercase(), needle.len());
    let mut i = 0;
    // Jump between candidates for the first byte, then compare the rest.
    while i + n <= hay.len() {
        match hay[i..=hay.len() - n].iter().position(|&c| c == lo || c == up) {
            Some(p) if hay[i + p..i + p + n].eq_ignore_ascii_case(needle) => return true,
            Some(p) => i += p + 1,
            None => return false,
        }
    }
    false
}

/// Search every transcript of this project (all sessions, all checkouts), newest sessions first.
/// With `budget`, stops when it runs out and says how far it got (partial results beat a killed call).
pub fn search_all(cwd: &Path, query: &str, limit: usize, budget: Option<std::time::Duration>) -> String {
    let start = std::time::Instant::now();
    let late = || budget.is_some_and(|b| start.elapsed() > b);
    let mut found = 0usize;
    let terms: Vec<String> = arabic(&query.to_lowercase()).split_whitespace().map(String::from).collect();
    let ascii = terms.iter().all(|t| t.is_ascii());
    // Only lines that could match are parsed, and ASCII terms are tested in place: no copy of each line.
    let keep = |line: &str| {
        if late() {
            return false;
        }
        if ascii {
            terms.iter().all(|t| contains_ci(line.as_bytes(), t.as_bytes()))
        } else {
            let low = arabic(&line.to_lowercase());
            terms.iter().all(|t| low.contains(t.as_str()))
        }
    };
    let files = store::all_transcripts(cwd);
    let mut searched = 0;
    // (when, line): transcript hits are dated by their file; newest first.
    let mut hits: Vec<(i64, String)> = vec![];
    for p in &files {
        if late() {
            break;
        }
        searched += 1;
        let Ok(t) = adapters::load_filtered(p, None, &keep) else { continue };
        let name = p.file_stem().map(|s| s.to_string_lossy().chars().take(8).collect::<String>()).unwrap_or_default();
        let when = std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        for h in search(&t.events, query, limit - found.min(limit)) {
            found += 1;
            hits.push((when, format!("{name} ‹{}› {}: {}", h.n, h.label, h.snippet)));
        }
        if found >= limit {
            break;
        }
    }
    // The archive gets its own share of the results (up to half, at most 8) so recent transcripts can't crowd it
    // out; whichever side has fewer hits leaves its room to the other.
    let arch = archive::hits(cwd, &terms, limit);
    let share = limit.div_ceil(2).min(8);
    let take_arch = arch.len().min(share.max(limit.saturating_sub(hits.len())));
    hits.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    hits.truncate(limit - take_arch);
    let (full, partial): (Vec<_>, Vec<_>) = arch.into_iter().take(take_arch).partition(|h| !h.partial);
    hits.extend(full.into_iter().map(|h| (h.secs, h.line)));
    hits.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    // Partial archive matches come last.
    hits.extend(partial.into_iter().map(|h| (h.secs, h.line)));
    let mut text =
        if hits.is_empty() { "no matches in any session of this project".to_string() } else { hits.into_iter().map(|(_, l)| l).collect::<Vec<_>>().join("\n") };
    if late() {
        text.push_str(&format!(
            "\n(stopped at the {} ms budget after {searched} of {} sessions, newest first: narrow the query or raise the budget)",
            budget.unwrap().as_millis(),
            files.len()
        ));
    }
    text
}

/// The exact text of event `n` (and `around` events on each side).
pub fn expand(events: &[Event], n: usize, around: usize) -> String {
    let lo = n.saturating_sub(around);
    let hi = n.saturating_add(around);
    let mut out = String::new();
    for e in events.iter().filter(|e| e.n >= lo && e.n <= hi) {
        // The exact text, minus secrets: whatever an agent reads back goes through redaction like everything else.
        out.push_str(&format!("── ‹{}› {} ──\n{}\n", e.n, e.kind.label(), clip(&redact::redact(&e.kind.text()), 20_000)));
    }
    if out.is_empty() {
        out = format!("no event ‹{n}› in this transcript\n");
    }
    out
}

/// A brief for handing a task to another agent: every rule, pin, decision and dead end, plus the
/// files, errors and identifiers that share words with the task.
pub fn handoff(pack: &Pack, task: &str, budget: usize) -> String {
    let words: Vec<String> = task.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.').filter(|w| w.len() > 3).map(str::to_lowercase).collect();
    let related = |it: &Item| {
        let t = format!("{} {}", it.text, it.detail.as_deref().unwrap_or("")).to_lowercase();
        words.iter().any(|w| t.contains(w.as_str()))
    };
    let mut p = pack.clone();
    p.items.retain(|it| {
        it.status == Status::Active
            && (it.must_keep()
                || matches!(it.kind, Kind::Decision | Kind::DeadEnd)
                || (matches!(it.kind, Kind::File | Kind::Error | Kind::Id | Kind::Task) && related(it)))
    });
    p.narrative = None;
    let body = render::render(&p, &render::Options { budget, ..Default::default() });
    let body = body.replacen(
        "Your context was compacted. Below is the working state, read straight from the transcript",
        "Handoff brief from the delegating session: its rules, decisions and dead ends, and what relates to your task",
        1,
    );
    format!("## Task\n{task}\n\n{body}")
}
