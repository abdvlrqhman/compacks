//! Newer wins. When the user changes a decision, rule or value, packs carry the latest, say what it replaced, and the
//! pin is updated for every later session. Deterministic, no model: two statements are about the same thing when
//! - only their values differ (`port 3000` → `port 4000`, a version, a URL), or one word changed with a change word
//!   (`now`, `instead`, `switch`, …) in the newer one;
//! - they say different things about the same subject (`the database is Postgres` → `the database is SQLite`);
//! - the newer one names what it replaces (`instead of Postgres`, `no longer use Redis`, `بدل Redis`);
//! - the newer one reverses the older (`deploy on Fridays` → `don't deploy on Fridays`), or repeats it with more
//!   detail (`store sessions in Redis` → `… with a 1h TTL`).
//!
//! Those retire the older statement. Statements that only share most of their words are flagged ("may be outdated")
//! and never retired: dropping something the user still needs is worse than showing both. Retired pins stay in the
//! pins file as history (`compacks pins --history`).
use crate::model::*;
use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Match {
    /// About the same thing, and the newer one wins.
    Sure(&'static str),
    /// Probably about the same thing: shown, never retired.
    Maybe,
}

/// Values a decision can change: URLs, quoted or backticked text, paths, numbers and versions.
static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://\S+|`[^`]+`|"[^"]+"|\S*[/\\]\S+|\bv?\d[\w.:%-]*"#).unwrap());
/// Values that change in place (numbers, versions, URLs); a different path or quoted name may be a second rule.
static SCALAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:https?://\S+|v?\d[\w.:%-]*)$").unwrap());
static CHANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:now|instead|switch(?:ed)?|change[ds]?|actually|from now on|anymore|no longer|update[ds]?|rather|move[ds]? to|go with|replace[ds]?)\b|بدل|الآن|دلوقتي|خلاص|غير|غيّر").unwrap()
});
static SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:the |our |we |my )?([^:=→,;!?()]{2,40}?)(?:\s+(?:is|are|should be|must be|will be|stays?)\s+|\s*(?:=|→|->|:)\s*)(\S.*)$").unwrap()
});
static REPLACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:\binstead of|\brather than|\bno longer (?:use |using |need |want )?|\bswitch(?:ed|ing)? (?:away )?from |\bmov(?:e|ed|ing) (?:away )?from |بدل(?:ا|ًا)? (?:من |عن )?)\s*([^\s,.;:!?()"`]+(?: [^\s,.;:!?()"`]+){0,2})"#).unwrap()
});
static REPLACE_WITH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\breplac(?:e|ing) ([^,.;:!?()]{2,60}?) with\b").unwrap());
static NEGATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:don't|dont|do not|never|stop|no|not|no longer|avoid)\b|(?:^|\s)(?:مش|متستخدمش|لا|بلاش)(?:\s|$)").unwrap());
const STOP: [&str; 27] = [
    "the", "a", "an", "my", "our", "your", "this", "that", "these", "those", "it", "them", "one", "two", "doing", "having", "being", "just", "only", "using",
    "of", "to", "with", "every", "all", "من", "ال",
];
const LABELS: [&str; 12] = ["rule", "rules", "note", "notes", "important", "todo", "reminder", "tip", "warning", "nb", "ps", "update"];
const PRONOUNS: [&str; 8] = ["it", "this", "that", "there", "what", "which", "he", "she"];

fn norm(t: &str) -> String {
    t.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '#').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

fn values(t: &str) -> Vec<String> {
    VALUE.find_iter(t).map(|m| m.as_str().trim_end_matches(['.', ',', ';', ')']).to_lowercase()).collect()
}

fn skeleton(t: &str) -> String {
    norm(&VALUE.replace_all(t, " # "))
}

fn words(t: &str) -> Vec<String> {
    norm(t).split(' ').filter(|w| w.chars().count() >= 3).map(String::from).collect()
}

fn subject(t: &str) -> Option<(String, String)> {
    let c = SUBJECT.captures(t.trim())?;
    let subj = norm(&c[1]);
    let first = subj.split(' ').next().unwrap_or("");
    let colon = !c[0].contains(" is ") && !c[0].contains(" are ") && c[0][c[1].len()..].trim_start().starts_with(':');
    let label = colon
        && (LABELS.contains(&subj.as_str())
            || subj.starts_with("his ")
            || subj.starts_with("her ")
            || subj.starts_with("my ")
            || c[2].split_whitespace().count() > 6);
    (!subj.is_empty() && !PRONOUNS.contains(&first) && !label && subj.chars().count() >= 2).then(|| (subj, norm(&c[2])))
}

/// Is `newer` about the same thing as `older`, and does it replace it?
pub fn compare(newer: &str, older: &str) -> Option<Match> {
    let m = same(newer, older)?;
    // A long older statement the newer one only touches holds more than it replaces: flag it, keep it.
    let (wn, wo) = (words(newer), words(older));
    let shared = wo.iter().filter(|w| wn.contains(w)).count();
    Some(if matches!(m, Match::Sure(_)) && wo.len() > 8 && shared * 5 < wo.len() * 2 { Match::Maybe } else { m })
}

fn same(newer: &str, older: &str) -> Option<Match> {
    let (n, o) = (norm(newer), norm(older));
    if n == o || n.is_empty() || o.is_empty() {
        return None;
    }
    // It names what it replaces.
    // (Where the older one says "instead of X" too, X is not something it chose.)
    let chosen = format!(" {} ", norm(&REPLACE_WITH.replace_all(&REPLACED.replace_all(older, " "), " ")));
    for c in REPLACED.captures_iter(newer).chain(REPLACE_WITH.captures_iter(newer)) {
        let gone = norm(&c[1]);
        let Some(term) = gone.split(' ').find(|w| !STOP.contains(w)) else { continue };
        if term.chars().count() >= 3 && chosen.contains(&format!(" {term} ")) {
            return Some(Match::Sure("names what it replaces"));
        }
    }
    // The same, with more detail ("store sessions in Redis" → "… in Redis with a 1h TTL").
    if n.starts_with(&format!("{o} ")) && o.split(' ').count() >= 3 {
        return Some(Match::Sure("more detail"));
    }
    let changed = CHANGE.is_match(newer);
    // Only the values differ.
    let (sn, so) = (skeleton(newer), skeleton(older));
    let (vn, vo) = (values(newer), values(older));
    if sn == so && sn.split(' ').filter(|w| *w != "#").count() >= 2 && !vn.is_empty() && vn != vo {
        let scalar = vn.iter().chain(&vo).all(|v| SCALAR.is_match(v));
        return Some(if scalar || changed { Match::Sure("value changed") } else { Match::Maybe });
    }
    // The same sentence, reversed.
    let strip = |t: &str| norm(&NEGATION.replace_all(t, " "));
    if NEGATION.is_match(newer) != NEGATION.is_match(older) && strip(newer) == strip(older) && words(&strip(newer)).len() >= 2 {
        return Some(Match::Sure("reversed"));
    }
    // A different value for the same subject.
    if let (Some((s1, p1)), Some((s2, p2))) = (subject(newer), subject(older)) {
        if s1 == s2 && p1 != p2 {
            return Some(Match::Sure("same subject"));
        }
    }
    // One word changed.
    let (bn, bo) = (norm(&CHANGE.replace_all(newer, " ")), norm(&CHANGE.replace_all(older, " "))); // "now use X" vs "use Y"
    let (tn, to): (Vec<&str>, Vec<&str>) = (bn.split(' ').collect(), bo.split(' ').collect());
    if tn.len() == to.len() && tn.len() >= 3 && tn.iter().zip(&to).filter(|(a, b)| a != b).count() == 1 {
        return Some(if changed { Match::Sure("one word changed") } else { Match::Maybe });
    }
    // Mostly the same words.
    let (wn, wo) = (words(newer), words(older));
    let shared = wo.iter().filter(|w| wn.contains(w)).count();
    (wo.len() >= 3 && wn.len() >= 3 && shared * 2 >= wn.len().max(wo.len())).then_some(Match::Maybe)
}

/// Kinds a newer statement can replace. Dead ends, tasks, files and errors are records of what happened, not choices.
pub fn replaceable(k: Kind) -> bool {
    matches!(k, Kind::Constraint | Kind::Decision | Kind::Goal | Kind::Note | Kind::Id)
}

/// The user's own sentences, with the event they came from. Questions don't decide anything.
fn statements(events: &[Event]) -> Vec<(usize, String)> {
    // A sentence ends at . ! ? followed by a space or the line's end (not inside `render.ts` or `0.2.9`).
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?؟]+(?:\s+|$)").unwrap());
    let mut out = vec![];
    for e in events {
        let EventKind::User(t) = &e.kind else { continue };
        for line in t.lines().filter(|l| !l.trim_start().starts_with(['>', '|', '`', '#'])) {
            let mut start = 0;
            let ends: Vec<usize> = END.find_iter(line).map(|m| m.end()).chain(std::iter::once(line.len())).collect();
            for end in ends {
                let s = line[start..end.max(start)].trim();
                start = end.max(start);
                if s.len() >= 8 && s.len() <= 320 && !s.ends_with(['?', '؟']) {
                    out.push((e.n, s.trim_end_matches(['.', '!']).to_string()));
                }
            }
        }
    }
    out
}

