//! Where packs, checkpoints and pins live (`$COMPACKS_HOME`, default `~/.compacks`), and how a session's
//! transcript is found from a folder. Plain JSON files: readable, diffable, no database.
use crate::model::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A variable that is set to something: an empty one would put everything in the current folder.
fn env_path(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home_dir() -> PathBuf {
    env_path("HOME").or_else(|| env_path("USERPROFILE")).unwrap_or_else(std::env::temp_dir)
}

pub fn root() -> PathBuf {
    env_path("COMPACKS_HOME").unwrap_or_else(|| home_dir().join(".compacks"))
}

/// A session's folder name: its id when known, else a hash of its transcript path.
pub fn session_key(pack: &Pack) -> String {
    let raw = pack.session.clone().unwrap_or_else(|| format!("t{:016x}", fnv(pack.transcript.as_deref().unwrap_or("-"))));
    let key: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    if key.is_empty() { format!("t{:016x}", fnv(&raw)) } else { key }
}

/// The project a folder belongs to: the nearest folder with `.git` (file or dir), else the folder itself.
pub fn project_root(cwd: &Path) -> PathBuf {
    let mut p = Some(cwd);
    while let Some(d) = p {
        if d.join(".git").exists() {
            // A git worktree's `.git` is a file pointing at the main checkout: use the main checkout so
            // project pins are shared across a project's worktrees.
            if let Ok(t) = fs::read_to_string(d.join(".git")) {
                if let Some(g) = t.trim().strip_prefix("gitdir: ") {
                    if let Some(main) = Path::new(g).ancestors().find(|a| a.file_name().is_some_and(|n| n == ".git")).and_then(Path::parent) {
                        return main.to_path_buf();
                    }
                }
            }
            return d.to_path_buf();
        }
        p = d.parent();
    }
    cwd.to_path_buf()
}

pub(crate) fn project_dir(cwd: &Path) -> PathBuf {
    let r = project_root(cwd);
    let name: String = r.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    root().join("projects").join(format!("{}-{:08x}", name, fnv(&r.to_string_lossy()) as u32))
}

pub(crate) fn write_atomic(path: &Path, data: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    // Its own name per write: hooks and the MCP server can save the same pack at the same moment.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let tmp = path.with_extension(format!("tmp-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let done = open_private(&tmp, false).and_then(|mut f| std::io::Write::write_all(&mut f, data.as_bytes())).and_then(|()| {
        private(&tmp);
        fs::rename(&tmp, path)
    });
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done.map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Open a file for writing that only its owner can read from its first byte on.
pub(crate) fn open_private(path: &Path, append: bool) -> std::io::Result<fs::File> {
    let mut o = fs::OpenOptions::new();
    o.create(true).append(append).write(true).truncate(!append);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

/// Compacks keeps verbatim session text: a file it writes is readable by its owner only (0600), and so is the
/// top-level folder it sits in under $COMPACKS_HOME (0700). $COMPACKS_HOME itself is left as it is.
pub(crate) fn private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        let r = root();
        if let Some(top) = path.strip_prefix(&r).ok().and_then(|rel| rel.components().next()).map(|c| r.join(c)).filter(|t| t.is_dir()) {
            let _ = fs::set_permissions(top, fs::Permissions::from_mode(0o700));
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub fn load_pack(key: &str) -> Option<Pack> {
    serde_json::from_str(&fs::read_to_string(root().join("sessions").join(key).join("pack.json")).ok()?).ok()
}

/// Checkpoints kept per session. The Stop hook saves one after most turns, so without a limit they only grow.
const CHECKPOINTS: usize = 20;

/// Save the pack; when its items changed, also keep a numbered checkpoint (for `compacks diff`).
pub fn save_pack(pack: &Pack) -> Result<PathBuf, String> {
    let dir = root().join("sessions").join(session_key(pack));
    let path = dir.join("pack.json");
    let json = serde_json::to_string_pretty(pack).map_err(|e| e.to_string())?;
    let changed = fs::read_to_string(&path).ok().and_then(|o| serde_json::from_str::<Pack>(&o).ok()).is_none_or(|old| {
        let ids = |p: &Pack| p.items.iter().map(|i| (i.id.clone(), i.status as u8, i.detail.clone())).collect::<Vec<_>>();
        ids(&old) != ids(pack) || old.narrative != pack.narrative
    });
    if changed {
        let old = checkpoints(&session_key(pack));
        let n = old.last().and_then(|p| p.file_stem()?.to_str()?.parse::<usize>().ok()).unwrap_or(0) + 1;
        write_atomic(&dir.join("checkpoints").join(format!("{n:04}.json")), &json)?;
        for p in old.iter().rev().skip(CHECKPOINTS - 1) {
            let _ = fs::remove_file(p);
        }
    }
    write_atomic(&path, &json)?;
    Ok(path)
}

pub fn checkpoints(key: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(root().join("sessions").join(key).join("checkpoints"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    v.sort();
    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Every future session in this project (and its worktrees) sees it.
    Project,
    Session,
}

pub fn add_pin(cwd: &Path, session: Option<&str>, scope: Scope, item: &Item) -> Result<PathBuf, String> {
    // A pin is stored and injected like everything else: no secrets in it.
    let mut item = item.clone();
    item.text = crate::redact::redact(&item.text);
    item.detail = item.detail.as_deref().map(crate::redact::redact);
    item.at.get_or_insert_with(now);
    let path = match (scope, session) {
        (Scope::Session, Some(s)) => root().join("sessions").join(s).join("pins.jsonl"),
        _ => project_dir(cwd).join("pins.jsonl"),
    };
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    use std::io::Write;
    let mut f = open_private(&path, true).map_err(|e| e.to_string())?;
    writeln!(f, "{}", serde_json::to_string(&item).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    private(&path);
    Ok(path)
}

/// Pins for a folder (project scope) and a session. A later pin with the same id replaces an earlier one;
/// a pin with status `superseded` retires it.
pub fn pins(cwd: &Path, session: Option<&str>) -> Vec<Item> {
    let mut files = vec![project_dir(cwd).join("pins.jsonl")];
    files.extend(session.map(session_pins));
    current(&files)
}

fn session_pins(session: &str) -> PathBuf {
    root().join("sessions").join(session).join("pins.jsonl")
}

fn current(files: &[PathBuf]) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for f in files {
        for line in fs::read_to_string(f).unwrap_or_default().lines() {
            if let Ok(it) = serde_json::from_str::<Item>(line) {
                out.retain(|o| o.id != it.id);
                out.push(it);
            }
        }
    }
    out.retain(|i| i.status != Status::Superseded);
    out
}

/// Where a current pin lives: this session's file, or else the project's.
pub(crate) fn scope_of(session: Option<&str>, id: &str) -> Scope {
    if session.is_some_and(|s| current(&[session_pins(s)]).iter().any(|p| p.id == id)) { Scope::Session } else { Scope::Project }
}

/// A file's first line, without reading the rest (Codex rollouts can be hundreds of MB).
fn first_line(p: &Path) -> String {
    use std::io::BufRead;
    let mut line = String::new();
    if let Ok(f) = fs::File::open(p) {
        let _ = std::io::BufReader::new(f).read_line(&mut line);
    }
    line
}

fn mtime(p: &Path) -> SystemTime {
    fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
}

pub(crate) fn claude_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home_dir().join(".claude"))
}

pub(crate) fn codex_dir() -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home_dir().join(".codex"))
}

