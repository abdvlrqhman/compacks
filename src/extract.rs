//! The deterministic half of a pack: no model call, no guessing. Every item is read straight from the
//! transcript (the user's exact words, the files touched, the commands and how they ended, the errors
//! and whether a later step fixed them, the plan, delegated work, exact identifiers) and points back at
//! the events it came from.
use crate::model::*;
use crate::redact::redact;
use regex_lite::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

/// A standing rule: modal and negation words, scope words ("only", "everywhere", "from now on"),
/// and preference words. Kept general on purpose: phrasings vary far more than any list.
static CONSTRAINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(never|don'?t|do not|does not|must|always|avoid|stop|no more|make sure|ensure|prefer|rather|should|shouldn'?t|",
        r"without|not allowed|forbidden|banned|required|keep|has to|have to|need to|make it|recommend|we want|i want|",
        r"only|can'?t|cannot|instead|off-limits|untouched|read-only|leave .{1,40} alone|stick to|from now on|",
        r"nothing newer|everywhere|ask me|ping me|tell me|let me know|under no circumstances|at all costs|no matter what|non-negotiable|hard rule)\b"
    ))
    .unwrap()
});
/// Messages that carry no information on their own ("ok", "continue", "yes please").
static CHATTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\W*(ok(ay)?|k|yes|yep|yeah|no|nope|sure|thanks?|thank you|ty|nice|great|cool|perfect|good|fine|hi( there)?|hey( there)?|hello( there)?|go( on| ahead)?|continue|next|proceed|done|looks good[^.]*|sounds (good|right)|fine by me|lgtm|do it|carry on)\W*(please|then|now)?\W*$").unwrap()
});
static DEAD_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(didn'?t work|did not work|doesn'?t work|does not work|isn'?t working|wasn'?t working|failed because|failed to|dead end|won'?t work|",
        r"not possible|ruled out|reverted|reverting|rolled back|rolling back|backed out|abandon(ed)?|gave up on|giving up on|no luck|went nowhere|",
        r"scrapped|hangs?\b|broken because|turned out to be wrong|that approach failed|doesn'?t help|didn'?t help)"
    ))
    .unwrap()
});
static DECISION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(decided (to|on)|(we|i) decide|decision:|final (call|answer|decision|choice|pick)|going with|go with|chose|chosen|",
        r"we'?ll use|i'?ll use|let'?s use|switch(ing|ed) to|instead of|settl(ed|ing) on|opt(ed|ing) for|we'?re using|",
        r"stick(ing)? with|(we|i) landed on|(we|i|he|she|they) picked|standardi[sz](e|ed|ing) on|winner is|",
        // the choice verbs as a family, with their inflections
        r"(choos|select)(e|es|ing) \S+ (for|as|over)|lock(s|ed|ing)? in|commit(s|ted|ting)? to|agree(s|d|ing)? (on|to)|adopt(s|ed|ing)|",
        r"opt(s|ed|ing)? for|go(es|ing)? forward with|from now on)\b|(?i)^(landed on|picked)\b"
    ))
    .unwrap()
});
// Arabic (formal and the common dialects). regex-lite's \b is ASCII-only, so these match as phrases.
static AR_DEAD_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(ما اشتغل|ما اشتغلت|مااشتغل|ما نفع|مانفع|ما زبط|ما ظبط|ما نجح|لم ينجح|لم يعمل|لا يعمل|مش شغال|مش بيشتغل|ما بيشتغل|فشل|فشلت|تراجعنا|رجعنا عن|طريق مسدود|باءت بالفشل|بايظ|خربت|ما فيش فايدة|مفيش فايدة|استبعدنا|ألغينا|الغينا)").unwrap()
});
static AR_DECISION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "(قررنا|قررت|القرار|هنستخدم|هنستعمل|حنستخدم|سنستخدم|راح نستخدم|بنستخدم|اخترنا|اخترت|استقرينا على|اعتمدنا|بدلا من|بدلاً من|بدل ما|هنمشي على|حنمشي على)",
    )
    .unwrap()
});
static AR_CONSTRAINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(^|\\s)(لا ت|ما ت|متخليش|ماتخليش|ممنوع|لازم|يجب|لا يجب|دايما|دايماً|دائما|دائماً|ابدا|أبدا|ابداً|أبداً|فقط|إياك|اياك|من غير ما|بدون ما|متعدلش|ماتعدلش|متلمسش|ماتلمسش|لا تلمس|لا تعدل|خليك على|استخدم|استعمل|اوعى|اوعي|إوعى|خط احمر|خط أحمر|بره حدود)").unwrap()
});
/// Not a claim: a hedge, a hypothetical or someone else's experience ("maybe we should…", "if we had chosen…",
/// "some teams abandoned…"). Such a sentence is never a decision, a dead end or a rule, whatever words it uses.
/// (Questions are caught by their question mark, in `claims`.)
static NOT_CLAIM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(maybe|perhaps|someday|some day|not sure|unsure|undecided|if we had|had we|would have|could have|might have|what if|",
        r"i wonder|wondering|thinking about|should we|shall we|what do you think|any thoughts|in theory|theoretically|hypothetically)\b",
        r"|(?i)^(some|many|most|other|several|a lot of) (teams|people|companies|projects|users|folks|devs|developers)\b",
        r"|(?i)\b(other teams|other projects|some teams|many teams|people often|they say)\b",
        r"|(?i)^(if|when|unless|in case|whenever)\b|(?i)\bif (it|that|this|one|they) (also |ever )?fails?\b",
        r"|(?i)\b(according to|reportedly|apparently|(the )?docs say|by (its|the|their) (maintainers|authors|developers|vendor|creators))\b",
        r"|(?i)\b(in|per|from) (the|this|that|an?) (article|post|paper|blog|thread|report|talk|video)\b",
        r"|مش متاكد|مش متأكد|لو كنا|يا تري|يا ترى|ايه رايك|إيه رأيك|بنفكر|ناس كتير|بعض الفرق"
    ))
    .unwrap()
});
/// A dead end links an approach to a bad outcome or to giving it up, however it is worded, possibly across a turn's
/// messages. The signals are word families by meaning (stems, not sentences): a bad outcome, giving up, a real attempt.
static FAILED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(fail\w*|crash\w*|hangs?|hanging|hung|freez\w*|froze|stall\w*|deadlock\w*|livelock\w*|thrash\w*|",
        r"tim(e|ed|es|ing)[ -]?outs?|timed out|broke|broken|breaks|breaking|chok\w*|corrupt\w*|leak\w*|slow(er|ly|s|ed)?|",
        r"regress\w*|refus\w*|reject\w*|incompatib\w*|unsupport\w*|flak\w*|unstable|buggy|useless|unusable|no-go|",
        r"non-starter|dead end|no luck|went nowhere|ended badly|worse|too (slow|heavy|big|expensive|complex|fragile)|",
        r"not worth|forbid\w*|not allowed|oom|out of memory|segfault\w*|panick\w*|errors?|erroring|bugs|mangl\w*|garbl\w*|",
        r"blew up|blow(s|ing)? up|through the roof|spik(e|ed|es|ing)|explod\w*|balloon\w*|doubled|tripled|quadrupled|",
        r"(can'?t|couldn'?t|won'?t|wouldn'?t|didn'?t|doesn'?t|never) (work|build|connect|start|compile|install|load|run|get|got|scale|finish|pass|handle|keep|manage)\w*)\b"
    ))
    .unwrap()
});
static ABANDONED: LazyLock<Regex> = LazyLock::new(|| {
    // ("dropped" only with what was dropped, or a subject: "dropped or garbled words" is not giving anything up)
    Regex::new(concat!(
        r"(?i)\b(dropp(ed|ing) (it|that|them|this)|(we|i|so) dropped|abandon\w*|revert\w*|roll(ed|ing)? (it |that )?back|remov(ed|ing) (it|that)|(took|take|taken|pull(ed)?|ripp?(ed)?|back(ed)?) (it |that )?out|",
        r"ditch\w*|scrapp?\w*|gave up|give up|giving up|stop(ped)? using|not using (it|that|them)|no longer us\w*|mov(e|ed|ing) on (from|to (something|another|a different|other|an alternative))|",
        r"mov(ed|ing) away|switch(ed|ing) away|went back|go(ing)? back|fell back|fall(ing)? back|replac(ed|ing) (it|that)|",
        r"(it'?s|is|are|was|were) gone|park(ed|ing)? (it|that)|shelv\w*|skipp(ed|ing) (it|that)|threw (it )?out|toss\w*|ruled (it )?out|",
        r"let (it|that) go|won'?t (use|be using)|not going to use|(aren'?t|isn'?t) going to use|(switch|switched|chang|changed|revert|reverted) back|",
        r"off the table|out of the question|not an option|no longer an option)\b|(?i)^(dropped|removed|reverted|abandoned|scrapped)\W*$"
    ))
    .unwrap()
});
/// A real attempt (not "installed the dependencies"): tried, experimented, gave it a shot, spent time on, benchmarked.
static TRIED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(tried|trying|attempt\w*|experiment\w*|gave .{1,40} a (try|shot|go)|spent .{1,40} on|benchmark\w*|prototyp\w*|evaluat\w*|played with|wired up|plugged in)\b").unwrap()
});
/// The agent narrating what it is doing next, not stating an outcome.
static NARRATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(\*\*)?(next|status|now|then|meanwhile|done|update)\b[:*]|^(\*\*)?[A-Za-z]+ing\b").unwrap());
/// A report of things working: not a dead end, whatever else it mentions.
static SUCCESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(none (leaked|failed|broke)|all (pass|passed|green)|works( now)?|passes|passed|succeeded|fixed)\b").unwrap());

