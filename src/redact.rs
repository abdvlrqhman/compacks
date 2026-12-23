//! Secrets out of everything Compacks stores or injects. Patterns, no model: keys and tokens with a
//! known shape, private key blocks, JWTs, passwords in URLs, and assignments to secret-looking names.
use regex_lite::{Captures, Regex};
use std::sync::LazyLock;

const R: &str = "[redacted]";

static PRIVATE_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\s\S]*?(-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|$)").unwrap());
static JWT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\beyJ[\w-]{8,}\.eyJ[\w-]{8,}\.[\w-]{8,}").unwrap());
static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b(sk-ant-[\w-]{10,}|sk-(?:proj-)?[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}|glpat-[\w-]{20,}|",
        r"xox[abposr]-[\w-]{10,}|AIza[\w-]{30,}|ya29\.[\w-]{20,}|npm_[A-Za-z0-9]{36}|tskey-[\w-]{20,}|hf_[A-Za-z0-9]{30,}|",
        r"sk_(?:live|test)_[A-Za-z0-9]{20,}|rk_(?:live|test)_[A-Za-z0-9]{20,}|(?:AKIA|ASIA)[A-Z0-9]{16})\b"
    ))
    .unwrap()
});
static URL_PASSWORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://[^\s:/@]*):[^\s/\x22'<>]+@").unwrap());
static ASSIGNED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b([A-Za-z0-9_.-]*?(secret|passw(?:or)?d|passphrase|pwd|token|api[_-]?key|access[_-]?key|private[_-]?key|credential|session[_-]?key)[A-Za-z0-9_.-]*)(\\*["']?\s*[:=]\s*\\*["']?)([^\s"',;)]{4,})"#).unwrap()
});
/// A quoted password goes whole, spaces, commas and all.
static QUOTED_PASSWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b([A-Za-z0-9_.-]*(?:secret|passw(?:or)?d|passphrase|pwd)[A-Za-z0-9_.-]*["']?\s*[:=]\s*)(?:"(?:[^"\\\n]|\\.)+"|'[^'\n]+')"#).unwrap()
});
/// Webhook and bot URLs whose path is the credential: whoever has the URL can post.
static WEBHOOK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(hooks\.slack(?:-gov)?\.com/(?:services|workflows|triggers)/|discord(?:app)?\.com/api/(?:v\d+/)?webhooks/\d+/|",
        r"api\.telegram\.org/(?:file/)?bot|\.webhook\.office\.com/webhookb2/)[^\s\x22'<>)?]*[^\s\x22'<>)?/](/(?:sendMessage|getUpdates|getMe|setWebhook)\b)?"
    ))
    .unwrap()
});
/// Passwords given to a command: `--password X`, `sshpass -p X`, `mysql -pX`, `curl -u user:X`.
static FLAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r#"(--(?:password|passwd|passphrase|pass|pwd|token|secret|api-?key|access-token|auth-token|client-secret)(?:=|\s+)|\bsshpass\s+-p\s*|"#,
        r#"\b(?:mysql|mysqldump|mysqladmin|mariadb|mariadb-dump)\b[^\n|;&]*?\s-p|\bcurl\b[^\n|;&]*?\s(?:-u|--user)[ =]?\s*["']?[^\s:"']+:)("[^"\n]+"|'[^'\n]+'|[^\s"']+)"#
    ))
    .unwrap()
});
static COOKIE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\b((?:set-)?cookie:\s*)[\w.-]+=[^\n"']+"#).unwrap());
static BEARER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]{16,}").unwrap());