pub(crate) fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && depth > 0 {
            walk(&p, out, depth - 1);
        } else if p.extension().is_some_and(|x| x == "jsonl") {
            out.push(p);
        }
    }
}

/// The newest transcript of a session started in `cwd`, across the harnesses Compacks can read.
pub fn find_transcript(cwd: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = vec![];
    // Claude Code: ~/.claude/projects/<cwd with every non-alphanumeric char as '-'>/<session>.jsonl
    let enc: String = cwd.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let here = claude_dir().join("projects").join(enc);
    // Two sessions can be open in one folder: inside Claude Code, the one asking says which it is.
    if let Some(own) = std::env::var_os("CLAUDE_CODE_SESSION_ID").map(|id| here.join(id).with_extension("jsonl")).filter(|p| p.is_file()) {
        return Some(own);
    }
    walk(&here, &mut found, 0);
    // Codex: ~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl, matched on the cwd in its first line.
    let mut codex = vec![];
    walk(&codex_dir().join("sessions"), &mut codex, 3);
    codex.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    // As JSON writes it (a Windows path has its backslashes doubled).
    let want = format!("\"cwd\":{}", serde_json::json!(cwd.to_string_lossy()));
    for p in codex.into_iter().take(40) {
        if first_line(&p).contains(&want) {
            found.push(p);
            break;
        }
    }
    // DevDash: its own Claude-shaped transcripts for ACP harnesses.
    if let Ok(id) = std::env::var("DEVDASH_SESSION_ID") {
        let p = home_dir().join(".local/share/devdash/sessions").join(format!("{id}.jsonl"));
        if p.exists() {
            found.push(p);
        }
    }
    found.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    // A session `distill` ran (`claude -p` in this folder) is Compacks talking to a model, not the user's.
    if let Some(p) = found.into_iter().find(|p| !mentions_text(p, crate::distill::PROMPT_START)) {
        return Some(p);
    }
    opencode_export(cwd)
}

