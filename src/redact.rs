//! Secrets out of everything Compacks stores or injects. Patterns, no model: keys and tokens with a
//! known shape, private key blocks, JWTs, passwords in URLs, and assignments to secret-looking names.
use regex_lite::{Captures, Regex};
use std::sync::LazyLock;

const R: &str = "[redacted]";

static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(-----END [A-Z ]*PRIVATE KEY-----|$)").unwrap());
static JWT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\beyJ[\w-]{8,}\.eyJ[\w-]{8,}\.[\w-]{8,}").unwrap());
static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b(sk-ant-[\w-]{10,}|sk-(?:proj-)?[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}|glpat-[\w-]{20,}|",
        r"xox[abposr]-[\w-]{10,}|AIza[\w-]{30,}|ya29\.[\w-]{20,}|npm_[A-Za-z0-9]{36}|tskey-[\w-]{20,}|hf_[A-Za-z0-9]{30,}|",
        r"sk_(?:live|test)_[A-Za-z0-9]{20,}|rk_(?:live|test)_[A-Za-z0-9]{20,}|(?:AKIA|ASIA)[A-Z0-9]{16})\b"
    ))
    .unwrap()
});
static URL_PASSWORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b([a-z][a-z0-9+.-]*://[^\s:/@]+):[^\s@/]+@").unwrap());
static ASSIGNED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b([A-Za-z0-9_.-]*?(secret|passw(?:or)?d|pwd|token|api[_-]?key|access[_-]?key|private[_-]?key|credential|session[_-]?key)[A-Za-z0-9_.-]*)(["']?\s*[:=]\s*["']?)([^\s"',;)]{4,})"#).unwrap()
});
static BEARER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]{16,}").unwrap());

/// A provider prefix and an opaque body, whatever the provider: `pypi-…`, `SG.….…`, `dop_v1_…`, `npm_…`, `hf_…`.
static PREFIXED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Za-z][A-Za-z0-9]{1,23}(?:[_.-][A-Za-z0-9]{1,10}){0,2}[_.-][A-Za-z0-9_.-]{16,}").unwrap());
/// A long opaque token with no prefix at all.
static OPAQUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_+/=-]{24,}").unwrap());
/// A run of text with no space in it: paths, file names and ids are judged whole, not by the piece a pattern matched.
static RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[^\s"'`<>()\[\]{},;|]+"#).unwrap());
static UUID_ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}").unwrap());
/// A value right after a word that says what it is: "api key: …", "the token is …", "المفتاح …".
static CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)((?:^|[\s\x22'`(])(?:api[ _-]?keys?|keys?|secret|tokens?|passwords?|passwd|credentials?|auth(?:orization)?|bearer|access[ _-]?keys?|private[ _-]?keys?)",
        r"|مفتاح|المفتاح|توكن|التوكن|كلمة سر|كلمة السر|كلمه سر|كلمه السر|باسورد|الباسورد)",
        // the word stands alone (not "ig-token-x.md", not "token_count"): a space, ':' or '=' follows it
        r"(\s*(?:is|was|=|:|->|→|هو|هي)\s*[\x22'`]?|\s+[\x22'`]?)([^\s\x22'`,;)]{8,})"
    ))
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
    let t = PRIVATE_KEY.replace_all(text, "[redacted private key]");
    let t = JWT.replace_all(&t, R);
    let t = TOKENS.replace_all(&t, R);
    let t = URL_PASSWORD.replace_all(&t, |c: &Captures| format!("{}:{R}@", &c[1]));
    // A password's value always goes; a token's or key's only when it looks random, so "max_tokens=200000" stays.
    let t = ASSIGNED.replace_all(&t, |c: &Captures| {
        let (what, value) = (c[2].to_lowercase(), &c[4]);
        let random =
            (value.len() >= 12 && value.chars().any(|ch| ch.is_ascii_digit()) && value.chars().any(|ch| ch.is_ascii_alphabetic())) || value.len() >= 20;
        if what.contains("secret") || what.contains("pass") || what.contains("pwd") || random { format!("{}{}{R}", &c[1], &c[3]) } else { c[0].to_string() }
    });
    let t = BEARER.replace_all(&t, |c: &Captures| format!("{} {R}", &c[1]));
    // A value named as a secret goes whatever its shape, unless it is a plain word ("the token expired").
    let t = CONTEXT.replace_all(&t, |c: &Captures| {
        let v = c[3].trim_end_matches(['.', ':', '!', '?']);
        // A word is lowercase, Capitalized or CAPS ("detector:", "Platform", "well-known"); letters in random case are a
        // secret even with no digit in them.
        let letters: Vec<char> = v.chars().filter(|ch| ch.is_alphabetic()).collect();
        let flips = letters.windows(2).filter(|w| w[0].is_uppercase() != w[1].is_uppercase()).count();
        let word = v.chars().all(|ch| ch.is_alphabetic() || ch == '-') && !v.starts_with('-') && flips <= 1;
        let env_name = v.contains('_') && v.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'); // ANTHROPIC_API_KEY
        // A path keeps its value ("key: ~/.ssh/id_ed25519"); base64 that happens to hold a '/' does not.
        let path = v.contains('/') && v.split('/').any(|p| p.len() >= 2 && p.chars().all(|ch| ch.is_ascii_lowercase() || "-_.~".contains(ch)));
        if word || env_name || v.starts_with("[redacted") || v.contains("://") || path { c[0].to_string() } else { format!("{}{}{R}", &c[1], &c[2]) }
    });
    generic(&t)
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