fn short(t: &str) -> String {
    clip(&one_line(t), 160)
}

/// Resolve changes inside a pack built from `events`: pins the user's newer words replace are retired (and a pin
/// with the new wording added, `replaces` set, for `persist` to store), and older transcript rules and decisions
/// a newer one replaces are dropped with a "was:" note on the newer one.
pub fn apply(pack: &mut Pack, events: &[Event]) {
    let key = crate::store::session_key(pack);
    let said = statements(events);
    let mut added = vec![];
    for pin in pack.items.iter_mut().filter(|i| i.source == Source::Pin && i.status == Status::Active && replaceable(i.kind)) {
        // Pinned in this session: only what the user said after it counts as newer.
        let cut = pin.from.as_deref().and_then(|f| f.rsplit_once('#')).filter(|(k, _)| *k == key).and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
        let mut maybe = None;
        for (n, s) in said.iter().rev().filter(|(n, _)| *n >= cut) {
            match compare(s, &pin.text) {
                Some(Match::Sure(_)) => {
                    let mut new = Item::new(pin.kind, s.clone())
                        .detail(format!("was: {} (pinned)", short(&pin.text)))
                        .refs(vec![*n])
                        .source(Source::Pin)
                        .weight(pin.weight.max(95));
                    new.replaces = Some(pin.id.clone());
                    new.from = Some(format!("{key}#{n}"));
                    pin.status = Status::Superseded;
                    added.push(new);
                    maybe = None;
                    break;
                }
                Some(Match::Maybe) if maybe.is_none() => maybe = Some((*n, s.clone())),
                _ => {}
            }
        }
        if let Some((n, s)) = maybe {
            pin.detail = Some(format!("may be outdated: newer ‹{n}› says “{}”", short(&s)));
        }
    }
    pack.items.extend(added);

    // The user's rules in the transcript: a newer one that surely replaces an older one hides it. (The agent's own
    // decisions are left alone: it restates them often, and a loose match there costs more than it saves.)
    let mut idx: Vec<usize> = (0..pack.items.len())
        .filter(|&i| {
            let it = &pack.items[i];
            it.kind == Kind::Constraint && it.source == Source::Extract && it.status == Status::Active && !it.refs.is_empty()
        })
        .collect();
    idx.sort_by_key(|&i| std::cmp::Reverse(pack.items[i].refs[0]));
    for a in 0..idx.len() {
        for b in a + 1..idx.len() {
            let (newer, older) = (idx[a], idx[b]);
            if pack.items[older].status != Status::Active
                || pack.items[newer].kind != pack.items[older].kind
                || pack.items[newer].refs[0] == pack.items[older].refs[0]
            {
                continue;
            }
            if let Some(Match::Sure(_)) = compare(&pack.items[newer].text, &pack.items[older].text) {
                let was = short(&pack.items[older].text);
                pack.items[older].status = Status::Superseded;
                let d = &mut pack.items[newer].detail;
                *d = Some(match d.take().filter(|d| !d.starts_with("older:")) {
                    Some(d) => format!("{d}; was: {was}"),
                    None => format!("was: {was}"),
                });
                break; // one statement replaces one older one; more is more likely a loose match
            }
        }
    }
}