/// Two sentences name the same thing: a token in both that looks like a name (has a digit, a dot, a dash or an
/// underscore: zephyr42, socket.io, fast-csv).
fn names_shared(a: &str, b: &str) -> bool {
    let names = |t: &str| -> Vec<String> {
        t.split(|c: char| c.is_whitespace() || ",;:()`\"'".contains(c))
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
            .filter(|w| w.chars().count() >= 4)
            .collect()
    };
    let (na, nb) = (names(a), names(b));
    na.iter().any(|w| nb.contains(w) && (w.chars().any(|c| c.is_ascii_digit()) || w.contains(['.', '-', '_'])))
}

/// Not an attempt at all: "haven't tried it yet".
static UNTRIED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(haven'?t|have not|has not|hasn'?t|never|not yet|didn'?t|did not|won'?t) (tried|try|attempt\w*|experiment\w*)").unwrap()
});
/// Not a failure that ended an approach: fixed since, avoided ("instead of crashing"), or a clean test run.
static FIXED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(fixed|resolved|solved|works now|now passes|instead of (fail|crash|hang|error|stall)\w*|none (fail|crash)\w*|no failures|\d+/\d+|passed)\b",
    )
    .unwrap()
});
// Arabic by root, on text normalized the way search does (`crate::arabic`): one alef, ة as ه, ى as ي, no tashkeel,
// and a word's article or one-letter prefix off (فبطلناه → بطلناه). Verb prefixes (هن، بن، ح، بي) and person
// suffixes (نا، ت، وا، ه) are matched around each root, so tenses and persons all count.
static AR_FAILED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(فشل|وقع|يقع|علق|كراش|هنج|بطيء|بطئ|بطي|طلع تقيل|كان تقيل|بقي تقيل|مشاكل|مشكله|مش نافع|نفعش|مش شغال|شتغلش|خرب|بايظ|باظ|ضيع|مسدود|مفيش فايده|مافيش فايده|خذل|ياكل|رفض|ايرور|اخطاء|غلطات|بوظ|عطل|كسر|(مش|مكانش|ماكانش|ما) ?(بي|ب|ي)?شتغل)").unwrap()
});
static AR_ABANDONED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(سيب|سب|شيل|شل|رمي|بطل|استبعد|استغني|الغي|شطب|غير|بدل|رجع|وقف)(نا|ناه|ناها|ته|تها|نالو|ت|وا)|بلاش|ارجع").unwrap());
static AR_TRIED: LazyLock<Regex> = LazyLock::new(|| Regex::new("(جرب|حاول|ركب)(نا|ت|وا)").unwrap());
static AR_CHOSE: LazyLock<Regex> = LazyLock::new(|| {
    // First person or done ("we chose", "it was decided"), with tense prefixes; not "choose one" said to the user.
    Regex::new(concat!(
        // the imperfect drops a verb's leading alef: هن + عتمد, ن + ختار
        "(^|\\s)(هن|بن|ح|هي|ن)(قرر|اختار|ختار|اختر|ختر|اعتمد|عتمد|ثبت|حدد|استقر|ستقر|رسي|اتفق|تفق|حسم)",
        "|(^|\\s)(ا|ات)?(قرر|اختار|اختر|اعتمد|ثبت|حدد|استقر|رسي|اتفق|حسم)(نا|ينا|ت|وا)",
        // the preposition on its own ("كمل بيه"، "اشتغل بـ X"), not the first letter of the next word ("كمل بقى")
        "|(^|\\s)(هن|بن|ح|ن)?(مشي|مشين|شتغل|كمل|مضي)(نا|ت|وا)?\\s*(مع|علي|بيه|بيها|ب)([\\s،,.!]|$)",
        "|اتقرر|اتحسم|قرار نهائي|اختيار وقع|وقع اختيار|كسب مقارنه"
    ))
    .unwrap()
});
/// Someone else acting by choice ("Stripe moved away from X", "our competitor switched", "their team decided"):
/// not the agent's claim. A tool failing ("X crashed") is about the tool, so only choice verbs count here.
static THIRD_PARTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(the |our |their |a |an |some |many |other )?(competitors?|rivals?|upstream|vendors?|customers?|clients?|users?|",
        r"they|their \w+|other \w+|another \w+|[A-Z][\w.-]*)( \w+){0,2} (switched|moved|decided|chose|abandoned|dropped|picked|adopted|migrated|ditched|went|opted|settled)\b"
    ))
    .unwrap()
});

/// The sentences of a message that assert something: not questions, hedges or other people's stories, and nothing
/// inside code (fenced blocks, comment lines): a `// decided to remove X` comment is code, not the agent speaking.
fn claims(t: &str) -> Vec<String> {
    // A sentence ends at . ! ? followed by a space or the line's end (not inside `render.ts` or `0.4.1`).
    static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?؟]+(?:\s+|$)").unwrap());
    let mut out = vec![];
    let mut fence = false;
    for line in t.lines() {
        let l = line.trim_start();
        if l.starts_with("```") || l.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence || line.starts_with("    ") || line.starts_with('\t') || ["//", "/*", "* ", "--", ";;", "<!--"].iter().any(|c| l.starts_with(c)) {
            continue;
        }
        let mut start = 0;
        let ends: Vec<usize> = END.find_iter(line).map(|m| m.end()).chain(std::iter::once(line.len())).collect();
        for end in ends {
            let raw = line[start..end.max(start)].trim();
            start = end.max(start);
            let question = raw.ends_with(['?', '؟']) || raw.contains("? ");
            let s = one_line(raw.trim_end_matches(['.', '!', '?', '؟']));
            // Short sentences stay: "Dropped." or "وقفناه." can be the end of a dead end told across messages.
            if !question && s.chars().count() >= 3 && !s.starts_with(['#', '>', '|', '`']) && !NOT_CLAIM.is_match(&s) && !third_party(&s) {
                out.push(s);
            }
        }
    }
    out
}