/// A provider prefix and an opaque body, whatever the provider: `pypi-…`, `SG.….…`, `dop_v1_…`, `npm_…`, `hf_…`.
static PREFIXED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Za-z][A-Za-z0-9]{1,23}(?:[_.-][A-Za-z0-9]{1,10}){0,2}[_.-][A-Za-z0-9_.-]{16,}").unwrap());
/// A long opaque token with no prefix at all.
static OPAQUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_+/=-]{24,}").unwrap());
/// A run of text with no space in it: paths, file names and ids are judged whole, not by the piece a pattern matched.
static RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[^\s"'`<>()\[\]{},;|]+"#).unwrap());
static UUID_ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}").unwrap());
/// Words that name a secret, English and Arabic; the value that follows is a secret whatever its shape.
static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:^|[^A-Za-z0-9_])(?:api[ _-]?keys?|keys?|secrets?|tokens?|passwords?|passwd|pwd|credentials?|auth(?:orization)?|bearer|",
        r"access[ _-]?keys?|private[ _-]?keys?|signature|seed phrase|mnemonic|recovery phrase)",
        // Arabic, with a conjunction or preposition, the article and possessive endings around the word
        r"|(?:^|[\s\x22'«(:])(?:و|ب|ل|ف)?(?:ال)?(?:مفتاح|مفاتيح|توكن|توكين|كلمة (?:ال)?سر|كلمه (?:ال)?سر|كلمة (?:ال)?مرور|كلمه (?:ال)?مرور|",
        r"رمز (?:ال)?(?:وصول|دخول|تحقق)|باسورد|باسوورد|رقم (?:ال)?سري|بيانات (?:ال)?اعتماد|سر|عبارة (?:ال)?استرداد)(?:ي|نا|ك|ه|ها|كم)?"
    ))
    .unwrap()
});
/// Credential-bearing URL query parameters (presigned URLs, SAS, OAuth): the value goes, the URL stays.
static URL_PARAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)([?&;](?:x-(?:amz|goog|ms)-)?(?:sig|signature|auth|authorization|(?:access|id|refresh|session|security|auth)[_-]?token|token|",
        r"(?:api[_-]?)?key|apikey|(?:client[_-]?)?secret|credential|password|passwd|pwd|code_verifier)=)([^&#\s\x22'<>]+)"
    ))
    .unwrap()
});
/// A token used as a URL's user name: https://<token>@host.
static URL_USER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://)([^\s:/@]{16,})@").unwrap());
/// Shape families with no separator a prefix rule could see: letters glued to a long hex body (dapi<hex>-2), a
/// secret-ish word glued to an opaque body (key<14>), a secret-ish prefix on a UUID (sdk-<uuid>), grouped license keys.
static GLUED_HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([a-z]{2,8})([0-9a-f]{24,})(?:-\d{1,2})?\b").unwrap());
static GLUED_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:key|tok|token|secret|pat|sk|api)([A-Za-z0-9]{12,})(?:[._-][A-Za-z0-9]{16,})?\b").unwrap());
static PREFIXED_UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:sdk|key|api|apikey|secret|token|sk|sec|auth|priv|client)[-_][0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b").unwrap()
});
static LICENSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Z0-9]{4,6}(?:-[A-Z0-9]{4,6}){3,}\b").unwrap());
/// Public by design, never redacted: SSH public keys, publishable keys, subresource-integrity hashes.
static PUBLIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bssh-(?:rsa|ed25519|dss|ecdsa-sha2-nistp\d+)\s+[A-Za-z0-9+/=]{20,}|\bpk_(?:live|test)_[A-Za-z0-9]+|\bsha(?:256|384|512)-[A-Za-z0-9+/=]{20,}")
        .unwrap()
});
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s)>\]"'`]+"#).unwrap());
static UUID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$").unwrap());

/// Looks random rather than like a name: many digits among the letters, or case flipping between most neighbouring
/// letters (`myLongVariableName2` and `snake_case_name2` do neither). Shapes that must survive never count: git SHAs
/// and checksums (hex), UUIDs, version strings.
fn opaque(t: &str) -> bool {
    let t = t.trim_end_matches(['.', '-', '_']);
    let alnum: Vec<char> = t.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let letters: Vec<char> = alnum.iter().copied().filter(|c| c.is_ascii_alphabetic()).collect();
    if letters.is_empty() || alnum.len() < 12 {
        return false;
    }
    let hex = alnum.iter().all(|c| c.is_ascii_hexdigit()); // separators aside: a UUID or SHA piece
    let version = t.split(['.', '-']).all(|p| p.chars().all(|c| c.is_ascii_digit()) || p.len() <= 6);
    if hex || version || UUID.is_match(t) {
        return false;
    }
    let digits = alnum.len() - letters.len();
    let pairs = (letters.len() - 1).max(1);
    let flips = letters.windows(2).filter(|w| w[0].is_ascii_uppercase() != w[1].is_ascii_uppercase()).count();
    // camelCase flips case at every word but almost never has two capitals in a row; random text has both often.
    let caps = letters.windows(2).filter(|w| w[0].is_ascii_uppercase() && w[1].is_ascii_uppercase()).count();
    digits * 100 >= alnum.len() * 12 || (flips * 100 >= pairs * 30 && caps * 100 >= pairs * 8)
}

/// Text that must survive whole: URLs, UUIDs, paths, file names. A password in a URL is handled on its own, and the
/// known-prefix patterns (`ghp_…`, `sk-…`) run before this, wherever the token is.
fn keep_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = URL.find_iter(text).chain(UUID_ANY.find_iter(text)).map(|m| (m.start(), m.end())).collect();
    for m in RUN.find_iter(text) {
        let r = m.as_str().trim_end_matches(['.', ':']);
        // A path has a plain word among its parts (srv, out, tmp, src); a base64 secret with a '/' in it has none.
        let path = r.contains('/')
            && (r.starts_with(['/', '~', '.']) || r.split('/').any(|p| p.len() >= 2 && p.chars().all(|c| c.is_ascii_lowercase() || "-_.".contains(c))));
        // A file name ends in a short extension (scene_04_frame_0142.png).
        let file = r.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && (1..=5).contains(&ext.len())
                && ext.starts_with(|c: char| c.is_ascii_lowercase())
                && ext.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
        if path || file {
            spans.push((m.start(), m.start() + r.len()));
        }
    }
    spans
}