/// Store what `apply` found: each pin the user's newer words replaced is retired (kept as history) and the new
/// wording pinned in its place, so later sessions and delegated agents start from the latest. Returns the changes.
pub fn persist(pack: &Pack) -> Vec<(String, String)> {
    let cwd = pack.env.cwd.clone().map(std::path::PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let key = crate::store::session_key(pack);
    let mut done = vec![];
    for new in pack.items.iter().filter(|i| i.source == Source::Pin && i.replaces.is_some()) {
        let old = new.replaces.as_deref().unwrap_or("");
        let Ok((gone, scope)) = crate::store::retire_with(&cwd, Some(&key), old, &format!("replaced by: {}", short(&new.text))) else { continue };
        let mut item = new.clone();
        item.refs.clear(); // event numbers only mean something inside this session's transcript
        item.at = Some(crate::store::now());
        if crate::store::add_pin(&cwd, Some(&key), scope, &item).is_ok() {
            done.push((gone.text, item.text));
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sure(n: &str, o: &str) -> bool {
        matches!(compare(n, o), Some(Match::Sure(_)))
    }
    #[test]
    fn newer_statements_replace_older_ones() {
        for (newer, older) in [
            ("The API port is 4000", "The API port is 3000"),
            ("Use Node 24 for the build", "Use Node 22 for the build"),
            ("the database is SQLite", "the database is Postgres"),
            ("Deploy target: production", "Deploy target: staging"),
            ("Use SQLite instead of Postgres", "Use Postgres for local dev"),
            ("We no longer use Redis for sessions", "Store sessions in Redis"),
            ("Don't deploy on Fridays", "Deploy on Fridays"),
            ("Actually use pnpm for installs", "Actually use npm for installs"),
            ("Now use pnpm for installs", "Use npm for installs"),
            ("budget is 6000 tokens now", "budget is 4000 tokens"),
            ("استخدم SQLite بدل Postgres", "استخدم Postgres في التطوير"),
            ("المنفذ: 4000", "المنفذ: 3000"),
            ("Store sessions in Redis with a 1h TTL", "Store sessions in Redis"),
        ] {
            assert!(sure(newer, older), "should replace: {newer:?} over {older:?} ({:?})", compare(newer, older));
        }
    }
    #[test]
    fn separate_rules_are_never_retired() {
        for (newer, older) in [
            ("Never touch the billing module", "Never touch the auth module"),
            ("Never edit src/a.ts", "Never edit src/b.ts"),
            ("Always run the tests before pushing", "Write commit messages in English"),
            ("Rule: always run tests", "Rule: never force-push"),
            ("It is broken again", "It is fine now"),
            ("Use Postgres for local dev", "Use Postgres for local dev"),
            ("Add a column instead of a new table", "Keep the users table small"),
            // Seen on real transcripts before these rules were tightened:
            ("Validate every script, not only phone_tracking", "Only render the pieces that changed"),
            ("Make sure ALL numbers in the entire episode are fixed, not just the ones I mentioned", "just fix the mouth overlay file for future use"),
            ("Use these as the voice reference instead of the old voice_ref.wav", "Fix: erode the alpha channel by 1-2px to eat the white fringe"),
            ("which crashed the turn instead of reporting tampered", "enough to crash the turn instead of reporting tampered"),
            ("I'm not sure, but I think I should tell you my opinion", "make sure we're never losing those info"),
            ("use this ui/ux please, project wide, with lime color instead of the purple", "make sure all of the ui/ux fit, make the ui/ux director judge"),
            (
                "it should be better than claude mem itself that we can replace it with it",
                "every feature that was headed to claude code alone also works with all of the other agents",
            ),
            ("His words: not logical, very bad, never use it again", "His words: 1 is the best, but he should have full context"),
            (
                "Replace Readex Pro + JetBrains Mono on the cards with faces that have real character",
                "EP12 style = C (his pick 18 Dec): cardboard box face + glossy IMEI label as fact surface, Readex Pro + JetBrains Mono, lofi, grounds vary between scenes",
            ),
        ] {
            assert!(!sure(newer, older), "must not retire: {older:?} for {newer:?} ({:?})", compare(newer, older));
        }
    }
}