fn third_party(s: &str) -> bool {
    static FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(we|i|i'm|i've|we're|we've|us|our team|the team)\b").unwrap());
    // A sentence opening with an adverb has the agent as its implied subject ("Then switched to X").
    const OPENERS: [&str; 20] = [
        "then",
        "so",
        "also",
        "finally",
        "later",
        "eventually",
        "first",
        "next",
        "now",
        "instead",
        "always",
        "never",
        "just",
        "already",
        "today",
        "yesterday",
        "again",
        "ultimately",
        "initially",
        "originally",
    ];
    let head = s.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
    // ... and so does one opening with a verb: "Removed it and went back", "Benchmarked X" (-ed, -ing).
    let opener = s.split_whitespace().next().is_some_and(|w| {
        let w = w.to_lowercase();
        let w = w.trim_end_matches(',');
        OPENERS.contains(&w) || w.ends_with("ed") || w.ends_with("ing")
    });
    THIRD_PARTY.is_match(s) && !opener && !FIRST.is_match(&head)
}

fn has_arabic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

/// A long message that reads like third-party docs (README section headings, code blocks): pasted, not said.
pub(crate) fn pasted_docs(t: &str) -> bool {
    static SECTION: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?im)^#{1,4}\s*(installation|install|usage|license|contributing|getting started|quick ?start|requirements|configuration|api|api reference|features|examples?|faq|changelog|overview|التثبيت|الاستخدام|الترخيص)\b").unwrap()
    });
    // Headings and code blocks alone don't tell: a long brief has them too. README section names do: three of them, or
    // two with Installation / License / Contributing, which no brief to an agent carries.
    let mut names: Vec<String> = SECTION.captures_iter(t).map(|c| c[1].to_lowercase()).collect();
    names.sort();
    names.dedup();
    let readme_only = names.iter().any(|n| ["installation", "install", "license", "contributing", "التثبيت", "الترخيص"].contains(&n.as_str()));
    t.len() > 1200 && (names.len() >= 3 || (names.len() >= 2 && readme_only))
}

/// The sentence without quoted speech: «سيبنا X بعد أسبوع» or "we dropped X" in quotes is someone's words, not a claim.
fn unquoted(s: &str) -> String {
    // («…», “…”, "…", and '…' when it opens a quote, so "don't" and "it's" are not taken for one)
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"«[^»]*»|“[^”]*”|‘[^’]*’|"[^"]{3,}"|(^|[\s(])'[^'
]{3,}'"#,
        )
        .unwrap()
    });
    QUOTED.replace_all(s, " ").into_owned()
}

fn dead_end(s: &str) -> bool {
    let s = &unquoted(s);
    // Narrating the next step ("Running the QA to catch …") and reporting success are never dead ends.
    if (NARRATION.is_match(s) && !s.to_lowercase().starts_with("tried")) || SUCCESS.is_match(s) {
        return false;
    }
    DEAD_END.is_match(s)
        || (FAILED.is_match(s) && (ABANDONED.is_match(s) || TRIED.is_match(s)) && !FIXED.is_match(s))
        || (TRIED.is_match(s) && !UNTRIED.is_match(s) && ABANDONED.is_match(s)) // tried it, then gave it up, even with no reason given
        || has_arabic(s) && {
            let ar = crate::arabic(s);
            AR_DEAD_END.is_match(s)
                || (AR_FAILED.is_match(&ar) && (AR_ABANDONED.is_match(&ar) || AR_TRIED.is_match(&ar)))
                || (AR_TRIED.is_match(&ar) && AR_ABANDONED.is_match(&ar))
        }
}

/// The dead-end signals one sentence carries: (a bad outcome, given up, a real attempt).
fn signals(s: &str) -> (bool, bool, bool) {
    let s = &unquoted(s);
    let ar = if has_arabic(s) { crate::arabic(s) } else { String::new() };
    let bad = (FAILED.is_match(s) && !FIXED.is_match(s)) || (!ar.is_empty() && AR_FAILED.is_match(&ar));
    let gave_up = ABANDONED.is_match(s) || (!ar.is_empty() && AR_ABANDONED.is_match(&ar));
    let tried = (TRIED.is_match(s) && !UNTRIED.is_match(s)) || (!ar.is_empty() && AR_TRIED.is_match(&ar));
    (bad, gave_up, tried)
}

fn decision(s: &str) -> bool {
    let s = &unquoted(s);
    DECISION.is_match(s) && !s.contains("picked up") || has_arabic(s) && (AR_DECISION.is_match(s) || AR_CHOSE.is_match(&crate::arabic(s)))
}

static ERROR_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(^|\s)(error(\[\w+\])?:|exception|traceback|panicked|failed|fatal:|cannot |can't |not found|denied|undefined|segmentation fault|assert)")
        .unwrap()
});
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s)>\]"'`,|]+"#).unwrap());
static SHA_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*(?:\*\s+)?(?:\[[\w./-]+ )?([0-9a-f]{7,12})\]?\s+(\S.{0,80})").unwrap());
static PR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:PR|pull request|issue|task)\s?#\d+\b").unwrap());
static BRANCH_CMD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"git (?:checkout -b|switch -c|branch|worktree add\s+\S+\s+-b)\s+([\w./-]+)").unwrap());

/// MCP tools arrive as `mcp__server__tool`: the tool is the last part.
pub fn tool_name(name: &str) -> &str {
    name.rsplit("__").next().unwrap_or(name)
}

fn s<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| v.get(*k).and_then(Value::as_str)).filter(|x| !x.is_empty())
}

/// The shell command of a tool call, if it is one.
pub fn command_of(name: &str, input: &Value) -> Option<String> {
    let n = tool_name(name).to_lowercase();
    // Codex "code mode": commands run inside a JavaScript cell
    if matches!(n.as_str(), "exec" | "js" | "javascript" | "python" | "code") {
        return input.as_str().or_else(|| s(input, &["code", "source", "input"])).map(String::from);
    }
    if !matches!(
        n.as_str(),
        "bash" | "shell" | "exec_command" | "run_terminal_cmd" | "execute_command" | "local_shell" | "terminal" | "run_command" | "shell_command"
    ) {
        return None;
    }
    let c = input.get("command").or(input.get("cmd")).or(input.get("argv")).or(input.get("CommandLine"))?;
    Some(match c {
        Value::String(s) => s.clone(),
        // codex: ["bash", "-lc", "<script>"]
        Value::Array(a) => {
            let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            match parts.as_slice() {
                [sh, flag, script] if sh.ends_with("sh") && flag.starts_with('-') => script.to_string(),
                _ => parts.join(" "),
            }
        }
        _ => return None,
    })
}

#[derive(Default)]
struct FileStat {
    read: u32,
    edited: u32,
    written: u32,
    last: usize,
    refs: Vec<usize>,
}