fn in_spans(spans: &[(usize, usize)], a: usize, b: usize) -> bool {
    spans.iter().any(|&(x, y)| a < y && b > x)
}

/// Structural detection: a prefix plus an opaque body, or a long token mixing upper, lower and digits.
fn generic(text: &str) -> String {
    let keep = keep_spans(text);
    // The body is the longest part after the prefix; a provider prefix makes even a hex body a secret (dop_v1_<hex>).
    let mut hits: Vec<(usize, usize)> = PREFIXED
        .find_iter(text)
        .filter(|m| {
            // Base64url bodies carry their own - and _, so look at the whole body as well as its longest piece.
            let rest = m.as_str().split_once(['_', '-', '.']).map_or("", |(_, r)| r);
            let piece = rest.split(['_', '-', '.']).max_by_key(|p| p.len()).unwrap_or("");
            let hex = piece.len() >= 24 && piece.chars().all(|c| c.is_ascii_hexdigit());
            // After a prefix, digits plus both cases is enough (a camelCase name has no digit, a snake_case one no capital).
            let mixed =
                rest.chars().any(|c| c.is_ascii_digit()) && rest.chars().any(|c| c.is_ascii_uppercase()) && rest.chars().any(|c| c.is_ascii_lowercase());
            !in_spans(&keep, m.start(), m.end()) && rest.len() >= 16 && (opaque(rest) || mixed || (piece.len() >= 16 && opaque(piece)) || hex)
        })
        .map(|m| (m.start(), m.end()))
        .collect();
    for m in OPAQUE.find_iter(text) {
        let t = m.as_str();
        let mixed = t.chars().any(|c| c.is_ascii_lowercase()) && t.chars().any(|c| c.is_ascii_uppercase()) && t.chars().any(|c| c.is_ascii_digit());
        // Long enough, mixing all three, is opaque on its own; shorter ones must also look random.
        if mixed && (t.len() >= 32 || opaque(t)) && !in_spans(&keep, m.start(), m.end()) && !hits.iter().any(|&(a, b)| m.start() < b && m.end() > a) {
            hits.push((m.start(), m.end()));
        }
    }
    hits.sort();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (a, b) in hits {
        if a >= last {
            out.push_str(&text[last..a]);
            out.push_str(R);
            last = b;
        }
    }
    out.push_str(&text[last..]);
    out
}

/// The text with every secret it recognises replaced by `[redacted]`.
pub fn redact(text: &str) -> String {
    // Public material is set aside first so no rule touches it, and put back at the end.
    let public: Vec<String> = PUBLIC.find_iter(text).map(|m| m.as_str().to_string()).collect();
    if !public.is_empty() {
        let mut masked = text.to_string();
        for (k, p) in public.iter().enumerate() {
            masked = masked.replacen(p.as_str(), &format!("\u{E000}{k}\u{E000}"), 1);
        }
        let mut out = redact_all(&masked);
        for (k, p) in public.iter().enumerate() {
            out = out.replacen(&format!("\u{E000}{k}\u{E000}"), p, 1);
        }
        return out;
    }
    redact_all(text)
}

/// `re.replace_all`, skipped when none of `needs` (ASCII, any case) is in the text: the pattern can't match without
/// one of them, and looking for a word costs far less than running a pattern over a long transcript.
fn swap<'t>(re: &Regex, needs: &[&str], text: &'t str, with: impl regex_lite::Replacer) -> std::borrow::Cow<'t, str> {
    if needs.iter().any(|n| crate::contains_ci(text.as_bytes(), n.as_bytes())) { re.replace_all(text, with) } else { text.into() }
}

