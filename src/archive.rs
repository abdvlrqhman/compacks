//! The archive: memory brought in from elsewhere (an older memory store, notes, past session cards) that stays
//! searchable and expandable but is never injected into packs, briefs or handoffs. One JSONL file per project,
//! next to its pins: `projects/<name>-<hash>/archive.jsonl`.
use crate::{arabic, model::clip, model::one_line, redact::redact, store};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    /// turn, commit, session, summary, imported, decision, … (free text).
    #[serde(default = "default_kind")]
    pub kind: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// When it happened: Unix seconds or milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

fn default_kind() -> String {
    "imported".into()
}

impl Entry {
    /// `at` as Unix seconds, whichever unit it came in.
    pub fn secs(&self) -> i64 {
        self.at.map(|a| if a > 100_000_000_000 { a / 1000 } else { a }).unwrap_or(0)
    }
    fn haystack(&self) -> String {
        format!("{} {} {}", self.text, self.detail.as_deref().unwrap_or(""), self.files.join(" "))
    }
}

pub fn path(cwd: &Path) -> PathBuf {
    store::project_dir(cwd).join("archive.jsonl")
}

pub fn load(cwd: &Path) -> Vec<Entry> {
    std::fs::read_to_string(path(cwd)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn save(cwd: &Path, entries: &[Entry]) -> Result<(), String> {
    let body: String = entries.iter().map(|e| serde_json::to_string(e).unwrap_or_default() + "\n").collect();
    store::write_atomic(&path(cwd), &body)
}

pub struct Imported {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

/// Merge a JSONL file of entries into this project's archive. Idempotent by id: importing again updates in place.
/// Every entry is redacted on the way in.
pub fn import(cwd: &Path, file: &Path) -> Result<Imported, String> {
    let raw = std::fs::read_to_string(file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let mut entries = load(cwd);
    let mut at: HashMap<String, usize> = entries.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect();
    let mut r = Imported { added: 0, updated: 0, skipped: 0 };
    for line in raw.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(mut e) = serde_json::from_str::<Entry>(line) else {
            r.skipped += 1;
            continue;
        };
        if e.id.trim().is_empty() || e.text.trim().is_empty() {
            r.skipped += 1;
            continue;
        }
        e.text = redact(&e.text);
        e.detail = e.detail.as_deref().map(redact);
        match at.get(&e.id) {
            Some(&i) => {
                entries[i] = e;
                r.updated += 1;
            }
            None => {
                at.insert(e.id.clone(), entries.len());
                entries.push(e);
                r.added += 1;
            }
        }
    }
    save(cwd, &entries)?;
    Ok(r)
}

/// Remove entries by id; returns how many went.
pub fn remove(cwd: &Path, ids: &[String]) -> Result<usize, String> {
    let entries = load(cwd);
    let kept: Vec<Entry> = entries.iter().filter(|e| !ids.contains(&e.id)).cloned().collect();
    let gone = entries.len() - kept.len();
    if gone > 0 {
        save(cwd, &kept)?;
    }
    Ok(gone)
}

/// Empty this project's archive; returns how many entries it held.
pub fn clear(cwd: &Path) -> Result<usize, String> {
    let n = load(cwd).len();
    let p = path(cwd);
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    Ok(n)
}

pub fn get(cwd: &Path, id: &str) -> Option<Entry> {
    load(cwd).into_iter().find(|e| e.id == id)
}

/// The full text of an entry, for expand.
pub fn show(e: &Entry) -> String {
    let mut out = format!("── archive:{} {}{} ──\n{}\n", e.kind, e.id, date(e.secs()).map(|d| format!(" · {d}")).unwrap_or_default(), e.text);
    if let Some(d) = &e.detail {
        out.push_str(&format!("{d}\n"));
    }
    if !e.files.is_empty() {
        out.push_str(&format!("files: {}\n", e.files.join(", ")));
    }
    out
}

pub struct Hit {
    pub secs: i64,
    pub line: String,
    /// Only some of the query's words matched.
    pub partial: bool,
}

/// Entries containing every term (case-insensitive, Arabic normalized), newest first; then, when those are fewer
/// than `max`, entries containing at least half of the terms, most matched words first, marked partial.
pub fn hits(cwd: &Path, terms: &[String], max: usize) -> Vec<Hit> {
    if terms.is_empty() {
        return vec![];
    }
    let mut scored: Vec<(usize, Hit)> = vec![];
    for e in load(cwd) {
        let hay = e.haystack();
        let low = arabic(&hay.to_lowercase());
        let matched: Vec<&String> = terms.iter().filter(|t| low.contains(t.as_str())).collect();
        let partial = matched.len() < terms.len();
        if matched.is_empty() || (partial && (terms.len() < 2 || matched.len() * 2 < terms.len())) {
            continue;
        }
        // Quoted as written unless Arabic normalization changed the text's length.
        let shown = if low.len() == hay.to_lowercase().len() { &hay } else { &low };
        let at = low.find(matched[0].as_str()).unwrap_or(0);
        let start = shown.char_indices().map(|(i, _)| i).take_while(|i| *i + 120 <= at).last().unwrap_or(0);
        let snippet = clip(&one_line(&shown[start..]), 260);
        let note = if partial { format!(" (partial: {}/{} words)", matched.len(), terms.len()) } else { String::new() };
        let line = format!("archive:{} {}{}{note}: {snippet}", e.kind, e.id, date(e.secs()).map(|d| format!(" · {d}")).unwrap_or_default());
        scored.push((matched.len(), Hit { secs: e.secs(), line, partial }));
    }
    scored.sort_by_key(|(m, h)| (std::cmp::Reverse(*m), std::cmp::Reverse(h.secs)));
    scored.into_iter().map(|(_, h)| h).take(max).collect()
}

/// "YYYY-MM-DD" for Unix seconds (UTC), none for 0.
pub fn date(secs: i64) -> Option<String> {
    if secs <= 0 {
        return None;
    }
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = secs / 86_400 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    Some(format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        assert_eq!(super::date(0), None);
        assert_eq!(super::date(1_797_638_400).as_deref(), Some("2026-12-19"));
        assert_eq!(super::date(951_782_400).as_deref(), Some("2000-02-29"));
    }
}