/// Paths a tool call touches: (path, how) with how = read | edit | write.
fn files_of(name: &str, input: &Value) -> Vec<(String, &'static str)> {
    let n = tool_name(name).to_lowercase();
    if n == "apply_patch" || input.as_str().is_some_and(|t| t.contains("*** Begin Patch") || t.contains("*** Update File:") || t.contains("*** Add File:")) {
        let text = input.as_str().or_else(|| s(input, &["input", "patch"])).unwrap_or("").replace("\\n", "\n");
        return text
            .lines()
            .filter_map(|l| {
                let l = l.trim();
                [("*** Add File: ", "write"), ("*** Update File: ", "edit"), ("*** Delete File: ", "edit"), ("*** Move to: ", "write")]
                    .iter()
                    .find_map(|(p, how)| l.strip_prefix(p).map(|f| (f.trim().to_string(), *how)))
            })
            .collect();
    }
    let Some(path) = s(input, &["file_path", "notebook_path", "path", "Path", "filename", "target_file", "TargetFile", "file"]) else { return vec![] };
    let how = match n.as_str() {
        "read" | "view" | "read_file" | "open" | "cat" | "view_file" | "read_many_files" => "read",
        "write" | "write_file" | "create" | "create_file" | "writetofile" => "write",
        "edit"
        | "multiedit"
        | "notebookedit"
        | "edit_file"
        | "str_replace"
        | "str_replace_editor"
        | "str_replace_based_edit_tool"
        | "replace"
        | "patch"
        | "search_replace" => "edit",
        _ if n.contains("read") || n.contains("view") => "read",
        _ if n.contains("write") || n.contains("create") => "write",
        _ if n.contains("edit") || n.contains("replace") => "edit",
        _ => return vec![],
    };
    vec![(path.to_string(), how)]
}

fn rel(path: &str, cwd: Option<&str>) -> String {
    match cwd {
        // Only inside the folder itself: /srv/app-old/x is not under /srv/app.
        Some(c) => path.strip_prefix(c).and_then(|r| r.strip_prefix(['/', '\\'])).filter(|r| !r.is_empty()).unwrap_or(path).to_string(),
        None => path.to_string(),
    }
}

/// The line that says what failed. A typed error line ("ValueError: …", "error[E0502]: …") beats the first
/// matching line, so a Python traceback gives its last line, not "Traceback (most recent call last):".
fn first_error_line(out: &str) -> String {
    static TYPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w.]*(Error|Exception)\b").unwrap());
    static MARKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(error(\[\w+\])?:|fatal:|panicked|FAIL\b)").unwrap());
    let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty() && !EXIT_LINE.is_match(l)).collect();
    let line = lines
        .iter()
        .find(|l| TYPED.is_match(l))
        .or_else(|| lines.iter().find(|l| MARKED.is_match(l)))
        .or_else(|| lines.iter().find(|l| ERROR_LINE.is_match(l) && !l.starts_with("Traceback")))
        .or_else(|| lines.iter().find(|l| !l.starts_with("Traceback")))
        .copied()
        .unwrap_or("");
    clip(&redact(line), 240)
}

/// The harness's own "Exit code 1" line: it says that a command failed, never what failed.
static EXIT_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:Exit code:?|Process exited with code) \d+$").unwrap());

/// "No match" and "they differ" are answers, not errors: exit code 1 with no output from grep, diff, test and friends.
fn just_no(cmd: &str, out: &str) -> bool {
    let last = cmd.rsplit(['|', ';', '&', '\n']).find(|p| !p.trim().is_empty()).unwrap_or("").trim();
    let tool = last.split_whitespace().next().unwrap_or("");
    let silent = out.lines().map(str::trim).filter(|l| !l.is_empty()).all(|l| EXIT_LINE.is_match(l) && l.ends_with(" 1"));
    silent
        && (matches!(tool, "grep" | "egrep" | "rg" | "diff" | "cmp" | "test" | "[" | "[[" | "pgrep" | "which")
            || last.starts_with("git diff")
            || last.starts_with("git grep"))
}

/// "cargo test --lib" → "cargo test": what counts as the same command again (for "was it fixed?").
fn command_key(cmd: &str) -> String {
    let words: Vec<&str> = cmd.split_whitespace().filter(|w| !w.contains('=') || w.starts_with('-')).collect();
    let skip = words.iter().position(|w| !matches!(*w, "cd" | "&&" | "sudo" | "time" | "npx" | "env")).unwrap_or(0);
    // after "cd <dir> &&", start at the real command
    let start = words.iter().rposition(|w| *w == "&&").map(|i| i + 1).unwrap_or(skip);
    words.iter().skip(start).take(2).cloned().collect::<Vec<_>>().join(" ")
}

struct Call {
    name: String,
    input: Value,
    /// Its place in `cmds`, when it ran a shell command (one message can hold several calls).
    cmd: Option<usize>,
}

struct Cmd {
    n: usize,
    cmd: String,
    ok: Option<bool>,
    err: String,
}

struct Deleg {
    n: usize,
    who: String,
    what: String,
    result: String,
    id: Option<String>,
    /// "running", "done", or how else it ended ("failed", "killed", "stopped").
    state: String,
}

