//! Self-update from the GitHub releases of this repository.
//!
//! `compacks update` checks the latest release, downloads the archive for this platform, checks its
//! SHA-256 against the release's checksum file, and swaps the binary in place (the old one is kept as
//! `compacks.old` until the next update). Hooks call [`maybe_background`] at session start: at most once
//! a day it starts a detached `compacks update --quiet`, so updating never slows an agent down.
//! Off with `COMPACKS_NO_UPDATE=1`. Installs owned by a package manager (cargo) are left to it.
//! Uses the `curl` and `tar` that ship with macOS, Linux and Windows 10+; no TLS code in the binary.
use crate::store;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

pub const REPO: &str = "abdvlrqhman/compacks";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DAY: Duration = Duration::from_secs(24 * 3600);

/// The release asset name for the platform this binary was built for.
pub fn target() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-musl",
        ("linux", "aarch64") => "aarch64-unknown-linux-musl",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("windows", "aarch64") => "aarch64-pc-windows-msvc",
        _ => return None,
    })
}

/// "v1.2.3" → (1, 2, 3); anything unparsable counts as 0.
pub fn parse(v: &str) -> (u64, u64, u64) {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-', '+']).map(|p| p.parse().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl");
    // No token: the repository is public, and one on a command line shows in every user's process list.
    cmd.args(["-fsSL", "--max-time", "60", "-H", "User-Agent: compacks-updater"]);
    let o = cmd.args(args).stderr(Stdio::null()).output().map_err(|e| format!("curl not available: {e}"))?;
    if o.status.success() { Ok(o.stdout) } else { Err(format!("download failed: {}", args.last().unwrap_or(&""))) }
}

fn release() -> Result<serde_json::Value, String> {
    let body = curl(&[&format!("https://api.github.com/repos/{REPO}/releases/latest")])
        .map_err(|_| format!("no release reachable at github.com/{REPO}/releases (offline, or GitHub's hourly limit reached)"))?;
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}

/// The latest release tag, e.g. "v0.2.0".
pub fn latest() -> Result<String, String> {
    release()?["tag_name"].as_str().map(String::from).ok_or_else(|| "no release found".into())
}

/// A release asset's bytes, through the API.
fn asset_bytes(rel: &serde_json::Value, name: &str) -> Result<Vec<u8>, String> {
    let url = rel["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str() == Some(name))
        .and_then(|a| a["url"].as_str())
        .ok_or_else(|| format!("the release has no {name}"))?;
    curl(&["-H", "Accept: application/octet-stream", url])
}

/// Why this binary should not replace itself, if it shouldn't.
fn managed(exe: &Path) -> Option<&'static str> {
    let p = exe.to_string_lossy();
    if p.contains("/.cargo/bin/") || p.contains("\\.cargo\\bin\\") {
        Some("installed with cargo: run `cargo install --git https://github.com/abdvlrqhman/compacks --force`")
    } else if p.contains("/target/debug/") || p.contains("/target/release/") {
        Some("a development build: update it with git pull && cargo build --release")
    } else if !writable(exe) {
        Some("installed where this user can't write: update it the way it was installed")
    } else {
        None
    }
}