/// OpenCode keeps sessions in its own database: export the newest one of this folder through its CLI
/// (cached in ~/.compacks/cache, secrets out; only tried when no other transcript is found).
fn opencode_export(cwd: &Path) -> Option<PathBuf> {
    let run = |args: &[&str]| std::process::Command::new("opencode").args(args).current_dir(cwd).output().ok().filter(|o| o.status.success()).map(|o| o.stdout);
    let list: serde_json::Value = serde_json::from_slice(&run(&["session", "list", "--format", "json", "-n", "1"])?).ok()?;
    let id = list.as_array()?.first()?.get("id")?.as_str()?.to_string();
    let data = run(&["session", "export", &id])?;
    let path = root().join("cache").join(format!("opencode-{id}.json"));
    let mut export: serde_json::Value = serde_json::from_slice(&data).ok()?;
    redact_strings(&mut export);
    write_atomic(&path, &export.to_string()).ok()?;
    // Old exports are only copies: OpenCode still has the session.
    let old = SystemTime::now() - std::time::Duration::from_secs(7 * 24 * 3600);
    for e in fs::read_dir(root().join("cache")).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("opencode-") && mtime(&e.path()) < old {
            let _ = fs::remove_file(e.path());
        }
    }
    Some(path)
}

/// Every string in a JSON document redacted on its own, so the document stays valid.
fn redact_strings(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::String(s) => *s = crate::redact::redact(s),
        serde_json::Value::Array(a) => a.iter_mut().for_each(redact_strings),
        serde_json::Value::Object(o) => o.values_mut().for_each(redact_strings),
        _ => {}
    }
}

/// The start of a file holds `text`.
fn mentions_text(p: &Path, text: &str) -> bool {
    use std::io::Read;
    let mut head = vec![];
    let _ = fs::File::open(p).map(|f| f.take(64 * 1024).read_to_end(&mut head));
    String::from_utf8_lossy(&head).contains(text)
}

/// Retire a pin: by its id, or by its exact text. A copy marked superseded goes into the same file,
/// so the history stays and `pins()` stops returning it.
pub fn retire(cwd: &Path, session: Option<&str>, which: &str) -> Result<Item, String> {
    retire_with(cwd, session, which, "").map(|(it, _)| it)
}

/// `retire`, noting why on the retired copy (`replaced by: …`); also says which file (scope) it was in.
pub fn retire_with(cwd: &Path, session: Option<&str>, which: &str, why: &str) -> Result<(Item, Scope), String> {
    let which = which.trim();
    let mut old = pins(cwd, session)
        .into_iter()
        .find(|p| p.id == which || one_line(&p.text).eq_ignore_ascii_case(&one_line(which)))
        .ok_or_else(|| format!("no pin matches `{which}`"))?;
    old.status = Status::Superseded;
    if !why.is_empty() {
        old.detail = Some(why.to_string());
    }
    old.at = Some(now());
    let scope = scope_of(session, &old.id);
    add_pin(cwd, session, scope, &old)?;
    Ok((old, scope))
}