pub fn extract(events: &[Event], harness: &str) -> Pack {
    let total = events.len().max(1);
    let recency = |n: usize| (n * 10 / total) as i32;
    let mut env = Env::default();
    let mut session = None;
    let mut owner: Vec<(usize, String)> = vec![];
    let mut assistant: Vec<(usize, String)> = vec![];
    let mut files: BTreeMap<String, FileStat> = BTreeMap::new();
    let mut calls: HashMap<String, Call> = HashMap::new();
    let mut cmds: Vec<Cmd> = vec![];
    let mut tool_errors: Vec<(usize, String, String)> = vec![]; // non-command tool failures: (n, tool+file, line)
    let mut tool_ok: Vec<(usize, String)> = vec![];
    let mut todos: Option<(usize, Vec<(String, String)>)> = None;
    // Claude Code's TaskCreate/TaskUpdate list: id -> (subject, status), and which list was written last.
    let mut tasks: Vec<(String, String, String)> = vec![];
    let mut task_calls: HashMap<String, String> = HashMap::new();
    let mut tasks_at: Option<usize> = None;
    let mut delegs: Vec<Deleg> = vec![];
    let mut deleg_by_call: HashMap<String, usize> = HashMap::new();
    let mut pins: Vec<Item> = vec![];
    let mut summaries: Vec<(usize, String)> = vec![];
    let mut ids: HashMap<String, (i32, usize, String)> = HashMap::new(); // id -> (score, last n, detail)
    let mut bytes = 0usize;

    let note_id = |ids: &mut HashMap<String, (i32, usize, String)>, id: &str, score: i32, n: usize, detail: &str| {
        let id = id.trim_end_matches(['.', ',', ';', ':']).to_string();
        if id.len() < 4 || id.len() > 200 {
            return;
        }
        let e = ids.entry(id).or_insert((0, n, detail.to_string()));
        e.0 += score;
        e.1 = e.1.max(n);
        if e.2.is_empty() {
            e.2 = detail.to_string();
        }
    };

    for ev in events {
        let n = ev.n;
        match &ev.kind {
            EventKind::Meta { cwd, branch, session: sid } => {
                if cwd.is_some() {
                    env.cwd = cwd.clone();
                }
                if branch.is_some() {
                    env.branch = branch.clone();
                }
                if sid.is_some() {
                    session = sid.clone();
                }
            }
            // Secrets go before anything is cut to length: half a key no longer looks like one.
            EventKind::User(t) => {
                bytes += t.len();
                let t = &redact(t);
                for m in URL.find_iter(t).chain(PR.find_iter(t)) {
                    note_id(&mut ids, m.as_str(), 6, n, "from the user");
                }
                // Claude Code can write a message sent mid-turn twice (attachment, then prompt).
                if !owner.iter().rev().take(5).any(|(_, o)| o == t) {
                    owner.push((n, t.clone()));
                }
            }
            EventKind::Assistant(t) => {
                bytes += t.len();
                for m in URL.find_iter(t).chain(PR.find_iter(t)) {
                    note_id(&mut ids, m.as_str(), 2, n, "");
                }
                assistant.push((n, t.clone()));
            }
            EventKind::System(t) => bytes += t.len(),
            EventKind::Summary(t) => {
                bytes += t.len();
                summaries.push((n, t.clone()));
            }
            EventKind::ToolCall { id, name, input } => {
                bytes += input.to_string().len();
                let tool = tool_name(name).to_lowercase();
                for (p, how) in files_of(name, input) {
                    let f = files.entry(p).or_default();
                    match how {
                        "read" => f.read += 1,
                        "edit" => f.edited += 1,
                        _ => f.written += 1,
                    }
                    f.last = n;
                    if f.refs.len() < 6 {
                        f.refs.push(n);
                    }
                }
                let command = command_of(name, input);
                let cmd = command.is_some().then_some(cmds.len());
                if let Some(c) = command {
                    if let Some(b) = BRANCH_CMD.captures(&c).and_then(|m| m.get(1)) {
                        note_id(&mut ids, b.as_str(), 4, n, "branch");
                    }
                    cmds.push(Cmd { n, cmd: c, ok: None, err: String::new() });
                }
                if tool == "taskcreate" {
                    if let Some(subj) = s(input, &["subject", "title", "description"]) {
                        task_calls.insert(id.clone(), subj.to_string());
                    }
                }
                if tool == "taskupdate" {
                    if let Some(tid) = input.get("taskId").map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())) {
                        let st = s(input, &["status"]).map(String::from);
                        if st.as_deref() == Some("deleted") {
                            tasks.retain(|t| t.0 != tid);
                        } else if let Some(t) = tasks.iter_mut().find(|t| t.0 == tid) {
                            if let Some(subj) = s(input, &["subject"]) {
                                t.1 = subj.to_string();
                            }
                            if let Some(st) = st {
                                t.2 = st;
                            }
                        }
                        tasks_at = Some(n);
                    }
                }
                if tool == "todowrite" || tool == "todo_write" || tool == "update_plan" || tool == "update_steps" {
                    let list = input.get("todos").or(input.get("plan")).or(input.get("steps")).and_then(Value::as_array);
                    let items = list
                        .into_iter()
                        .flatten()
                        .filter_map(|t| Some((s(t, &["content", "step", "title", "text"])?.to_string(), s(t, &["status"]).unwrap_or("pending").to_string())))
                        .collect();
                    todos = Some((n, items));
                }
                if tool.ends_with("pin") || tool == "remember" {
                    if let Some(text) = s(input, &["text", "content", "memory", "note"]) {
                        let kind = s(input, &["kind", "type"]).and_then(Kind::parse).unwrap_or(match s(input, &["kind", "type"]) {
                            Some("plan") => Kind::Task,
                            _ => Kind::Note,
                        });
                        let why = s(input, &["why", "reason"]).unwrap_or("");
                        pins.push(Item::new(kind, one_line(text)).detail(why).refs(vec![n]).source(Source::Pin).weight(95));
                    }
                }
                // `mcp_<server>_delegate_task`: harnesses that name MCP tools with single underscores.
                if matches!(
                    tool.as_str(),
                    "task"
                        | "agent"
                        | "delegate_task"
                        | "spawn_agent"
                        | "spawn_subagent"
                        | "run_subagent"
                        | "subagent"
                        | "new_task"
                        | "dispatch_agent"
                        | "invoke_subagent"
                ) || tool.ends_with("_delegate_task")
                {
                    let who = [s(input, &["agent", "subagent_type", "TypeName", "Role"]), s(input, &["model", "Model"])]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let what = s(input, &["title", "description"])
                        .map(String::from)
                        .or_else(|| s(input, &["prompt", "Prompt", "task", "message"]).map(|p| clip(&redact(&one_line(p)), 160)))
                        .unwrap_or_default();
                    deleg_by_call.insert(id.clone(), delegs.len());
                    delegs.push(Deleg {
                        n,
                        who: if who.is_empty() { tool.clone() } else { who },
                        what,
                        result: String::new(),
                        id: None,
                        state: "running".into(),
                    });
                }
                calls.insert(id.clone(), Call { name: name.clone(), input: input.clone(), cmd });
            }
            EventKind::ToolResult { id, output, error } => {
                bytes += output.len();
                if let Some(subj) = task_calls.remove(id).filter(|_| !error) {
                    static TASK_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Task #(\w+)").unwrap());
                    let tid = TASK_ID.captures(output).map(|c| c[1].to_string()).unwrap_or_else(|| format!("{}", tasks.len() + 1));
                    tasks.push((tid, subj, "pending".into()));
                    tasks_at = Some(n);
                }
                let Some(call) = calls.get(id) else { continue };
                if let Some(c) = call.cmd.and_then(|i| cmds.get_mut(i)) {
                    let failed = *error && !just_no(&c.cmd, output);
                    c.ok = Some(!failed);
                    if failed {
                        c.err = first_error_line(output);
                    }
                    if c.cmd.contains("git ") {
                        for m in SHA_LINE.captures_iter(output).take(5) {
                            note_id(&mut ids, &m[1], 3, n, &clip(&redact(&m[2]), 70));
                        }
                    }
                } else {
                    let key = format!("{} {}", tool_name(&call.name), files_of(&call.name, &call.input).first().map(|f| f.0.as_str()).unwrap_or(""));
                    if *error {
                        tool_errors.push((n, key, first_error_line(output)));
                    } else {
                        tool_ok.push((n, key));
                    }
                }
                for m in URL.find_iter(output).take(3) {
                    note_id(&mut ids, m.as_str(), 1, n, "");
                }
                if let Some(&i) = deleg_by_call.get(id) {
                    let d = &mut delegs[i];
                    d.result = clip(&redact(&one_line(output)), 220);
                    if let Ok(j) = serde_json::from_str::<Value>(output) {
                        d.id = s(&j, &["id", "task_id", "session_id", "agentId"]).map(String::from);
                        let st = s(&j, &["status"]).unwrap_or("");
                        if matches!(st, "done" | "completed" | "finished") {
                            d.state = "done".into();
                        }
                        d.result = s(&j, &["folder", "worktree", "branch"]).unwrap_or("").to_string();
                    } else {
                        // Claude Code's Agent returns when the subagent is done, or at once for one in the background
                        // ("Async agent launched successfully. … agentId: …"), whose end is a later notification.
                        static AGENT_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bagent_?id: ?([\w-]{6,})").unwrap());
                        let head = clip(output, 600);
                        if ["started", "launched", "running in the background", "working in the background"].iter().any(|w| head.contains(w)) {
                            d.id = AGENT_ID.captures(output).map(|c| c[1].to_string());
                            if d.id.is_some() {
                                d.result.clear(); // the launch notice says nothing about the work
                            }
                        } else {
                            d.state = "done".into();
                        }
                    }
                }
            }
        }
    }

    // A delegation is done once a later event says its id finished.
    if delegs.iter().any(|d| d.state == "running" && d.id.is_some()) {
        static STATUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<status>(completed|failed|killed|stopped)</status>").unwrap());
        let news: Vec<(usize, &str)> = events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::User(t) | EventKind::Assistant(t) | EventKind::System(t) | EventKind::Summary(t) => Some((e.n, t.as_str())),
                EventKind::ToolResult { output, .. } => Some((e.n, output.as_str())),
                _ => None,
            })
            .filter(|(_, t)| t.contains("finished") || t.contains("completed") || t.contains("<status>"))
            .collect();
        for d in delegs.iter_mut().filter(|d| d.state == "running") {
            let Some(id) = &d.id else { continue };
            if let Some((_, t)) = news.iter().find(|(n, t)| *n > d.n && t.contains(id.as_str())) {
                d.state = STATUS.captures(t).map(|c| c[1].replace("completed", "done")).unwrap_or_else(|| "done".into());
            }
        }
    }

    let cwd = env.cwd.clone();
    let mut items: Vec<Item> = vec![];

    // Goal: the first thing the user asked. Asks: their latest messages, verbatim.
    // (A greeting or "ok" is not a goal: the first message that says something is.)
    let first = owner.iter().position(|(_, t)| !CHATTER.is_match(t.trim())).unwrap_or(0);
    if let Some((n, t)) = owner.get(first) {
        items.push(Item::new(Kind::Goal, clip(t, 1500)).refs(vec![*n]).weight(90));
    }
    // Every substantive message the user wrote, verbatim: the newest four rank high, the rest compete
    // on recency. Whatever the rule detector misses is still here, in the user's own words.
    let said: Vec<&(usize, String)> = owner.iter().skip(first + 1).filter(|(_, t)| !CHATTER.is_match(t.trim())).collect();
    for (i, (n, t)) in said.iter().rev().enumerate() {
        let w = if i < 4 { 64 - i as i32 * 4 } else { 34 + recency(*n) };
        items.push(Item::new(Kind::Ask, clip(t, if i < 4 { 900 } else { 400 })).refs(vec![*n]).weight(w));
    }

    // Constraints: the user's own imperative sentences, verbatim. Newest first, near-duplicates once. A pasted README
    // or vendor doc is not the user's rules: its "always"/"never" lines are someone else's (still kept verbatim).
    let mut seen = std::collections::HashSet::new();
    let mut constraints = vec![];
    for (n, t) in owner.iter().rev().filter(|(_, t)| !pasted_docs(t)) {
        for sent in claims(t) {
            if sent.len() <= 320
                && (CONSTRAINT.is_match(&sent) || has_arabic(&sent) && (AR_CONSTRAINT.is_match(&sent) || AR_CONSTRAINT.is_match(&crate::arabic(&sent))))
                && seen.insert(item_id(Kind::Constraint, &sent))
            {
                constraints.push(Item::new(Kind::Constraint, sent).refs(vec![*n]).weight(100 + recency(*n)));
            }
        }
    }
    constraints.truncate(40);
    // Newest first: when an older rule shares most of its words with a newer one, say so (the newer one wins).
    let words = |t: &str| -> std::collections::HashSet<String> {
        t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 3).map(String::from).collect()
    };
    for i in 1..constraints.len() {
        let old = words(&constraints[i].text);
        if old.len() >= 2
            && constraints[..i].iter().any(|newer| {
                let n = words(&newer.text);
                old.intersection(&n).count() * 2 >= old.len().max(n.len()) && newer.text != constraints[i].text
            })
        {
            constraints[i].detail = Some("older: a newer rule above may replace it".into());
        }
    }
    items.extend(constraints);

    // Decisions and dead ends the agent stated in its replies.
    let mut dec = vec![];
    let mut dead = vec![];
    let said: Vec<Vec<String>> = assistant.iter().map(|(_, t)| claims(t)).collect();
    // A dead end said by pronoun ("Not worth it, rolled back", "It never connected") names its approach in the
    // sentence before; that one comes along.
    static STARTS_ELLIPTIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(it|that|this|they|not|so|then)\b|^(ده|دي|ف)").unwrap());
    // (Arabic: a verb's object suffix is the "it": شيلناه، استبعدته.)
    static ELLIPTIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(it|that|this|they|not|so|then)\b|\b(it|that|them)\b|منه|عنه|ده|دي|\S(ناه|ته|تها|وه|ناها|ناهم)([\s.،]|$)").unwrap());
    for ((n, _), sents) in assistant.iter().zip(&said).rev() {
        for (k, sent) in sents.iter().cloned().enumerate() {
            if sent.len() > 300 {
                continue;
            }
            if dead_end(&sent) && dead.len() < 8 {
                // Only a sentence that opens with "it/that/not…" or is a few words long leans on the one before.
                let leans = STARTS_ELLIPTIC.is_match(&sent) || sent.split_whitespace().count() <= 6;
                let sent = match k.checked_sub(1).map(|p| &sents[p]) {
                    Some(prev) if leans && prev.len() + sent.len() < 300 => format!("{prev} … {sent}"),
                    _ => sent,
                };
                dead.push(Item::new(Kind::DeadEnd, sent).refs(vec![*n]).weight(50 + recency(*n)));
            } else if decision(&sent) && dec.len() < 8 {
                dec.push(Item::new(Kind::Decision, sent).refs(vec![*n]).weight(45 + recency(*n)));
            }
        }
    }
    // The user's own words count too ("we tried X last month, it kept crashing, so we dropped it"): they are always
    // kept verbatim, and now labeled when they say what was decided or what failed. Up to four of each.
    // Only short messages: long ones are mostly pasted logs, reports and briefs, which say "failed" about other things.
    static LOGLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(\d{4}-\d\d-\d\d|\[|\*\*|- |\d+[-.)] *\w+:)").unwrap());
    let (mut udec, mut udead) = (0, 0);
    for (n, t) in owner.iter().rev().filter(|(_, t)| t.chars().count() <= 200 && !LOGLINE.is_match(t)) {
        for sent in claims(t) {
            if sent.len() > 300 || dec.iter().chain(dead.iter()).any(|d: &Item| d.text == sent) {
                continue;
            }
            if dead_end(&sent) && udead < 4 {
                dead.push(Item::new(Kind::DeadEnd, sent).detail("the user said").refs(vec![*n]).weight(50 + recency(*n)));
                udead += 1;
            } else if decision(&sent) && !CONSTRAINT.is_match(&sent) && udec < 4 {
                dec.push(Item::new(Kind::Decision, sent).detail("the user said").refs(vec![*n]).weight(45 + recency(*n)));
                udec += 1;
            }
        }
    }
    // Dead ends told across a turn: the approach in one message, the failure in the next, giving up in a third. Up to
    // three consecutive agent messages of the same turn are read together when no single sentence held both signals.
    let turn = |n: usize| owner.partition_point(|(u, _)| *u < n);
    let mut i = assistant.len();
    while i > 0 && dead.len() < 8 {
        i -= 1;
        let end = assistant[i].0;
        let mut found = None;
        for j in (i.saturating_sub(2)..=i).rev() {
            if turn(assistant[j].0) != turn(end) {
                break;
            }
            // Progress narration ("Checking …", "Committing …", "Status: …") is not part of a dead end unless it is
            // an attempt, and a window that also reports success ("none leaked", "passes") is not one either.
            // Report bullets, bold labels and voice lines stand alone (a sentence of their own can still be a dead end).
            let sents: Vec<&String> = said[j..=i]
                .iter()
                .flatten()
                .filter(|s| (!NARRATION.is_match(s) || signals(s).2) && !s.starts_with("- ") && !s.starts_with("**") && !s.starts_with('<'))
                .collect();
            if sents.iter().any(|s| SUCCESS.is_match(s)) {
                continue;
            }
            let sig: Vec<(bool, bool, bool)> = sents.iter().map(|s| signals(s)).collect();
            let bad = sig.iter().any(|x| x.0);
            // Across messages, the later signal must point back: it names something the window named, or says "it".
            // A later signal must point back to the first sentence: it names the same thing, or says "it".
            let linked = sents
                .iter()
                .zip(&sig)
                .skip(1)
                .any(|(s, x)| (x.0 || x.1) && (ELLIPTIC.is_match(s) || s.split_whitespace().count() <= 3 || names_shared(s, sents[0])));
            // Across messages it takes an explicit attempt to open the story (or the message just before it) and a
            // bad outcome in it: agents narrate a lot, and loose joins of status lines are not dead ends.
            let opened = sig.first().is_some_and(|x| x.2)
                || j.checked_sub(1).filter(|&p| turn(assistant[p].0) == turn(end)).and_then(|p| said[p].last()).is_some_and(|s| signals(s).2);
            // Within one message only the sentence rules above apply (long reports join unrelated sentences).
            if j < i && linked && opened && bad {
                found = Some((j, sents, sig));
                break;
            }
        }
        let Some((j, sents, sig)) = found else { continue };
        let known = sents.iter().any(|s| dead.iter().any(|d: &Item| d.text.contains(s.as_str())));
        if !known {
            // The window's first sentence names the approach; then every sentence that carries a signal. When the
            // first one only says "it", the approach is in the message before (same turn).
            let mut parts: Vec<&str> =
                sents.iter().zip(&sig).enumerate().filter(|(k, (_, (b, g, t)))| *k == 0 || *b || *g || *t).map(|(_, (s, _))| s.as_str()).collect();
            // The approach is usually named just before the failure: the previous message's last sentence comes
            // along (same turn) unless the window already opens with an attempt.
            let opens_with_attempt = sig.first().is_some_and(|x| x.2);
            if let Some(prev) = j.checked_sub(1).filter(|&p| turn(assistant[p].0) == turn(end) && !opens_with_attempt).and_then(|p| said[p].last()) {
                parts.insert(0, prev);
            }
            dead.push(Item::new(Kind::DeadEnd, clip(&redact(&parts.join(" … ")), 300)).refs(vec![assistant[j].0, end]).weight(50 + recency(end)));
        }
        i = j;
    }
    items.extend(dec);
    items.extend(dead);

    // Delegations: running ones matter most.
    for d in &delegs {
        let (st, done) = (&d.state, d.state != "running");
        let id = d.id.as_deref().map(|i| format!(" · id {i}")).unwrap_or_default();
        items.push(
            Item::new(Kind::Delegation, format!("{} → {}", d.who, d.what))
                .detail(format!("{st}{id}{}", if d.result.is_empty() { String::new() } else { format!(" · {}", d.result) }))
                .refs(vec![d.n])
                .status(if done { Status::Done } else { Status::Active })
                .weight(if done { 35 } else { 85 } + recency(d.n)),
        );
    }

    // Plan: whichever list was written last (TodoWrite / update_plan, or Claude Code's task tools).
    if tasks_at.is_some_and(|t| todos.as_ref().is_none_or(|(n, _)| t > *n)) {
        todos = Some((tasks_at.unwrap(), tasks.iter().map(|t| (t.1.clone(), t.2.clone())).collect()));
    }
    if let Some((n, list)) = &todos {
        for (t, st) in list {
            let done = st == "completed" || st == "done";
            items.push(Item::new(Kind::Task, t.clone()).detail(st.clone()).refs(vec![*n]).status(if done { Status::Done } else { Status::Active }).weight(
                if done {
                    20
                } else if st == "in_progress" {
                    80
                } else {
                    70
                },
            ));
        }
    }

    // Files: changed ones always, read-only ones by how often and how recently.
    for (p, f) in &files {
        let changed = f.edited + f.written > 0;
        let mut how = vec![];
        if f.written > 0 {
            how.push(format!("written {}×", f.written));
        }
        if f.edited > 0 {
            how.push(format!("edited {}×", f.edited));
        }
        if f.read > 0 {
            how.push(format!("read {}×", f.read));
        }
        let scratch = p.starts_with("/tmp/") || p.starts_with("/var/folders/") || p.contains("/.local/share/") || p.contains("/.cache/");
        // Changed files rank above older messages: a path is short and the agent needs it to keep working.
        let w = if scratch {
            4
        } else if changed {
            66
        } else {
            22 + f.read.min(8) as i32
        } + recency(f.last);
        items.push(Item::new(Kind::File, rel(p, cwd.as_deref())).detail(how.join(", ")).refs(f.refs.clone()).weight(w));
    }

    // Commands and errors. An error is fixed when the same command later succeeds.
    let keys: Vec<String> = cmds.iter().map(|c| command_key(&c.cmd)).collect();
    let mut last_ok: HashMap<&str, usize> = HashMap::new();
    for i in (0..cmds.len()).filter(|&i| cmds[i].ok == Some(true)) {
        last_ok.insert(&keys[i], i);
    }
    for (i, c) in cmds.iter().enumerate() {
        if c.ok != Some(false) {
            continue;
        }
        let fixed = last_ok.get(keys[i].as_str()).is_some_and(|&l| l > i);
        let err = if c.err.is_empty() { "failed".to_string() } else { c.err.clone() };
        items.push(
            Item::new(Kind::Error, err)
                .detail(format!("{} · `{}`", if fixed { "fixed later" } else { "unresolved" }, clip(&redact(&one_line(&c.cmd)), 120)))
                .refs(vec![c.n])
                .status(if fixed { Status::Done } else { Status::Active })
                .weight(if fixed { 12 } else { 75 } + recency(c.n)),
        );
    }
    for (n, key, line) in &tool_errors {
        let fixed = tool_ok.iter().any(|(m, k)| m > n && k == key);
        if !fixed {
            items.push(Item::new(Kind::Error, line.clone()).detail(format!("unresolved · {}", key.trim())).refs(vec![*n]).weight(72 + recency(*n)));
        }
    }
    let mut recent: Vec<&Cmd> = vec![];
    for c in cmds.iter().rev() {
        if recent.len() >= 10 {
            break;
        }
        if !recent.iter().any(|r| r.cmd == c.cmd) {
            recent.push(c);
        }
    }
    for c in recent {
        let mark = match c.ok {
            Some(true) => "ok",
            Some(false) => "failed",
            None => "no result",
        };
        items.push(Item::new(Kind::Command, clip(&redact(&one_line(&c.cmd)), 200)).detail(mark).refs(vec![c.n]).weight(18 + recency(c.n)));
    }

    // Exact identifiers, ranked by how often and how recently they came up.
    if let Some(b) = &env.branch {
        note_id(&mut ids, b, 5, total, "current branch");
    }
    let mut idv: Vec<_> = ids.into_iter().collect();
    // Ties broken by the id itself: the map's order is random per run, and packs must be reproducible.
    idv.sort_by(|(a, (sa, na, _)), (b, (sb, nb, _))| (-(sa * 4 + recency(*na)), a).cmp(&(-(sb * 4 + recency(*nb)), b)));
    for (id, (score, n, detail)) in idv.into_iter().filter(|(_, (s, _, _))| *s >= 2).take(16) {
        items.push(Item::new(Kind::Id, id).detail(detail).refs(vec![n]).weight(30 + score.min(20)));
    }

    // The agent's report at the end of each turn (its last words before the user spoke again), verbatim: that is where
    // it says what it chose and what failed, in whatever words or language. Kept like the user's own messages, only
    // its asserted sentences, newest first, and cut before files when the budget is tight.
    // A turn ends when the user speaks before the agent's next message (owner and assistant are in event order).
    let turn_end = |i: usize| {
        let next_user = owner.get(owner.partition_point(|(u, _)| *u <= assistant[i].0)).map(|(u, _)| *u);
        assistant.get(i + 1).is_none_or(|(m, _)| next_user.is_some_and(|u| u < *m))
    };
    let reports: Vec<&(usize, String)> = (0..assistant.len()).filter(|&i| turn_end(i)).map(|i| &assistant[i]).collect();
    for (k, (n, t)) in reports.iter().rev().take(4).enumerate() {
        let said = claims(&redact(t)).join(". ");
        if said.len() >= 20 {
            items.push(Item::new(Kind::Note, clip(&said, 400)).detail(crate::supersede::REPORT).refs(vec![*n]).weight(30 - k as i32 * 3));
        }
    }

    // The harness's own last summary is kept as a low-priority note: it goes first when the budget is tight.
    if let Some((n, t)) = summaries.last() {
        items.push(Item::new(Kind::Note, clip(&redact(t), 1500)).detail("the harness's own last compaction summary").refs(vec![*n]).weight(8));
    }

    // Plans replace each other: only the newest pinned plan counts.
    if let Some(last) = pins.iter().rposition(|p| p.kind == Kind::Task) {
        let keep = pins[last].id.clone();
        pins.retain(|p| p.kind != Kind::Task || p.id == keep);
    }
    items.extend(pins);
    dedupe(&mut items);
    // Nothing secret leaves the transcript: packs are stored and injected.
    for it in items.iter_mut() {
        it.text = redact(&it.text);
        it.detail = it.detail.as_deref().map(redact);
    }
    Pack {
        v: PACK_VERSION,
        session,
        harness: harness.to_string(),
        transcript: None,
        env,
        items,
        narrative: None,
        stats: Stats { events: events.len(), tokens: bytes / 4, compactions: summaries.len() },
    }
}