fn redact_all(text: &str) -> String {
    let t = swap(&PRIVATE_KEY, &["PRIVATE KEY"], text, "[redacted private key]");
    let t = swap(&JWT, &["eyJ"], &t, R);
    let t = TOKENS.replace_all(&t, R);
    let t = swap(&URL_PASSWORD, &["://"], &t, |c: &Captures| format!("{}:{R}@", &c[1]));
    let t = swap(&WEBHOOK, &["hooks.slack", "webhook", "api.telegram"], &t, |c: &Captures| format!("{}{R}{}", &c[1], c.get(2).map_or("", |m| m.as_str())));
    let t = swap(&COOKIE, &["cookie"], &t, |c: &Captures| format!("{}{R}", &c[1]));
    let t = swap(&FLAG, &["--", "sshpass", "mysql", "mariadb", "curl"], &t, |c: &Captures| {
        let v = c[2].trim_matches(['"', '\'']);
        // "the --token option", a variable, a placeholder and the next option are not values
        if v.chars().count() < 4 || plain(v) || v.starts_with(['$', '<', '{', '-', '[', '%']) { c[0].to_string() } else { format!("{}{R}", &c[1]) }
    });
    let t = swap(&QUOTED_PASSWORD, &["secret", "pass", "pwd"], &t, |c: &Captures| format!("{}\"{R}\"", &c[1]));
    // A password's value always goes; a token's or key's only when it looks random, so "max_tokens=200000" stays.
    let t = swap(&ASSIGNED, &["secret", "pass", "pwd", "token", "key", "credential"], &t, |c: &Captures| {
        let (what, value) = (c[2].to_lowercase(), &c[4]);
        let random =
            (value.len() >= 12 && value.chars().any(|ch| ch.is_ascii_digit()) && value.chars().any(|ch| ch.is_ascii_alphabetic())) || value.len() >= 20;
        if what.contains("secret") || what.contains("pass") || what.contains("pwd") || random { format!("{}{}{R}", &c[1], &c[3]) } else { c[0].to_string() }
    });
    let t = swap(&BEARER, &["Bearer", "Basic"], &t, |c: &Captures| format!("{} {R}", &c[1]));
    let t = swap(&URL_PARAM, &["="], &t, |c: &Captures| format!("{}{R}", &c[1]));
    let t = swap(&URL_USER, &["://"], &t, |c: &Captures| if plain(&c[2]) { c[0].to_string() } else { format!("{}{R}@", &c[1]) });
    let t = GLUED_HEX.replace_all(&t, |c: &Captures| {
        // the letters must not all be hex themselves (a SHA is all hex), and the body must mix digits and letters
        let letters = c[1].chars().any(|ch| !ch.is_ascii_hexdigit());
        let mixed = c[2].chars().any(|ch| ch.is_ascii_digit()) && c[2].chars().any(|ch| ch.is_ascii_alphabetic());
        if letters && mixed { R.to_string() } else { c[0].to_string() }
    });
    let t = GLUED_WORD.replace_all(&t, |c: &Captures| {
        let b = &c[1];
        let (up, low, dig) =
            (b.chars().any(|ch| ch.is_ascii_uppercase()), b.chars().any(|ch| ch.is_ascii_lowercase()), b.chars().any(|ch| ch.is_ascii_digit()));
        if (up && low) || (dig && (up || low)) { R.to_string() } else { c[0].to_string() }
    });
    let t = swap(&PREFIXED_UUID, &["-"], &t, R);
    let t = swap(&LICENSE, &["-"], &t, |c: &Captures| {
        let v = &c[0];
        let ok = v.chars().any(|ch| ch.is_ascii_digit()) && v.chars().any(|ch| ch.is_ascii_uppercase()) && !UUID.is_match(v);
        if ok { R.to_string() } else { v.to_string() }
    });
    generic(&named(&t))
}

/// An ordinary word, not a secret: lowercase, Capitalized or CAPS, at most 20 letters (any script; Arabic has no case).
fn plain(v: &str) -> bool {
    let letters: Vec<char> = v.chars().filter(|ch| ch.is_alphabetic()).collect();
    let flips = letters.windows(2).filter(|w| w[0].is_uppercase() != w[1].is_uppercase()).count();
    v.chars().all(|ch| ch.is_alphabetic() || ch == '-') && !v.starts_with('-') && flips <= 1 && letters.len() <= 20
}

