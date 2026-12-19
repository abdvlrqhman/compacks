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
    BEARER.replace_all(&t, |c: &Captures| format!("{} {R}", &c[1])).into_owned()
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
}