/// Every line of this project's pins file, oldest first: current pins and the ones replaced since.
pub fn pin_history(cwd: &Path) -> Vec<Item> {
    fs::read_to_string(project_dir(cwd).join("pins.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Where this project's sessions ran: the folder, its main checkout, its current git worktrees, and any extra
/// prefixes in `COMPACKS_PROJECT_DIRS` (path list; e.g. an orchestrator's worktree root, so sessions from worktrees
/// removed since are found too). A session belongs to the project when its recorded cwd is under one of them.
fn checkouts(cwd: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![cwd.to_path_buf(), project_root(cwd)];
    if let Ok(o) = std::process::Command::new("git").args(["worktree", "list", "--porcelain"]).current_dir(cwd).output() {
        dirs.extend(String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.strip_prefix("worktree ")).map(PathBuf::from));
    }
    if let Some(extra) = std::env::var_os("COMPACKS_PROJECT_DIRS") {
        dirs.extend(std::env::split_paths(&extra).filter(|p| !p.as_os_str().is_empty()));
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

/// `cwd` is `dir` or inside it (by path components, so it holds for Windows paths too).
fn under(cwd: &str, dir: &Path) -> bool {
    Path::new(cwd).starts_with(dir)
}

/// The first `cwd` recorded in a transcript's opening lines (Claude Code, DevDash, Codex all record one).
fn recorded_cwd(p: &Path) -> Option<String> {
    use std::io::BufRead;
    let f = fs::File::open(p).ok()?;
    std::io::BufReader::new(f).lines().map_while(Result::ok).take(30).find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(&l).ok()?;
        v.get("cwd").or_else(|| v["payload"].get("cwd")).and_then(|c| c.as_str()).map(String::from)
    })
}

/// The file names one of `dirs` as a whole path (followed by a separator, quote or end) in its first `bytes`.
fn mentions(p: &Path, dirs: &[PathBuf], bytes: usize) -> bool {
    let mut buf = vec![0u8; bytes];
    let k = fs::File::open(p).and_then(|mut f| std::io::Read::read(&mut f, &mut buf)).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..k]);
    // JSON files escape backslashes, so a Windows path appears with them doubled.
    dirs.iter()
        .flat_map(|d| {
            let d = d.to_string_lossy().into_owned();
            let escaped = d.replace('\\', "\\\\");
            [d, escaped]
        })
        .any(|d| head.match_indices(d.as_str()).any(|(i, _)| matches!(head[i + d.len()..].chars().next(), Some('/' | '"' | '\\' | ' ' | '\n') | None)))
}

/// Every transcript of this project, across its checkouts (current and removed) and the harnesses Compacks reads,
/// newest first.
pub fn all_transcripts(cwd: &Path) -> Vec<PathBuf> {
    let dirs = checkouts(cwd);
    // Older transcripts may record no cwd: then the folder named near the start of the file decides.
    let belongs = |p: &Path| match recorded_cwd(p) {
        Some(c) => dirs.iter().any(|d| under(&c, d)),
        None => mentions(p, &dirs, 64 * 1024),
    };
    let mut found: Vec<PathBuf> = vec![];
    // Claude Code: one folder per cwd, named after it; the name narrows the candidates, the recorded cwd decides.
    let encode = |d: &Path| -> String { d.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect() };
    let prefixes: Vec<String> = dirs.iter().map(|d| encode(d)).collect();
    for e in fs::read_dir(claude_dir().join("projects")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if prefixes.iter().any(|p| name == *p || name.starts_with(&format!("{p}-"))) {
            let mut files = vec![];
            walk(&e.path(), &mut files, 0);
            found.extend(files.into_iter().filter(|f| belongs(f)));
        }
    }
    // Codex rollouts, DevDash's own transcripts (every agent it runs), by their recorded cwd.
    let mut more = vec![];
    walk(&codex_dir().join("sessions"), &mut more, 3);
    walk(&home_dir().join(".local/share/devdash/sessions"), &mut more, 0);
    found.extend(more.into_iter().filter(|p| belongs(p)));
    // Antigravity step logs record no cwd: they belong when they name one of the folders near their start.
    // shortcut: a step log that never names its folder in its first 256 KB is missed.
    for b in fs::read_dir(home_dir().join(".gemini/antigravity-cli/brain")).into_iter().flatten().flatten() {
        let p = b.path().join(".system_generated/logs/transcript.jsonl");
        if mentions(&p, &dirs, 256 * 1024) {
            found.push(p);
        }
    }
    found.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    found.dedup();
    found
}

/// The project a saved pack belongs to. Recorded when it was built: its worktree may be gone since.
fn project_of(env: &Env) -> Option<PathBuf> {
    env.project.clone().map(PathBuf::from).or_else(|| env.cwd.as_deref().map(|c| project_root(Path::new(c))))
}

/// The newest saved pack of another session in the same project (for "where the last session left off").
pub fn last_pack(cwd: &Path, except: Option<&str>) -> Option<Pack> {
    let want = project_root(cwd);
    let mut packs: Vec<PathBuf> =
        fs::read_dir(root().join("sessions")).into_iter().flatten().flatten().map(|e| e.path().join("pack.json")).filter(|p| p.exists()).collect();
    packs.sort_by_key(|p| std::cmp::Reverse(mtime(p)));
    packs
        .into_iter()
        .take(200)
        .filter_map(|p| serde_json::from_str::<Pack>(&fs::read_to_string(p).ok()?).ok())
        .find(|pk| pk.session.as_deref() != except && project_of(&pk.env) == Some(want.clone()))
}
