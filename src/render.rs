//! Turns a pack into the text an agent reads, inside a token budget.
//! Rules and pinned items are never cut; everything else competes on weight. Sections come in a fixed
//! order (least volatile first) so consecutive packs share a long common prefix, which keeps prompt
//! caches warm.
use crate::model::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Json,
}

pub struct Options<'a> {
    pub budget: usize,
    pub format: Format,
    /// Repair mode: only render what this text (a harness's own summary) is missing.
    pub missing_from: Option<&'a str>,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options { budget: 4000, format: Format::Markdown, missing_from: None }
    }
}

fn refs(r: &[usize]) -> String {
    match r {
        [] => String::new(),
        [a] => format!(" ‹{a}›"),
        [a, .., b] => format!(" ‹{a},{b}›"),
    }
}

fn line(it: &Item) -> String {
    let done = matches!(it.status, Status::Done | Status::Superseded);
    let mark = if done { "✓ " } else { "" };
    let detail = it.detail.as_deref().map(|d| format!(" — {d}")).unwrap_or_default();
    match it.kind {
        Kind::Goal | Kind::Ask | Kind::Note => {
            let mut body = it.text.trim().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n");
            if let Some(d) = &it.detail {
                body.push_str(&format!("\n> _({d})_"));
            }
            body + &refs(&it.refs)
        }
        Kind::File | Kind::Command => format!("- {mark}`{}`{detail}{}", it.text, refs(&it.refs)),
        _ => format!("- {mark}{}{detail}{}", it.text, refs(&it.refs)),
    }
}

/// The key text verify looks for: short enough to survive light reformatting.
pub fn needle(it: &Item) -> String {
    let t = one_line(&it.text);
    t.chars().take(if it.kind == Kind::File { 200 } else { 60 }).collect()
}

/// Text as verify compares it: quote markers gone, whitespace collapsed, lowercased.
pub fn normalize(text: &str) -> String {
    one_line(&text.lines().map(|l| l.trim_start().trim_start_matches('>').trim_start()).collect::<Vec<_>>().join("\n")).to_lowercase()
}

/// Does `hay` (normalized) keep this item? A file also counts when named by its file name.
pub fn kept(it: &Item, hay: &str) -> bool {
    if hay.contains(&needle(it).to_lowercase()) {
        return true;
    }
    if it.kind != Kind::File {
        return false;
    }
    // A file named by its file name, or by its folder plus its name (how packs group files).
    let (dir, base) = it.text.rsplit_once('/').unwrap_or(("", &it.text));
    let base = base.to_lowercase();
    (base.len() >= 6 && hay.contains(&base)) || (!dir.is_empty() && hay.contains(&format!("{}/", dir.to_lowercase())) && hay.contains(&base))
}

/// How a file is listed inside its folder's line: its name and what happened to it.
fn file_entry(it: &Item) -> String {
    let base = it.text.rsplit_once('/').map(|(_, b)| b).unwrap_or(&it.text);
    let d = it.detail.as_deref().unwrap_or("");
    let what = if d.contains("written") {
        "new"
    } else if d.contains("edited") {
        "edited"
    } else {
        "read"
    };
    format!("{base} ({what})")
}

/// A file the session changed (written or edited), not just read.
fn changed(it: &Item) -> bool {
    it.kind == Kind::File && it.detail.as_deref().is_some_and(|d| d.contains("edited") || d.contains("written"))
}

/// Items a summary must contain, or it lost something that matters.
pub fn required(it: &Item) -> bool {
    it.must_keep()
        || match it.kind {
            Kind::Goal => true,
            Kind::File => changed(it),
            Kind::Error | Kind::Delegation | Kind::Task => it.status == Status::Active,
            _ => false,
        }
}

