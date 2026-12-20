//! Put `~/.compacks/bin` on the user's PATH, once: installers, `compacks init` and every update call this, so an
//! install that never got it (an older installer, the plugin launcher's download) fixes itself.
//! Windows: HKCU\Environment\Path, keeping its REG_EXPAND_SZ type (so %USERPROFILE% entries keep working), then a
//! WM_SETTINGCHANGE broadcast so new terminals see it. macOS/Linux: one line in the shell's startup file.
use std::path::{Path, PathBuf};

/// Our own install folder: the only one this ever adds.
pub fn our_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    (dir == crate::store::home_dir().join(".compacks").join("bin")).then_some(dir)
}

/// `current` with `dir` prepended, or None when it's already there. Entries are compared case-insensitively on
/// Windows, ignoring trailing slashes, and with %USERPROFILE% / $HOME expanded; existing entries are kept as written.
pub fn merge(current: &str, dir: &str, sep: char, home: &str, windows: bool) -> Option<String> {
    let norm = |p: &str| {
        let p = p.trim().replace("%USERPROFILE%", home).replace("%userprofile%", home).replace("$HOME", home);
        let p = p.trim_end_matches(['/', '\\']).to_string();
        if windows { p.replace('/', "\\").to_lowercase() } else { p }
    };
    let want = norm(dir);
    if current.split(sep).any(|e| norm(e) == want) {
        return None;
    }
    Some(if current.trim().is_empty() { dir.to_string() } else { format!("{dir}{sep}{current}") })
}

/// Ensure our folder is on PATH for new terminals. Returns a one-line note when it changed something.
pub fn ensure() -> Option<String> {
    let dir = our_dir()?;
    let d = dir.to_string_lossy().into_owned();
    let home = crate::store::home_dir().to_string_lossy().into_owned();
    if cfg!(windows) { windows(&d, &home) } else { unix(&dir, &home) }
}

fn windows(dir: &str, home: &str) -> Option<String> {
    let out = std::process::Command::new("reg").args(["query", r"HKCU\Environment", "/v", "Path"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    // "    Path    REG_EXPAND_SZ    C:\a;C:\b"
    let current =
        text.lines().find_map(|l| ["REG_EXPAND_SZ", "REG_SZ"].iter().find_map(|k| l.split_once(k).map(|(_, v)| v.trim().to_string()))).unwrap_or_default();
    let next = merge(&current, dir, ';', home, true)?;
    // Written as REG_EXPAND_SZ (a plain REG_SZ value is upgraded): %VAR% entries must stay expandable.
    let ok = std::process::Command::new("reg")
        .args(["add", r"HKCU\Environment", "/v", "Path", "/t", "REG_EXPAND_SZ", "/d", &next, "/f"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return None;
    }
    broadcast();
    Some(format!("added {dir} to your PATH (open a new terminal)"))
}

#[cfg(windows)]
fn broadcast() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageTimeoutW(hwnd: isize, msg: u32, wparam: usize, lparam: *const u16, flags: u32, timeout: u32, result: *mut usize) -> isize;
    }
    let env: Vec<u16> = "Environment\0".encode_utf16().collect();
    let mut r = 0usize;
    // HWND_BROADCAST, WM_SETTINGCHANGE, SMTO_ABORTIFHUNG: tell Explorer (and new terminals) the environment changed.
    // SAFETY: valid null-terminated UTF-16 string and out pointer for the duration of the call.
    unsafe { SendMessageTimeoutW(0xffff, 0x001A, 0, env.as_ptr(), 0x0002, 2000, &mut r) };
}

#[cfg(not(windows))]
fn broadcast() {}

fn unix(dir: &Path, home: &str) -> Option<String> {
    let d = dir.to_string_lossy();
    let on_path = std::env::var("PATH").ok().is_some_and(|p| merge(&p, &d, ':', home, false).is_none());
    let shell = std::env::var("SHELL").unwrap_or_default();
    let (rc, line) = if shell.ends_with("/zsh") {
        (PathBuf::from(home).join(".zshrc"), format!("export PATH=\"{d}:$PATH\""))
    } else if shell.ends_with("/fish") {
        (PathBuf::from(home).join(".config/fish/conf.d/compacks.fish"), format!("fish_add_path {d}"))
    } else if shell.ends_with("/bash") {
        (PathBuf::from(home).join(".bashrc"), format!("export PATH=\"{d}:$PATH\""))
    } else {
        (PathBuf::from(home).join(".profile"), format!("export PATH=\"{d}:$PATH\""))
    };
    let current = std::fs::read_to_string(&rc).unwrap_or_default();
    if on_path || current.contains(d.as_ref()) {
        return None;
    }
    std::fs::create_dir_all(rc.parent()?).ok()?;
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&rc).ok()?;
    writeln!(f, "\n# compacks\n{line}").ok()?;
    Some(format!("added {d} to your PATH in {} (open a new terminal)", rc.display()))
}

#[cfg(test)]
mod tests {
    use super::merge;
    #[test]
    fn path_merge_is_idempotent_and_keeps_entries() {
        let cur = r"%USERPROFILE%\AppData\Local\Microsoft\WindowsApps;C:\Tools";
        let next = merge(cur, r"C:\Users\abdvl\.compacks\bin", ';', r"C:\Users\abdvl", true).unwrap();
        assert_eq!(next, r"C:\Users\abdvl\.compacks\bin;%USERPROFILE%\AppData\Local\Microsoft\WindowsApps;C:\Tools", "kept as written");
        assert_eq!(merge(&next, r"C:\Users\abdvl\.compacks\bin", ';', r"C:\Users\abdvl", true), None, "no duplicate");
        assert_eq!(
            merge(r"c:\users\ABDVL\.compacks\bin\;C:\x", r"C:\Users\abdvl\.compacks\bin", ';', r"C:\Users\abdvl", true),
            None,
            "case and trailing slash"
        );
        assert_eq!(merge(r"%USERPROFILE%\.compacks\bin", r"C:\Users\abdvl\.compacks\bin", ';', r"C:\Users\abdvl", true), None, "%VAR% form");
        assert_eq!(merge("", "/home/a/.compacks/bin", ':', "/home/a", false).as_deref(), Some("/home/a/.compacks/bin"));
        assert_eq!(merge("$HOME/.compacks/bin:/usr/bin", "/home/a/.compacks/bin", ':', "/home/a", false), None);
    }
}