/// After a word that names a secret (and up to three filler words: "مفتاح النشر:", "the deploy token for staging is"),
/// the first longer token is the secret, whatever its shape: letters only, hex, digits or mixed. A seed phrase is the
/// run of words after its name.
fn named(text: &str) -> String {
    const FILLER: [&str; 22] =
        ["is", "was", "are", "=", ":", "-", "->", "→", "the", "a", "our", "my", "your", "new", "old", "for", "of", "to", "here", "used", "هو", "هي"];
    let mut cut: Vec<(usize, usize)> = vec![];
    for m in NAMED.find_iter(text) {
        // The word must stand alone: "token_count", "ig-token-cannot.md" and "tokenizer" are not it.
        let after = &text[m.end()..];
        if after.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.') && !has_arabic(m.as_str()) {
            continue;
        }
        let seed = m.as_str().to_lowercase().contains("seed") || m.as_str().contains("mnemonic") || m.as_str().contains("استرداد");
        let arabic = has_arabic(m.as_str());
        let word = m.as_str().to_lowercase();
        let password = ["pass", "pwd", "باس", "سر", "مرور"].iter().any(|p| word.contains(p));
        let mut pos = m.end();
        let (mut words, mut skipped, mut sep) = (0, 0, false);
        for (k, w) in after.split_whitespace().take(if seed { 30 } else { 6 }).enumerate() {
            let at = text[pos..].find(w).map(|i| pos + i).unwrap_or(pos);
            pos = at + w.len();
            let v = w.trim_matches(|c: char| "\"'`,;:()[]{}«».".contains(c));
            if w.ends_with(':') || w.ends_with('=') {
                sep = true;
            }
            if v.is_empty() {
                continue; // a lone ':' or '='
            }
            if seed {
                if v.chars().all(|c| c.is_ascii_lowercase()) {
                    words += 1;
                    if words >= 12 {
                        cut.push((m.end(), pos));
                    }
                    continue;
                }
                break;
            }
            if FILLER.contains(&v.to_lowercase().as_str()) {
                sep |= ["is", "was", "are", "=", ":", "->", "→", "هو", "هي"].contains(&v.to_lowercase().as_str());
                continue;
            }
            // Arabic: up to two plain words between ("مفتاح النشر:", "التوكن بتاعنا"); English: a few plain words only
            // when a separator follows ("the deploy token for staging is …").
            if plain(v) && skipped < if arabic { 2 } else { 3 } && (arabic && has_arabic(v) || !has_arabic(v) && v.chars().count() <= 12) {
                skipped += 1;
                continue;
            }
            // A value: right after the word or a separator; never an option, a variable or code; never Arabic text.
            let value_like = !v.starts_with(['-', '$', '%', '<', '{', '@', '#']) && !v.contains(['\\', '|', '(', ')', '[', ']']) && !has_arabic(v);
            let placed = k == 0 || sep || arabic;
            // names, not values: ANTHROPIC_API_KEY, access_token
            let env_name = v.contains('_')
                && (v.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') || v.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
            let path = v.contains('/') && v.split('/').any(|p| p.len() >= 2 && p.chars().all(|c| c.is_ascii_lowercase() || "-_.~".contains(c)));
            // Keys are long; people's passwords are not ("the password is hunter2"): five characters mixing letters and digits.
            let long = v.chars().count() >= 8
                || password && v.chars().count() >= 5 && v.chars().any(|c| c.is_ascii_digit()) && v.chars().any(|c| c.is_ascii_alphabetic());
            if placed && value_like && long && !(plain(v) || env_name || path || v.contains("://") || v.starts_with("[redacted")) {
                let start = at + w.find(v).unwrap_or(0);
                cut.push((start, start + v.len()));
            }
            break;
        }
    }
    cut.sort();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (a, b) in cut {
        if a >= last {
            out.push_str(&text[last..a]);
            out.push_str(R);
            last = b;
        }
    }
    out.push_str(&text[last..]);
    out
}