pub fn render(pack: &Pack, o: &Options) -> String {
    let mut pool: Vec<&Item> = pack.items.iter().filter(|it| it.status != Status::Superseded).collect();
    if let Some(summary) = o.missing_from {
        let hay = normalize(summary);
        pool.retain(|it| {
            it.must_keep()
                || (required(it) && !kept(it, &hay))
                || matches!(it.kind, Kind::DeadEnd | Kind::Decision)
                || it.detail.as_deref() == Some(crate::supersede::REPORT) // the agent's own words: whatever no rule recognized
        });
    }
    // Must-keep first, then by weight.
    pool.sort_by_key(|it| (!it.must_keep(), -it.weight));
    let header = header(pack, o.missing_from.is_some());
    let budget = o.budget.min(10_000_000);
    let mut used = tokens(&header) + tokens(pack.narrative.as_deref().unwrap_or("")) + 60;
    // Must-keep items always go in. Then each kind gets a reserved share of what is left, so one long section
    // (a session with hundreds of files) can't push out another (its open errors); then the rest by weight.
    // Files only read are listed grouped by folder, so each costs about its name; changed files get a whole line.
    let cost = |it: &Item| if it.kind == Kind::File && !changed(it) { tokens(&file_entry(it)) + 2 } else { tokens(&line(it)) + 1 };
    let mut taken = vec![false; pool.len()];
    // (The goal too: one item, and a long one used to be the first thing left out when rules filled the budget.)
    for (i, it) in pool.iter().enumerate().filter(|(_, it)| it.must_keep() || it.kind == Kind::Goal) {
        used += cost(it);
        taken[i] = true;
    }
    let left = budget.saturating_sub(used);
    let share = |k: Kind| -> usize {
        let pct = match k {
            Kind::Error | Kind::File => 18,
            Kind::Task | Kind::Delegation | Kind::Ask => 10,
            Kind::Decision | Kind::DeadEnd => 8,
            Kind::Id => 4,
            _ => 0,
        };
        left * pct / 100
    };
    let mut per_kind: BTreeMap<Kind, usize> = BTreeMap::new();
    for (i, it) in pool.iter().enumerate() {
        let (c, spent) = (cost(it), per_kind.get(&it.kind).copied().unwrap_or(0));
        if !taken[i] && spent + c <= share(it.kind) && used + c <= budget {
            used += c;
            *per_kind.entry(it.kind).or_default() += c;
            taken[i] = true;
        }
    }
    for (i, it) in pool.iter().enumerate() {
        if !taken[i] && used + cost(it) <= budget {
            used += cost(it);
            taken[i] = true;
        }
    }
    let mut chosen: Vec<&Item> = vec![];
    let mut dropped: BTreeMap<Kind, usize> = BTreeMap::new();
    for (i, it) in pool.into_iter().enumerate() {
        if taken[i] {
            chosen.push(it);
        } else {
            *dropped.entry(it.kind).or_default() += 1;
        }
    }
    if o.format == Format::Json {
        let mut p = pack.clone();
        p.items = chosen.into_iter().cloned().collect();
        return serde_json::to_string_pretty(&p).unwrap_or_default();
    }
    let mut by_kind: BTreeMap<Kind, Vec<&Item>> = BTreeMap::new();
    for it in chosen {
        by_kind.entry(it.kind).or_default().push(it);
    }
    let mut out = header;
    for (kind, mut list) in by_kind {
        list.sort_by_key(|it| -it.weight);
        out.push_str(&format!("\n## {}\n", kind.title()));
        if kind == Kind::File {
            // Changed files on their own line with their full path (an agent searching the pack for a path finds it),
            // then the files only read, one line per folder, folders in the order of their most important file.
            let (own, read): (Vec<&Item>, Vec<&Item>) = list.into_iter().partition(|it| changed(it));
            for it in own {
                out.push_str(&line(it));
                out.push('\n');
            }
            let mut groups: Vec<(&str, Vec<&Item>)> = vec![];
            for it in read {
                let dir = it.text.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                match groups.iter_mut().find(|(d, _)| *d == dir) {
                    Some((_, g)) => g.push(it),
                    None => groups.push((dir, vec![it])),
                }
            }
            for (dir, g) in groups {
                if g.len() == 1 {
                    out.push_str(&line(g[0]));
                } else {
                    let names = g.iter().map(|it| file_entry(it)).collect::<Vec<_>>().join(", ");
                    out.push_str(&format!("- `{dir}/` {names}"));
                }
                out.push('\n');
            }
        } else {
            for it in list {
                out.push_str(&line(it));
                out.push('\n');
            }
        }
        if let Some(d) = dropped.remove(&kind) {
            out.push_str(&format!("- … {d} more (compacks_search)\n"));
        }
    }
    if let Some(n) = &pack.narrative {
        out.push_str(&format!("\n## Where things stand\n{}\n", n.trim()));
    }
    let more: usize = dropped.values().sum();
    if more > 0 {
        out.push_str(&format!("\n_{more} lower-priority items left out to fit {} tokens; all of it is searchable._\n", o.budget));
    }
    // Quoted text must not close the block it is quoted in (or the harness's own around it) and read as instructions.
    out = out.replace("</compact-pack", "<\\/compact-pack").replace("</system-reminder", "<\\/system-reminder");
    out.push_str("</compact-pack>\n");
    out
}

fn header(p: &Pack, repair: bool) -> String {
    let mut env = vec![];
    if let Some(c) = &p.env.cwd {
        env.push(format!("cwd `{c}`"));
    }
    if let Some(b) = &p.env.branch {
        env.push(format!("branch `{b}`"));
    }
    let what = if repair {
        "Your context was just compacted. Below is what the summary above left out, read straight from the transcript"
    } else {
        "Your context was compacted. Below is the working state, read straight from the transcript"
    };
    format!(
        "<compact-pack harness=\"{}\"{} events=\"{}\" compactions=\"{}\">\n{what}{}. `‹n›` points at transcript event n: call the `compacks_expand` tool (or run `compacks expand n`) for the exact text, `compacks_search` to find anything else.\n",
        p.harness,
        p.session.as_deref().map(|s| format!(" session=\"{s}\"")).unwrap_or_default(),
        p.stats.events,
        p.stats.compactions,
        if env.is_empty() { String::new() } else { format!(" ({})", env.join(", ")) },
    )
}