/// Same id twice: keep the stronger one (a pin beats an extracted copy), merge refs.
pub fn dedupe(items: &mut Vec<Item>) {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    for it in items.drain(..) {
        match at.get(&it.id) {
            Some(&i) => {
                let keep = &mut out[i];
                let refs: Vec<usize> = keep.refs.iter().chain(it.refs.iter()).copied().collect();
                if it.source == Source::Pin || it.weight > keep.weight {
                    *keep = it;
                }
                keep.refs = refs;
                keep.refs.sort_unstable();
                keep.refs.dedup();
            }
            None => {
                at.insert(it.id.clone(), out.len());
                out.push(it);
            }
        }
    }
    *items = out;
}

#[cfg(test)]
mod claim_tests {
    use super::{claims, dead_end, decision};
    #[test]
    fn dead_ends_and_decisions_by_structure_not_phrase() {
        for s in [
            "Tried zephyr first but it deadlocked under load, so I dropped it",
            "Gave corvid a shot, but it leaked memory, so we ripped it out",
            "We moved away from lumen after it kept segfaulting",
            "جربنا river ووقع في أول اختبار حمل، سيبناه",
            "basalt بياكل الذاكرة فبطلناه",
            "حاولت أظبط quill بس مفيش فايدة",
        ] {
            assert!(dead_end(s), "dead end: {s}");
        }
        for s in ["Landed on tessellate because it ships with types", "We're sticking with nimbus for now", "رسينا على ferro في الآخر", "الاختيار وقع على zephyr"]
        {
            assert!(decision(s), "decision: {s}");
        }
        assert!(!dead_end("Fixed the crash and switched to the new API"), "a fixed failure is not a dead end");
    }
    #[test]
    fn questions_hedges_and_other_peoples_stories_are_not_claims() {
        for t in [
            "Should we go with zephyr? Not sure yet.",
            "If we had chosen corvid last year, the migration would have been easier.",
            "Some teams abandoned lumen, but our setup is different.",
            "Maybe we should use quill someday, what do you think?",
            "لو كنا استخدمنا basalt كان زمانا خلصنا.",
        ] {
            assert!(claims(t).iter().all(|c| !dead_end(c) && !decision(c)), "not a claim: {t} -> {:?}", claims(t));
        }
        assert_eq!(claims("Going with zephyr. Is it fast?"), vec!["Going with zephyr".to_string()]);
    }
    #[test]
    fn code_and_other_peoples_choices_are_not_claims() {
        assert!(claims("```js\n// we decided to replace zephyr here\n```").is_empty(), "fenced code");
        assert!(claims("    # dropped corvid because it hung").is_empty(), "indented code comment");
        for t in ["Our competitors chose lumen for their apps.", "Netflix migrated away from quill years ago.", "Their team decided to go with basalt."] {
            assert!(claims(t).is_empty(), "third party: {t}");
        }
        // ...while the agent's own sentences that open with a verb or an adverb stay.
        assert_eq!(claims("Removed it and went back to nginx.").len(), 1);
        assert_eq!(claims("Then switched to ferro for the cache.").len(), 1);
    }
    #[test]
    fn arabic_roots_take_prefixes_and_suffixes() {
        for s in ["هنعتمد zephyr للتخزين", "استقرينا عليه: corvid", "ثبتنا على lumen خلاص", "هنشتغل بـ quill من النهارده"]
        {
            assert!(decision(s), "decision: {s}");
        }
        for s in ["basalt بياكل الذاكرة فبطلناه", "جربت ferro وطلع تقيل جداً", "nimbus مكانش بيشتغل مع ويندوز فاستبعدته"]
        {
            assert!(dead_end(s), "dead end: {s}");
        }
        assert!(!dead_end("وقفت سبع سيرفيسز تقيلة"), "stopping heavy services is not a dead end");
        assert!(!decision("عسل كمل بقى"), "carry on is not a choice");
        assert!(!dead_end("«سيبنا zephyr بعد أسبوع» قالها في البودكاست"), "quoted speech");
    }
}

#[cfg(test)]
mod source_tests {
    use super::{dead_end, pasted_docs};
    #[test]
    fn quotes_and_pasted_docs_are_not_the_users_claims() {
        assert!(!dead_end("As their CTO put it, 'we abandoned zephyr in a week because it kept crashing'"), "single-quoted speech");
        assert!(dead_end("Tried zephyr, it kept crashing, so we dropped it"), "our own words still count");
        let readme = format!(
            "# acme-sdk\n\n## Installation\n\n```sh\nnpm install acme\n```\n\n## Usage\n\nAlways call init() first. Never share your key.\n\n## License\n\nMIT\n{}",
            "Lorem ipsum dolor sit amet. ".repeat(50)
        );
        assert!(pasted_docs(&readme));
        assert!(!pasted_docs("Always run the tests before pushing. Never touch migrations."));
    }
}