fn has_arabic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::redact;
    #[test]
    fn redacts_known_shapes_and_keeps_harmless_values() {
        assert_eq!(redact("export ANTHROPIC_API_KEY=sk-ant-api03-abcdefghijklmnop"), "export ANTHROPIC_API_KEY=[redacted]");
        assert_eq!(redact("token ghp_abcdefghijklmnopqrstuvwxyz0123456789"), "token [redacted]");
        assert_eq!(redact("postgres://app:hunter2@db:5432/x"), "postgres://app:[redacted]@db:5432/x");
        assert_eq!(redact("password: hunter2"), "password: [redacted]");
        assert_eq!(redact("Authorization: Bearer abcdefghijklmnopqrstuv"), "Authorization: Bearer [redacted]");
        assert_eq!(redact("max_tokens=200000"), "max_tokens=200000");
        assert_eq!(redact("tokenizer: porter"), "tokenizer: porter");
        assert!(redact("-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY-----").starts_with("[redacted private key]"));
    }

    /// Deterministic pseudo-random bodies (no dependency): `n` chars from `alphabet`.
    fn body(seed: &mut u64, n: usize, alphabet: &str) -> String {
        let a: Vec<char> = alphabet.chars().collect();
        (0..n)
            .map(|_| {
                *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                a[(*seed >> 33) as usize % a.len()]
            })
            .collect()
    }

    #[test]
    fn secret_suite_no_format_leaks() {
        const B62: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        const B64: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        const HEX: &str = "0123456789abcdef";
        const B36: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
        // (prefix, body length, alphabet, suffix part): real formats, then providers invented for this test only.
        let formats: [(&str, usize, &str); 30] = [
            ("pypi-AgEIcHlwaS5vcmc", 60, B64),
            ("SG.", 22, B64), // SendGrid: SG.<22>.<43>, second part added below
            ("rk_live_", 24, B62),
            ("npm_", 36, B62),
            ("dop_v1_", 64, HEX),
            ("sk_live_", 24, B62),
            ("hf_", 34, B62),
            ("sk-ant-api03-", 40, B64),
            ("sk-proj-", 48, B64),
            ("ghp_", 36, B62),
            ("github_pat_", 60, B62),
            ("glpat-", 20, B64),
            ("xoxb-", 40, B36),
            ("AIza", 35, B64),
            ("ya29.", 40, B64),
            ("tskey-auth-", 30, B62),
            ("zk_prod_", 32, B62),
            ("acme-live-", 40, B36),
            ("flx.", 30, B62),
            ("nbx_tok_", 28, B62),
            ("qv-", 40, B62),
            ("mz_secret_", 32, B36),
            ("plat-", 36, B62),
            ("ork_", 40, HEX),
            ("vlt.", 24, B64),
            ("sbx_k1_", 30, B62),
            ("kpz_", 32, B36),
            ("tnt-api-", 30, B62),
            ("", 32, B62), // no prefix at all (AWS secret keys add '/' and '+', below)
            ("", 40, B64),
        ];
        let contexts = [
            "export TOKEN_X={s}",
            "set it to {s} and restart",
            "{\"value\": \"{s}\"}",
            "the key is `{s}`",
            "المفتاح هو {s} خليه سر",
            "curl -H 'X-Key: {s}' https://api.example.com/v1/items",
            "Using {s} for the deploy step.",
            "- {s}",
            "secret={s};",
            "(old one: {s})",
            "line 3: {s} at the end",
            "ok so {s}, done",
            "auth {s}",
            "أنا حطيت {s} في الإعدادات",
            "{s}",
            "value: {s}.",
            "\t{s}\n",
        ];
        let mut seed = 42u64;
        let mut cases = 0;
        for (prefix, n, alphabet) in formats {
            for k in 0..17 {
                let mut secret = format!("{prefix}{}", body(&mut seed, n, alphabet));
                if prefix == "SG." {
                    secret = format!("{secret}.{}", body(&mut seed, 43, B64));
                }
                let text = contexts[k % contexts.len()].replace("{s}", &secret);
                let out = redact(&text);
                // The opaque body must be gone (a short provider prefix may stay readable).
                let tail = &secret[secret.len() - 12..];
                assert!(!out.contains(tail), "leaked {prefix}…: {text:?} -> {out:?}");
                cases += 1;
            }
        }
        assert!(cases >= 500, "{cases} cases");
        // An AWS-style secret access key: base64 with '/' and '+'.
        let aws = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYzExAmPlEkEy+4Q";
        assert!(!redact(&format!("aws_secret = {aws}")).contains("bPxRfiCY"));
        assert!(!redact(&format!("the other one was {aws} I think")).contains("bPxRfiCY"));
    }

    #[test]
    fn identifiers_pass_through_untouched() {
        for t in [
            "commit 6dea044 and 3276ff0a1c9e8b7d6f5a4b3c2d1e0f9a8b7c6d5e",
            "session 2b4caed5-1aa3-447f-b297-b4a89e2cadc2 started",
            "see https://docs.google.com/document/d/1AbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCd/edit",
            "https://github.com/abdvlrqhman/compacks/releases/tag/v0.5.0",
            "/srv/devdash/worktrees/compacks/81ce9e11/src/redact.rs",
            "version 0.5.0, node v22.11.0, 1.2.3-beta.4",
            "sha256 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            "fn test_redacts_known_shapes_and_keeps_harmless_values2()",
            "class AbstractSingletonProxyFactoryBean extends Base",
            "self.someVeryLongAttributeNameHere = config.anotherLongSettingName",
            "branch dd/81ce9e11-structural, image ghcr.io/acme/app:2024-12-20",
            "export ANTHROPIC_API_KEY first, then the token expired message went away",
            "max_tokens=200000 and tokenizer: porter",
            "decision-90928bf9 replaced decision-dff16375",
            "A generic high-entropy token detector: long tokens mixing case",
            "Google Cloud Console → Google Auth Platform → Audience → Publish app",
            "memory/ig-token-cannot-delete.md written",
            "cat /tmp/claude-1001/-srv-devdash-worktrees-compacks-81ce9e11/2b4caed5-1aa3-447f-b297-b4a89e2cadc2/tasks/b5yfrf65f.output",
            "ffmpeg -i out/stills/ep10_scene_04_frame_0142_preview.png -vf scale=640:-1",
            "CH=/srv/devdash/shared/ms-playwright/chromium_headless_shell-1208/chrome-headless-shell-linux64",
            "id 4f862c4c-07b5-4c1d-9a2e-3f1b7c6d5e4a · /srv/devdash/worktrees/icetv/3465a46f",
            "the folder .claude-session-export/703889c8-07b5-4c1d-9a2e-3f1b7c6d5e4a/ (subagents)",
        ] {
            assert_eq!(redact(t), t, "changed an identifier");
        }
    }

    #[test]
    fn named_secrets_of_any_shape() {
        let airtable = format!("pat{}.{}", "Ab3dE5gH7jK9mN", "0123456789abcdef".repeat(4));
        for (t, gone) in [
            (format!("use {airtable} for the base"), "0123456789abcdef0123"),
            ("key: /aB9xQ2kLmN7pR4sT1uVw+YzXc8dE=".to_string(), "aB9xQ2kLmN7pR4"),
            ("المفتاح: XkPqRtZwLmNbVcHj".to_string(), "XkPqRtZwLmNb"),
            ("التوكن هو QwErTyUiOpAsDf".to_string(), "QwErTyUiOpAs"),
            ("كلمة السر: hUnTeRpAsSwOrD".to_string(), "hUnTeRpAsS"),
        ] {
            assert!(!redact(&t).contains(gone), "leaked: {t} -> {}", redact(&t));
        }
        for t in ["key: ~/.ssh/id_ed25519 is the one", "the token Platform is fine", "api key ANTHROPIC_API_KEY"] {
            assert_eq!(redact(t), t);
        }
    }

    #[test]
    fn named_secrets_urls_and_shape_families() {
        let letters40 = "qwertyuiopasdfghjklzxcvbnmqwertyuiopasdf";
        let hex40 = "0123456789abcdef0123456789abcdef01234567";
        let uuid = "4f862c4c-07b5-4c1d-9a2e-3f1b7c6d5e4a";
        for (t, gone) in [
            (format!("مفتاح النشر: {letters40}"), "qwertyuiopasdfgh"),
            (format!("المفتاح السري {hex40}"), "0123456789abcdef0123"),
            (format!("كلمة المرور الجديدة: {letters40}"), "qwertyuiopasdfgh"),
            (format!("رمز الوصول هو {hex40}"), "0123456789abcdef0123"),
            (format!("التوكن بتاعنا {letters40}"), "qwertyuiopasdfgh"),
            (format!("the deploy token for staging is {letters40}"), "qwertyuiopasdfgh"),
            (
                "https://bucket.s3.amazonaws.com/f.zip?X-Amz-Credential=AKIDEXAMPLE%2F2026&X-Amz-Signature=fe5f80f77d5fa3beca038a248ff027d0".to_string(),
                "fe5f80f77d5fa3bec",
            ),
            ("https://cdn.example.com/v.mp4?sig=Ab3dE5gH7jK9mN1pQ3&utm_source=x&page=2".to_string(), "Ab3dE5gH7jK9mN1p"),
            ("https://api.example.com/hook?auth=Zx9Yw8Vu7Ts6Rq5Po4".to_string(), "Zx9Yw8Vu7Ts6Rq5P"),
            ("https://ghp9Kd8sLm2nQ4rT6vX1zA3bC5eG7@github.com/org/repo.git".to_string(), "ghp9Kd8sLm2nQ4rT"),
            (format!("export DATABRICKS_TOKEN=dapi{}-2", "0123456789abcdef".repeat(2)), "0123456789abcdef0123"),
            (format!("LD key: sdk-{uuid}"), "07b5-4c1d"),
            ("use keyAb3dE5gH7jK9mN for the base".to_string(), "Ab3dE5gH7jK9"),
            ("license ABCDE-12345-FGHIJ-67890-KLMNO".to_string(), "FGHIJ-67890"),
            ("Ocp-Apim-Subscription-Key: 0123456789abcdef0123456789abcdef".to_string(), "0123456789abcdef0123"),
            ("{\"auths\":{\"ghcr.io\":{\"auth\":\"dXNlcjpnaHBfc2VjcmV0dG9rZW4xMjM=\"}}}".to_string(), "dXNlcjpnaHBfc2Vj"),
            ("seed phrase: abandon ability able about above absent absorb abstract absurd abuse access accident".to_string(), "absurd abuse"),
        ] {
            assert!(!redact(&t).contains(gone), "leaked: {t} -> {}", redact(&t));
        }
        // The URL skeleton and its harmless parameters stay.
        let u = redact("https://cdn.example.com/v.mp4?sig=Ab3dE5gH7jK9mN1pQ3&utm_source=x&page=2");
        assert!(u.starts_with("https://cdn.example.com/v.mp4?sig=") && u.ends_with("&utm_source=x&page=2"), "{u}");
        // Public by design: untouched.
        for t in [
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKbYq3eX0rT9sP2wL7mN4vB8cD1fG6hJ5kQ0uZ9aR3xY dev@laptop",
            "pk_live_51HxQ2bR7kLmN0pQrStUvWxYz",
            "\"integrity\": \"sha512-Zq3+Xk9vB2mN8pR4tW7yA1cE5gH0jL6oS3uV9xZ2bD4fG7hK1mP5qT8wY0aC3eF6==\"",
            "the commit 3276ff0a1c9e8b7d6f5a4b3c2d1e0f9a8b7c6d5e and run 4f862c4c-07b5-4c1d-9a2e-3f1b7c6d5e4a",
            "the key insight: keep it simple; the token expired yesterday",
            "مفتاح الحل هو الصبر",
            "Your key works, but Gemini-API isn't switched on for its project",
            "curl --noproxy '*' -s -m 30 with the key from .env",
            "Arabic triggers (مفتاح/توكن/كلمة السر) unrecognized",
        ] {
            assert_eq!(redact(t), t);
        }
    }

    #[test]
    fn passwords_people_type_and_credential_urls() {
        // In two pieces: whole, GitHub's push protection takes this invented URL for a real one.
        let slack = format!("post to https://hooks.slack.com/{}/T01ABCDEF/B02GHIJKL/aBcDeFgHiJkLmNoPqRsTuVwX ok", "services");
        for (t, gone) in [
            ("redis://:hunter2pw@db:6379/0", "hunter2"),
            ("postgres://app:p@ssw0rdXY@db/x", "ssw0rd"),
            (slack.as_str(), "aBcDeFg"),
            ("https://discord.com/api/webhooks/123456789012345678/aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789", "aBcDeFg"),
            ("https://api.telegram.org/bot123456789:AAEaBcDeFgHiJkLmNoPqRsTuVwXyZ012345/sendMessage", "AAEaBc"),
            ("-----BEGIN PGP PRIVATE KEY BLOCK-----\nlQOYBGabc\n-----END PGP PRIVATE KEY BLOCK-----", "lQOYB"),
            ("the password is hunter2", "hunter2"),
            ("password hunter2 for the admin", "hunter2"),
            ("password: \"correct horse battery\"", "battery"),
            ("{\"password\": \"pa$$, end\"}", "end"),
            (r#"curl -d "{\"password\":\"hunter2\"}""#, "hunter2"),
            ("curl -u admin:s3cretpw https://x.io", "s3cret"),
            ("mysql --password hunter2x -u root", "hunter2x"),
            ("sshpass -p Tr0ub4dor ssh host", "Tr0ub"),
            ("mysql -u root -pS3cretPw1 db", "S3cret"),
            ("Cookie: sessionid=abcdef1234567890", "abcdef12"),
            ("الباسورد هو Ab12cd", "Ab12cd"),
        ] {
            assert!(!redact(t).contains(gone), "leaked: {t} -> {}", redact(t));
        }
        for t in [
            "pass the --token option and the --password flag",
            "mysql --port 3306 -u root -p",
            "curl -u $USER:$PASS https://x.io",
            "the password is wrong, reset it",
            "http://localhost:3000/path and http://db:5432",
            "the cookie: we need a banner for it",
            "https://discord.com/api/webhooks docs",
        ] {
            assert_eq!(redact(t), t);
        }
    }

    /// Written after the rules above were final, run once: other seed, contexts and invented providers.
    #[test]
    fn secret_suite_holdout() {
        const B62: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        const B64: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        const HEX: &str = "0123456789abcdef";
        let formats: [(&str, usize, &str); 12] = [
            ("lnr_api_", 40, B62),
            ("wbk-", 32, B62),
            ("cfx.", 48, B64),
            ("ssk_test_", 26, B62),
            ("dpl-key-", 30, HEX),
            ("ogn_", 44, B64),
            ("trv.live.", 28, B62),
            ("hzn_", 36, B62),
            ("PKT-", 30, B62),
            ("mxr_v2_", 40, HEX),
            ("", 48, B64),
            ("", 36, B62),
        ];
        let contexts = ["token: {s}", "I rotated it, new one is {s}", "<key>{s}</key>", "الكي الجديد {s}", "env: KEY='{s}' ok", "[{s}]"];
        let mut seed = 2026u64;
        for (prefix, n, alphabet) in formats {
            for k in 0..20 {
                let secret = format!("{prefix}{}", body(&mut seed, n, alphabet));
                let text = contexts[k % contexts.len()].replace("{s}", &secret);
                let out = redact(&text);
                assert!(!out.contains(&secret[secret.len() - 12..]), "leaked {prefix}…: {text:?} -> {out:?}");
            }
        }
    }
}