/// Its folder takes new files (an install in /opt or /usr belongs to whoever put it there).
fn writable(exe: &Path) -> bool {
    let probe = exe.with_extension(format!("probe-{}", std::process::id()));
    let ok = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

pub enum Outcome {
    UpToDate(String),
    Updated { from: String, to: String },
}

pub fn update() -> Result<Outcome, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(why) = managed(&exe) {
        return Err(why.into());
    }
    let rel = release()?;
    let tag = rel["tag_name"].as_str().unwrap_or("").to_string();
    if parse(&tag) <= parse(VERSION) {
        return Ok(Outcome::UpToDate(VERSION.into()));
    }
    let t = target().ok_or("no prebuilt binary for this platform")?;
    let ext = if cfg!(windows) { "zip" } else { "tar.gz" };
    let asset = format!("compacks-{t}.{ext}");
    // A release is published first and its binaries upload over the next few minutes.
    if !rel["assets"].as_array().into_iter().flatten().any(|a| a["name"].as_str() == Some(&asset)) {
        return Err(format!("{tag} is still being published ({asset} isn't uploaded yet): try again in a few minutes"));
    }
    let dir = store::root().join("update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let archive = dir.join(&asset);
    std::fs::write(&archive, asset_bytes(&rel, &asset)?).map_err(|e| e.to_string())?;
    // The release publishes "<sha256>  <file>" next to every archive.
    let sums = asset_bytes(&rel, &format!("{asset}.sha256")).or_else(|_| asset_bytes(&rel, &format!("compacks-{t}.sha256")))?;
    let sum = String::from_utf8_lossy(&sums).split_whitespace().next().unwrap_or("").to_lowercase();
    let got = sha256_file(&archive)?;
    if sum.len() != 64 || sum != got {
        return Err(format!("checksum mismatch for {asset}: refusing to install"));
    }
    let out = dir.join("new");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let ok = Command::new("tar").arg("-xf").arg(&archive).arg("-C").arg(&out).status().map_err(|e| e.to_string())?.success();
    let name = if cfg!(windows) { "compacks.exe" } else { "compacks" };
    let fresh = find(&out, name).filter(|_| ok).ok_or("the archive has no compacks binary")?;
    swap(&exe, &fresh)?;
    Ok(Outcome::Updated { from: VERSION.into(), to: tag.trim_start_matches('v').into() })
}

fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    None
}

/// Replace the running binary: move it aside, move the new one in (both renames on the same disk).
fn swap(exe: &Path, fresh: &Path) -> Result<(), String> {
    let staged = exe.with_extension("new");
    std::fs::copy(fresh, &staged).map_err(|e| format!("cannot write next to {}: {e}", exe.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    let mut old = exe.with_extension("old");
    // A previous old binary may still be running (Windows keeps it locked): then park this one under another name.
    if std::fs::remove_file(&old).is_err() && old.exists() {
        old = exe.with_extension(format!("old-{}", std::process::id()));
    }
    // Where the system allows it the new binary replaces the old name in one step: a hook starting right now always
    // finds one of the two.
    if cfg!(unix) {
        let _ = std::fs::hard_link(exe, &old);
        return std::fs::rename(&staged, exe).map_err(|e| e.to_string());
    }
    std::fs::rename(exe, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&staged, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(e.to_string());
    }
    Ok(())
}

fn sha256_file(p: &Path) -> Result<String, String> {
    let tools: [(&str, &[&str]); 3] = [("sha256sum", &[]), ("shasum", &["-a", "256"]), ("certutil", &["-hashfile"])];
    for (tool, pre) in tools {
        let mut c = Command::new(tool);
        c.args(pre).arg(p);
        if tool == "certutil" {
            c.arg("SHA256");
        }
        if let Ok(o) = c.stderr(Stdio::null()).output() {
            if o.status.success() {
                let text = String::from_utf8_lossy(&o.stdout);
                if let Some(h) = text.split_whitespace().find(|w| w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit())) {
                    return Ok(h.to_lowercase());
                }
            }
        }
    }
    Err("no sha256 tool found (sha256sum, shasum or certutil)".into())
}

/// At most once a day, start a detached `compacks update --quiet`. Never blocks, never fails loudly.
pub fn maybe_background() {
    if std::env::var("COMPACKS_NO_UPDATE").is_ok_and(|v| v == "1") {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    if managed(&exe).is_some() {
        return;
    }
    let stamp = store::root().join("update").join("checked");
    let fresh = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age < DAY);
    if fresh {
        return;
    }
    let _ = std::fs::create_dir_all(stamp.parent().unwrap());
    let _ = std::fs::write(&stamp, VERSION);
    let _ = Command::new(exe).args(["update", "--quiet"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// After a failed background update, check again in about an hour instead of tomorrow.
pub fn retry_soon() {
    let stamp = store::root().join("update").join("checked");
    if let Ok(f) = std::fs::File::options().write(true).open(&stamp) {
        let _ = f.set_modified(SystemTime::now() - DAY + std::time::Duration::from_secs(3600));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_compare_numerically() {
        use super::parse;
        assert!(parse("v0.10.0") > parse("0.9.9"));
        assert!(parse("v1.0.0") > parse("0.99.99"));
        assert_eq!(parse("v0.1.0"), parse("0.1.0"));
        assert!(super::target().is_some());
    }
}
