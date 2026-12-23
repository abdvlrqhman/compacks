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
    Regex::new(r"(?i)\b(?:now|instead|switch(?:ed)?|change of plans?|changed my mind|change (?:it|that|this) to|actually|from now on|anymore|no longer|update (?:it|that|this) to|rather|move[ds]? to|go with|replace[ds]?|bump(?:ed|ing)?|upgrad\w*|downgrad\w*)\b|(?i)^(?:no|nope|nah)\b[,.!]|^لأ|^لا[،,]|بدل|الآن|دلوقتي|خلاص|غير|غيّر").unwrap()
});
static SUBJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:the |our |we |my )?([^:=→,;!?()]{2,40}?)(?:\s+(?:is|are|should be|must be|will be|stays?)\s+|\s*(?:=|→|->|:)\s*)(\S.*)$").unwrap()
});
static REPLACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:\binstead of|\brather than|\bno longer (?:use |using |need |want )?|\bswitch(?:ed|ing)? (?:away )?from |\bmov(?:e|ed|ing) (?:away )?from |\b(?:ignore|forget|disregard|drop) (?:the |my |our )?(?:old |earlier |previous )?|بدل(?:ا|ًا)? (?:من |عن )?)\s*([^\s,.;:!?()"`]+(?: [^\s,.;:!?()"`]+){0,2})"#).unwrap()
});
static REPLACE_WITH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\breplac(?:e|ing) ([^,.;:!?()]{2,60}?) with\b").unwrap());
/// A hyphenated or underscored name: its head is what it names (billing-old, billing_new → billing).
static COMPOUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([A-Za-z][A-Za-z0-9]{2,})[-_][A-Za-z0-9]+\b").unwrap());
static NEGATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:don't|dont|do not|never|stop|no|not|no longer|avoid)\b|(?:^|\s)(?:مش|متستخدمش|لا|بلاش)(?:\s|$)").unwrap());
const STOP: [&str; 28] = [
    "the", "a", "an", "my", "our", "your", "this", "that", "these", "those", "it", "them", "one", "two", "doing", "having", "being", "just", "only", "using",
    "of", "to", "with", "every", "all", "any", "من", "ال",
];
const COMMON: [&str; 30] = [
    "always", "never", "before", "after", "the", "and", "use", "run", "make", "sure", "don", "should", "must", "please", "for", "with", "when", "this", "that",
    "keep", "every", "all", "any", "not", "from", "into", "only", "you", "your", "our",
];
const CONNECT: [&str; 10] = ["to", "with", "for", "in", "on", "and", "but", "by", "at", "إلى"];
/// The detail extract gives the agent's verbatim turn-end reports.
pub const REPORT: &str = "the agent's report at the end of a turn";
const LABELS: [&str; 12] = ["rule", "rules", "note", "notes", "important", "todo", "reminder", "tip", "warning", "nb", "ps", "update"];
const PRONOUNS: [&str; 15] = ["it", "this", "that", "there", "what", "which", "he", "she", "these", "those", "they", "we", "you", "i", "here"];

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

/// Content words cut to a stem (deploying, deployment → deplo), without the words every rule uses.
fn stems(t: &str) -> Vec<String> {
    // Arabic: normalized as search does, then the article and one-letter prefixes off (للتخزين، التخزين → تخزين).
    const AR_PREFIXES: [&str; 9] = ["وال", "بال", "فال", "لل", "ال", "و", "ب", "ل", "ف"];
    let stem = |w: String| -> String {
        if w.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
            let w = crate::arabic(&w);
            let bare = AR_PREFIXES.iter().find_map(|p| w.strip_prefix(p).filter(|r| r.chars().count() >= 3)).unwrap_or(&w).to_string();
            bare.chars().take(4).collect()
        } else {
            w.chars().take(5).collect()
        }
    };
    let mut v: Vec<String> =
        words(t).into_iter().filter(|w| !COMMON.contains(&w.as_str()) && !STOP.contains(&w.as_str()) && !CHANGE.is_match(w)).map(stem).collect();
    v.sort();
    v.dedup();
    v
}

/// A statement's polarity by its verb (+1 on, -1 off, 0 neither) and what is left without that verb.
fn polarity(t: &str) -> (i8, String) {
    static ON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\W*(please )?(enable|turn on|switch on|start|run|use|allow|keep|include|add)\b").unwrap());
    static OFF: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^\W*(please )?(disable|turn off|switch off|stop (running|using)?|don'?t (run|use)?|do not (run|use)?|never (run|use)?|drop|remove|exclude|skip)\b").unwrap()
    });
    let t = t.trim();
    if let Some(m) = OFF.find(t) {
        (-1, t[m.end()..].to_string())
    } else if let Some(m) = ON.find(t) {
        (1, t[m.end()..].to_string())
    } else {
        (0, String::new())
    }
}

fn subject(t: &str) -> Option<(String, String)> {
    let c = SUBJECT.captures(t.trim())?;
    let subj = norm(&c[1]);
    let first = subj.split(' ').next().unwrap_or("");
    let colon = !c[0].contains(" is ") && !c[0].contains(" are ") && c[0][c.get(1).unwrap().end() - c.get(0).unwrap().start()..].trim_start().starts_with(':');
    let label = colon
        && (LABELS.contains(&subj.as_str())
            || subj.starts_with("his ")
            || subj.starts_with("her ")
            || subj.starts_with("my ")
            || c[2].split_whitespace().count() > 6);
    (!subj.is_empty() && !PRONOUNS.contains(&first) && !label && subj.chars().count() >= 2).then(|| (subj, norm(&c[2])))
}

/// A statement, and the same without a short lead-in ("One change while you work: the port is 4000" → "the port is
/// 4000"): people rarely state a change bare.
fn forms(t: &str) -> Vec<&str> {
    static LEAD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(?:btw|by the way|fyi|also|ok(?:ay)?|so|and|oh|update|note|actually|correction|change of plan|one more thing|for the record|heads up)\b[\s,:.;!—–-]*").unwrap()
    });
    let mut t = t.trim();
    let mut out = vec![t];
    for _ in 0..2 {
        if let Some(m) = LEAD.find(t).filter(|m| m.end() < t.len()) {
            t = t[m.end()..].trim();
            out.push(t);
        }
        if let Some((lead, rest)) = t.split_once(": ") {
            if lead.split_whitespace().count() <= 7 && rest.split_whitespace().count() >= 2 {
                t = rest.trim();
                out.push(t);
            }
        }
    }
    out.dedup();
    out
}

/// Everything `compare` looks at in one statement, worked out once: a long session compares every rule and pin with
/// every sentence the user wrote, and running the patterns per pair took longer than a hook may.
pub struct Statement {
    pub text: String,
    /// It has a change word ("now", "instead", "change of plan", …), lead-in included.
    cue: bool,
    norm: String,
    forms: Vec<Form>,
}

/// One form of a statement (see `forms`): as written, or without its lead-in.
struct Form {
    norm: String,
    len: usize,
    words: Vec<String>,
    content: Vec<String>,
    stems: Vec<String>,
    values: Vec<String>,
    skeleton: String,
    /// What it says it replaces ("instead of X", "replace X with"): the content words of each.
    names: Vec<Vec<String>>,
    /// Its own words without those: what it chose.
    chosen: String,
    /// "tab width 4, not 2": (4, 2).
    fixes: Vec<(String, String)>,
    negated: bool,
    unnegated: String,
    subject: Option<Subject>,
    /// With hyphenated names cut to their head (billing-old → billing), when it has any.
    heads: Option<String>,
    /// Without its change words ("now use X" → "use X").
    bare: String,
    polarity: (i8, Vec<String>),
}

struct Subject {
    name: String,
    value: String,
    name_stems: Vec<String>,
    value_stems: Vec<String>,
    short: bool,
}

impl Form {
    fn new(t: &str) -> Form {
        static NOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)([^\s,;:]+), not ([^\s,;:.!?]+)").unwrap());
        // What it names, up to a connector ("Sidekiq to RQ" → Sidekiq).
        let named = |gone: &str| -> Vec<String> {
            norm(gone).split(' ').take_while(|w| !CONNECT.contains(w)).filter(|w| !STOP.contains(w) && !COMMON.contains(w)).map(String::from).collect()
        };
        let unnegated = norm(&NEGATION.replace_all(t, " "));
        let (sign, rest) = polarity(t);
        let words = words(t);
        Form {
            norm: norm(t),
            len: t.split_whitespace().count(),
            content: words.iter().filter(|w| !COMMON.contains(&w.as_str())).cloned().collect(),
            words,
            stems: stems(t),
            values: values(t),
            skeleton: skeleton(t),
            names: REPLACED.captures_iter(t).chain(REPLACE_WITH.captures_iter(t)).map(|c| named(&c[1])).filter(|n| !n.is_empty()).collect(),
            chosen: format!(" {} ", norm(&REPLACE_WITH.replace_all(&REPLACED.replace_all(t, " "), " "))),
            fixes: NOT.captures_iter(t).map(|c| (norm(&c[1]), norm(&c[2]))).collect(),
            negated: NEGATION.is_match(t),
            unnegated,
            subject: subject(t).map(|(name, value)| Subject {
                name_stems: stems(&name),
                value_stems: stems(&value),
                short: name.split_whitespace().count() <= 3 && value.split_whitespace().count() <= 3,
                name,
                value,
            }),
            heads: COMPOUND.is_match(t).then(|| norm(&COMPOUND.replace_all(t, "$1"))),
            bare: norm(&CHANGE.replace_all(t, " ")),
            polarity: (sign, stems(&rest)),
        }
    }
}

impl Statement {
    pub fn new(text: &str) -> Statement {
        Statement { cue: CHANGE.is_match(text), norm: norm(text), forms: forms(text).into_iter().map(Form::new).collect(), text: text.to_string() }
    }

    /// Is this statement about the same thing as `older`, and does it replace it?
    pub fn compare(&self, older: &Statement) -> Option<Match> {
        if self.norm == older.norm {
            return None;
        }
        let changed = self.cue && !older.cue;
        let mut best = None;
        for n in &self.forms {
            for o in &older.forms {
                match compare_one(n, o, changed) {
                    Some(Match::Sure(r)) => return Some(Match::Sure(r)),
                    Some(Match::Maybe) => best = Some(Match::Maybe),
                    None => {}
                }
            }
        }
        best
    }

    /// Probably replaces it, strongly enough to flag outside pins: about the same thing, and a value changed or the
    /// newer one says it is a change ("now", "لأ", "bump"). Plain word overlap is flagged on pins only.
    pub fn probable(&self, older: &Statement) -> bool {
        // (`forms` always starts with the statement as written)
        let (n, o) = (&self.forms[0], &older.forms[0]);
        (values_changed(n, o) || (self.cue && !older.cue)) && o.stems.iter().any(|w| n.stems.contains(w)) && self.compare(older) == Some(Match::Maybe)
    }
}

/// `Statement::compare` for one pair.
pub fn compare(newer: &str, older: &str) -> Option<Match> {
    Statement::new(newer).compare(&Statement::new(older))
}

/// `Statement::probable` for one pair.
pub fn probable(newer: &str, older: &str) -> bool {
    Statement::new(newer).probable(&Statement::new(older))
}

fn values_changed(n: &Form, o: &Form) -> bool {
    o.values.iter().any(|v| !n.values.contains(v)) && n.values.iter().any(|v| !o.values.contains(v))
}

fn compare_one(newer: &Form, older: &Form, changed: bool) -> Option<Match> {
    let m = same(newer, older, changed)?;
    // A long older statement the newer one only touches holds more than it replaces: flag it, keep it.
    let shared = older.words.iter().filter(|w| newer.words.contains(w)).count();
    Some(if matches!(m, Match::Sure(_)) && older.words.len() > 8 && shared * 5 < older.words.len() * 2 { Match::Maybe } else { m })
}

fn same(newer: &Form, older: &Form, changed: bool) -> Option<Match> {
    let (n, o) = (&newer.norm, &older.norm);
    if n == o || n.is_empty() || o.is_empty() {
        return None;
    }
    // It names what it replaces: every content word of it must be in the older.
    // (Where the older one says "instead of X" too, X is not something it chose.)
    if newer.names.iter().any(|named| named.iter().all(|w| w.chars().count() >= 3 && older.chosen.contains(&format!(" {w} ")))) {
        return Some(Match::Sure("names what it replaces"));
    }
    // A correction: "tab width 4, not 2" replaces what said 2 (and not 4).
    let says = |w: &str| o.split(' ').any(|x| x == w);
    for (now, then) in &newer.fixes {
        if !now.is_empty() && !then.is_empty() && says(then) && !says(now) && !STOP.contains(&then.as_str()) {
            return Some(Match::Sure("a correction"));
        }
    }
    // The same, with more detail ("store sessions in Redis" → "… in Redis with a 1h TTL").
    if n.strip_prefix(o.as_str()).is_some_and(|r| r.starts_with(' ')) && o.split(' ').count() >= 3 {
        return Some(Match::Sure("more detail"));
    }
    let mut maybe = false;
    // Only the values differ.
    let (vn, vo) = (&newer.values, &older.values);
    if newer.skeleton == older.skeleton && newer.skeleton.split(' ').filter(|w| *w != "#").count() >= 2 && !vn.is_empty() && vn != vo {
        let scalar = vn.iter().chain(vo).all(|v| SCALAR.is_match(v));
        if scalar || changed {
            return Some(Match::Sure("value changed"));
        }
        maybe = true; // a different path or name may be a second rule; the rules below may still be sure
    }
    // The same sentence, reversed.
    if newer.negated != older.negated && newer.unnegated == older.unnegated && newer.unnegated.split(' ').filter(|w| w.chars().count() >= 3).count() >= 2 {
        return Some(Match::Sure("reversed"));
    }
    // A different value for the same subject; a different subject ("api port" vs "admin port", "staging deploy
    // target" vs "production deploy target") is a different thing, whatever else they share.
    if let (Some(a), Some(b)) = (&newer.subject, &older.subject) {
        if a.name == b.name && a.value != b.value {
            return Some(Match::Sure("same subject"));
        }
        if a.name_stems != b.name_stems {
            return None;
        }
    }
    // A renamed value: the same hyphenated name with another tail ("billing-old" → "billing-new").
    if newer.heads.is_some() && newer.heads == older.heads {
        return Some(Match::Sure("a name changed"));
    }
    // A short span changed, the words around it the same ("host the docs on Netlify" → "… on Cloudflare Pages").
    let (tn, to): (Vec<&str>, Vec<&str>) = (newer.bare.split(' ').collect(), older.bare.split(' ').collect()); // "now use X" vs "use Y"
    let pre = tn.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let suf = tn.iter().rev().zip(to.iter().rev()).take_while(|(a, b)| a == b).count().min(tn.len().min(to.len()) - pre);
    let (dn, d_o) = (tn.len() - pre - suf, to.len() - pre - suf);
    // (The shared part before it must name something: "it is …" vs "it is …" is a status line, not a rule.)
    let framed = tn[..pre].iter().any(|w| w.chars().count() >= 3 && !STOP.contains(w) && !PRONOUNS.contains(w) && !["is", "are", "was"].contains(w));
    if pre >= 1 && pre + suf >= 2 && framed && (1..=3).contains(&dn) && (1..=3).contains(&d_o) {
        // A content word right after the span means the span qualifies it ("the auth module" vs "the billing
        // module": two things); otherwise it is the value ("use npm for installs" → "use pnpm …"), cue or not.
        // (After a preposition it is a value even when a word follows: "host the docs on GitHub Pages" → "… on
        // Cloudflare Pages".)
        let after_prep = ["on", "to", "with", "in", "at", "from", "via", "using", "into", "onto"].contains(&tn[pre - 1]);
        let qualifies =
            !after_prep && tn.get(pre + dn).is_some_and(|w| w.chars().count() >= 3 && !STOP.contains(w) && !CONNECT.contains(w) && !COMMON.contains(w));
        // (A different path or quoted name, already judged unsure above, stays unsure: often a second rule.)
        // (An old span longer than the new one — "push, or upload" → "yourself" — would lose something: unsure.)
        return if qualifies {
            None
        } else if maybe || d_o > dn + 1 {
            Some(Match::Maybe)
        } else {
            Some(Match::Sure("a value changed in place"))
        };
    }
    // Reversed by an opposite verb ("enable caching" → "turn off caching", "run the migrations" → "stop running them").
    let ((a, what_n), (b, what_o)) = (&newer.polarity, &older.polarity);
    if *a != 0 && *b != 0 && a != b && !what_n.is_empty() && what_n == what_o {
        return Some(Match::Sure("reversed"));
    }
    // The same subject with a different value, in other words ("deploy target is staging" → "deploying to
    // production now"): words alone can't prove it, so it is flagged, never retired.
    let (sn, so) = (&newer.stems, &older.stems);
    let shared = so.iter().filter(|w| sn.contains(w)).count();
    // A changed value (20 → 24, release/1.x → release/2.x) is a difference even when no word changed.
    let (gone, came) = (
        so.iter().filter(|w| !sn.contains(w)).count() + vo.iter().filter(|v| !vn.contains(v)).count(),
        sn.iter().filter(|w| !so.contains(w)).count() + vn.iter().filter(|v| !vo.contains(v)).count(),
    );
    // The old statement names a subject and a value ("deploy target is staging"); the new one speaks of that subject
    // without the old value ("deploying to production now"): probably a new value, flagged, not retired.
    // (Only short statements: a label with a paragraph after it is not a subject with a value.)
    if let Some(s) = older.subject.as_ref().filter(|s| s.short && newer.len <= 12 && newer.subject.is_none()) {
        if s.name_stems.iter().any(|w| sn.contains(w)) && !s.value_stems.is_empty() && !s.value_stems.iter().any(|w| sn.contains(w)) {
            return Some(Match::Maybe);
        }
    }
    // Words (not values) differing on both sides: a different attribute or scope, so both stand, unflagged.
    let word = |w: &&String| !w.chars().all(|c| c.is_ascii_digit());
    let (wgone, wcame) = (so.iter().filter(word).any(|w| !sn.contains(w)), sn.iter().filter(word).any(|w| !so.contains(w)));
    if wgone && wcame {
        return None;
    }
    if shared >= 1 && (1..=2).contains(&gone) && (1..=3).contains(&came) && values_changed(newer, older) {
        maybe = true;
    }
    // Mostly the same words (not counting words every rule uses).
    let (wn, wo) = (&newer.content, &older.content);
    let shared = wo.iter().filter(|w| wn.contains(w)).count();
    (maybe || (wo.len() >= 3 && wn.len() >= 3 && shared * 2 >= wn.len().max(wo.len()))).then_some(Match::Maybe)
}

/// Kinds a newer statement can replace. Dead ends, tasks, files and errors are records of what happened, not choices.
pub fn replaceable(k: Kind) -> bool {
    matches!(k, Kind::Constraint | Kind::Decision | Kind::Goal | Kind::Note | Kind::Id)
}

/// The user's own sentences, with the event they came from: secrets out (they become pins and notes), questions out
/// (they decide nothing), and nothing from a pasted README or a code block (someone else's words must not change a pin).
/// Only from event `from` on.
fn statements(events: &[Event], from: usize) -> Vec<(usize, Statement)> {
    // A sentence ends at . ! ? followed by a space or the line's end (not inside `render.ts` or `0.2.9`).
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?؟]+(?:\s+|$)").unwrap());
    let mut out = vec![];
    for e in events.iter().filter(|e| e.n >= from) {
        let EventKind::User(t) = &e.kind else { continue };
        if crate::extract::pasted_docs(t) {
            continue;
        }
        let t = crate::redact::redact(t);
        let mut fence = false;
        for line in t.lines() {
            let l = line.trim_start();
            if l.starts_with("```") || l.starts_with("~~~") {
                fence = !fence;
            }
            if fence || l.starts_with(['>', '|', '`', '~', '#']) {
                continue;
            }
            let mut start = 0;
            let ends: Vec<usize> = END.find_iter(line).map(|m| m.end()).chain(std::iter::once(line.len())).collect();
            for end in ends {
                let s = line[start..end.max(start)].trim();
                start = end.max(start);
                if s.len() >= 8 && s.len() <= 320 && !s.ends_with(['?', '؟']) {
                    out.push((e.n, Statement::new(s.trim_end_matches(['.', '!']))));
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
    // Pinned in this session: only what the user said after it counts as newer.
    let cut = |pin: &Item| pin.from.as_deref().and_then(|f| f.rsplit_once('#')).filter(|(k, _)| *k == key).and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    // Reading a long session's sentences is the slow part: start at the first one that could replace something.
    let from = pack.items.iter().filter(|i| i.status == Status::Active).filter_map(|i| match i.source {
        Source::Pin if replaceable(i.kind) => Some(cut(i)),
        Source::Extract if matches!(i.kind, Kind::Constraint | Kind::Decision) || i.detail.as_deref() == Some(REPORT) => i.refs.first().map(|n| n + 1),
        _ => None,
    });
    let said = from.min().map_or(vec![], |n| statements(events, n));
    let mut added = vec![];
    let mut gone: Vec<(String, String)> = vec![]; // (replaced statement, what replaced it)
    for pin in pack.items.iter_mut().filter(|i| i.source == Source::Pin && i.status == Status::Active && replaceable(i.kind)) {
        let cut = cut(pin);
        let mut maybe = None;
        let old = Statement::new(&pin.text);
        for (n, s) in said.iter().rev().filter(|(n, _)| *n >= cut) {
            match s.compare(&old) {
                Some(Match::Sure(_)) => {
                    let mut new = Item::new(pin.kind, s.text.clone())
                        .detail(format!("was: {} (pinned)", short(&pin.text)))
                        .refs(vec![*n])
                        .source(Source::Pin)
                        .weight(pin.weight.max(95));
                    new.replaces = Some(pin.id.clone());
                    new.from = Some(format!("{key}#{}", n + 1)); // the statement it came from is not newer than it
                    pin.status = Status::Superseded;
                    gone.push((pin.text.clone(), s.text.clone()));
                    added.push(new);
                    maybe = None;
                    break;
                }
                Some(Match::Maybe) if maybe.is_none() => maybe = Some((*n, &s.text)),
                _ => {}
            }
        }
        if let Some((n, s)) = maybe {
            pin.detail = Some(format!("may be outdated: newer ‹{n}› says “{}”", short(s)));
        }
    }
    pack.items.extend(added);

    // The user's rules and the agent's decisions in the transcript: anything the user said later that surely replaces
    // one hides it, and that newer wording takes its place. Newest first; each later statement replaces one at most
    // (more is more likely a loose match). The agent never replaces its own decisions: it restates them too often.
    let mut idx: Vec<usize> = (0..pack.items.len())
        .filter(|&i| {
            let it = &pack.items[i];
            matches!(it.kind, Kind::Constraint | Kind::Decision) && it.source == Source::Extract && it.status == Status::Active && !it.refs.is_empty()
        })
        .collect();
    idx.sort_by_key(|&i| std::cmp::Reverse(pack.items[i].refs[0]));
    let mut used = vec![];
    let mut changed = vec![]; // (event of the old rule, event of the new statement, new statement)
    let mut rules = vec![];
    for i in idx {
        let at = pack.items[i].refs[0];
        let old = pack.items[i].text.clone();
        let was_said = Statement::new(&old);
        let hit = said.iter().enumerate().rev().find(|(j, (n, s))| *n > at && !used.contains(j) && matches!(s.compare(&was_said), Some(Match::Sure(_))));
        let Some((j, (n, s))) = hit else {
            // Not sure, but probably about the same thing: say so where the old one is shown.
            if let Some((n, s)) = said.iter().rev().find(|(n, s)| *n > at && s.probable(&was_said)) {
                if pack.items[i].detail.is_none() {
                    pack.items[i].detail = Some(format!("may be outdated: newer ‹{n}› says “{}”", short(&s.text)));
                }
            }
            continue;
        };
        used.push(j);
        let s = &s.text;
        pack.items[i].status = Status::Superseded;
        let was = format!("was: {}", short(&old));
        // The user's newer words take the old one's place: a rule stays a rule, an agent's decision becomes theirs.
        let kind = pack.items[i].kind;
        let id = item_id(kind, s);
        match pack.items.iter_mut().find(|it| it.id == id) {
            Some(it) => it.detail = Some(it.detail.take().filter(|d| !d.starts_with("older:")).map_or(was.clone(), |d| format!("{d}; {was}"))),
            None => rules.push(Item::new(kind, s.clone()).detail(was).refs(vec![*n]).weight(pack.items[i].weight + 1)),
        }
        gone.push((old, s.clone()));
        changed.push((at, *n, s.clone()));
    }
    pack.items.extend(rules);
    // Identifiers only the replaced statement used (an old URL, version, port) are replaced with it.
    for (old, new) in &gone {
        let newer = values(new);
        for v in values(old).into_iter().filter(|v| !newer.contains(v)) {
            for it in pack.items.iter_mut().filter(|it| it.kind == Kind::Id && it.status == Status::Active && it.text.to_lowercase() == v) {
                it.status = Status::Superseded;
            }
        }
    }
    // The old message itself, quoted verbatim, says it changed.
    for it in pack.items.iter_mut().filter(|it| it.kind == Kind::Ask || it.kind == Kind::Goal) {
        if let Some((_, n, s)) = changed.iter().find(|(at, _, _)| it.refs.first() == Some(at)) {
            it.detail = Some(format!("changed later ‹{n}›: “{}”", short(s)));
        }
    }
    // So do the agent's own reports kept verbatim, when something the user said later replaces a sentence in them.
    for it in pack.items.iter_mut().filter(|it| it.kind == Kind::Note && it.detail.as_deref() == Some(REPORT) && !it.refs.is_empty()) {
        let at = it.refs[0];
        // Sure only: reports are long, and a probable match in one is more often noise than a change.
        let hit = it
            .text
            .split(" … ")
            .flat_map(|x| x.split(". "))
            .map(Statement::new)
            .find_map(|old| said.iter().rev().find(|(n, s)| *n > at && matches!(s.compare(&old), Some(Match::Sure(_)))));
        if let Some((n, s)) = hit {
            it.detail = Some(format!("changed later ‹{n}›: “{}”", short(&s.text)));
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
            ("Actually use pnpm for installs", "Use npm for installs"),
            ("Now use pnpm for installs", "Use npm for installs"),
            ("budget is 6000 tokens now", "budget is 4000 tokens"),
            ("استخدم SQLite بدل Postgres", "استخدم Postgres في التطوير"),
            ("المنفذ: 4000", "المنفذ: 3000"),
            ("Store sessions in Redis with a 1h TTL", "Store sessions in Redis"),
            ("Use the billing-new queue for invoices", "Use the billing-old queue for invoices"),
            ("Use pnpm for installs", "Use npm for installs"),
        ] {
            assert!(sure(newer, older), "should replace: {newer:?} over {older:?} ({:?})", compare(newer, older));
        }
    }
    #[test]
    fn an_article_before_an_arabic_subject_does_not_crash() {
        for k in 1..6 {
            let t = format!("the {}ه: {}", "x".repeat(k), "الخادم هو السيرفر الجديد");
            let _ = compare(&t, "the api port: 3000");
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
            ("Production deploy target: us-east", "Staging deploy target: eu-west"),
            ("The admin port is 4000", "The api port is 3000"),
            ("Python version: 3.12", "Node version: 22"),
            ("Always run the tests before pushing", "Always run yarn lint before committing"),
            ("Don't merge to main yourself", "Don't merge to main, push, or upload"),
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
                "Task from Abdulrahman, his words: replace all current new DevDash memory system with Compacks",
                "comparison should be in image, don't include current devdash's",
            ),
            ("These are layered on top of the narration audio", "These are visual-only changes to Remotion components"),
            (
                "Go through every scene's narration in scripts/discord.json and replace any Arabic-word numbers with their digit form",
                "Do NOT run TTS, render, or touch any other script",
            ),
            (
                "Replace Readex Pro + JetBrains Mono on the cards with faces that have real character",
                "EP12 style = C (his pick 18 Dec): cardboard box face + glossy IMEI label as fact surface, Readex Pro + JetBrains Mono, lofi, grounds vary between scenes",
            ),
        ] {
            assert!(!sure(newer, older), "must not retire: {older:?} for {newer:?} ({:?})", compare(newer, older));
        }
    }
}
