use compacks::adapters::Format;
use compacks::model::*;
use compacks::render::{self, Options};
use compacks::{distill, hooks, install, mcp, serve, store, ui, verify};
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "USAGE
  compacks init [harness…]       wire Compacks into your agents (all found)
  compacks pack [transcript]     the compact pack for a session
  compacks verify [transcript]   what the harness's own summary lost
  compacks report [--json]       what every compaction on this machine lost
  compacks search <query>        this session, compacted parts too (--all)
  compacks expand <n>            exact text of transcript event ‹n›
  compacks pin <kind> <text>     constraint · decision · dead_end · note
  compacks pins [--history]      this project's pins; --history: and what replaced what
  compacks archive import <file> searchable memory, never injected (list, remove, clear)
  compacks handoff <task>        brief for delegating to another agent
  compacks distill --llm <cmd>   add a narrative with any CLI model
  compacks diff                  what changed since the last saved pack
  compacks prompt                drop-in prompt for a harness's compactor
  compacks update [--check]      self-update from GitHub releases (auto, daily)
  compacks mcp · hook · serve    MCP server · lifecycle hooks · HTTP API

OPTIONS
  --transcript <path>   which session (default: newest in this folder)
  --budget <tokens>     size of the pack (4000)
  --summary <file>      compare or repair against a summary
  --format <f>          claude · codex · messages (auto-detected)
  --json                machine-readable output
  --project, --dry-run  init: this project only · show, change nothing

HARNESSES
  claude · codex · gemini · opencode · cursor · any MCP client

EXAMPLES
  compacks init                       one command, every agent on this machine
  compacks verify                     how much did my last compaction lose?
  compacks distill --llm 'claude -p'  or 'codex exec', 'gemini -p', 'ollama run'

  https://github.com/abdvlrqhman/compacks";

/// Help with the mark on top; command names in cyan, flags muted.
fn help() -> String {
    let body = HELP
        .lines()
        .map(|l| {
            if !l.is_empty() && l.chars().all(|c| c.is_ascii_uppercase()) {
                ui::accent(l)
            } else if let Some(rest) = l.strip_prefix("  compacks ") {
                let (usage, desc) = rest.split_at(rest.find("  ").unwrap_or(rest.len()));
                let (cmd, args) = usage.split_once(' ').unwrap_or((usage, ""));
                format!("  {} {} {}{}", ui::dim("compacks"), ui::cyan(cmd), ui::text(args), ui::muted(desc))
            } else if let Some(rest) = l.strip_prefix("  --") {
                let (flag, desc) = rest.split_at(rest.find("  ").unwrap_or(rest.len()));
                format!("  {}{}", ui::text(&format!("--{flag}")), ui::muted(desc))
            } else {
                ui::muted(l)
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("\n{}\n\n{body}\n\n", ui::banner())
}

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(raw: Vec<String>) -> Args {
        const VALUED: [&str; 13] = [
            "--format",
            "--budget",
            "--summary",
            "--transcript",
            "--limit",
            "--around",
            "--why",
            "--llm",
            "--addr",
            "--text",
            "--timeout",
            "--replaces",
            "--max-ms",
        ];
        let (mut pos, mut flags) = (vec![], vec![]);
        let mut it = raw.into_iter();
        while let Some(a) = it.next() {
            if let Some((k, v)) = a.split_once('=').filter(|(k, _)| k.starts_with("--")) {
                flags.push((k.to_string(), Some(v.to_string())));
            } else if VALUED.contains(&a.as_str()) {
                flags.push((a, it.next()));
            } else if a.starts_with("--") || (a.starts_with('-') && a.len() == 2) {
                flags.push((a, None));
            } else {
                pos.push(a);
            }
        }
        Args { pos, flags }
    }
    fn get(&self, k: &str) -> Option<&str> {
        self.flags.iter().rev().find(|(f, _)| f == k).and_then(|(_, v)| v.as_deref())
    }
    fn has(&self, k: &str) -> bool {
        self.flags.iter().any(|(f, _)| f == k)
    }
    fn num(&self, k: &str, d: usize) -> Result<usize, String> {
        self.get(k).map(|v| v.parse().map_err(|_| format!("{k} needs a number"))).unwrap_or(Ok(d))
    }
}

fn transcript(a: &Args, positional: Option<&String>) -> Result<PathBuf, String> {
    if let Some(p) = a.get("--transcript").map(PathBuf::from).or_else(|| positional.map(PathBuf::from)) {
        return Ok(p);
    }
    if let Some(p) = std::env::var_os("COMPACKS_TRANSCRIPT") {
        return Ok(PathBuf::from(p));
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    store::find_transcript(&cwd).ok_or_else(|| format!("no transcript found for {} — pass one: compacks pack <file.jsonl>", cwd.display()))
}

fn format(a: &Args) -> Result<Option<Format>, String> {
    a.get("--format").map(|f| Format::parse(f).ok_or_else(|| format!("unknown --format {f} (claude, codex, messages)"))).transpose()
}

fn main() -> ExitCode {
    // `compacks search … | head` closes our output early: that is the end of the job, not a crash.
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if p.to_string().contains("Broken pipe") {
            std::process::exit(0);
        }
        default(p)
    }));
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let cmd = raw.first().cloned().unwrap_or_default();
    let a = Args::parse(raw.into_iter().skip(1).collect());
    let r = match cmd.as_str() {
        "hook" => {
            hooks::run();
            Ok(())
        }
        "mcp" => {
            mcp::run();
            Ok(())
        }
        "" | "help" | "-h" | "--help" => {
            print!("{}", help());
            Ok(())
        }
        "-V" | "--version" | "version" => {
            println!("compacks {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ if a.has("--help") || a.has("-h") => {
            print!("{}", help());
            Ok(())
        }
        _ => run(&cmd, &a),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{} {e}", ui::red("compacks:"));
            ExitCode::FAILURE
        }
    }
}

fn run(cmd: &str, a: &Args) -> Result<(), String> {
    match cmd {
        "pack" => {
            let (pack, _) = compacks::build(&transcript(a, a.pos.first())?, format(a)?)?;
            if a.has("--save") {
                eprintln!("saved {}", store::save_pack(&pack)?.display());
            }
            let summary = a.get("--summary").map(std::fs::read_to_string).transpose().map_err(|e| e.to_string())?;
            let fmt = if a.has("--json") { render::Format::Json } else { render::Format::Markdown };
            let out = render::render(&pack, &Options { budget: a.num("--budget", 4000)?, format: fmt, missing_from: summary.as_deref() });
            print!("{}", if fmt == render::Format::Markdown { ui::pack(&out) } else { out });
            Ok(())
        }
        "verify" => {
            let (pack, t) = compacks::build(&transcript(a, a.pos.first())?, format(a)?)?;
            let text = match a.get("--summary").or(a.get("--text")) {
                Some(f) => std::fs::read_to_string(f).map_err(|e| e.to_string())?,
                None => t
                    .events
                    .iter()
                    .rev()
                    .find_map(|e| if let EventKind::Summary(s) = &e.kind { Some(s.clone()) } else { None })
                    .ok_or("this transcript has no compaction summary yet; pass --summary FILE")?,
            };
            let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
            let r = verify::verify(&pack, &text, Some(&src));
            if a.has("--json") {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
                return Ok(());
            }
            let pct = format!("{:.0}%", r.score * 100.0);
            println!(
                "\n  {}  {} {}  {}\n",
                ui::bold("kept"),
                ui::bar(r.score, 28),
                ui::bold(&pct),
                ui::muted(&format!("{} of {} facts that must survive compaction", r.kept, r.required))
            );
            for m in &r.missing {
                println!(
                    "  {}  {}  {}{}",
                    ui::red("lost"),
                    ui::muted(&format!("{:<10}", format!("{:?}", m.kind).to_lowercase())),
                    ui::text(&ui::fit(&m.text, ui::width().saturating_sub(30))),
                    m.refs.first().map(|n| ui::dim(&format!("  ‹{n}›"))).unwrap_or_default()
                );
            }
            for p in &r.invented_paths {
                println!("  {}  {}", ui::red("invented"), ui::text(p));
            }
            if !r.missing.is_empty() {
                println!("\n  {}", ui::muted("Compacks restores every one of these after compaction: compacks init"));
            }
            Ok(())
        }
        "search" => {
            let q = a.pos.join(" ");
            if a.has("--all") {
                let budget = a.get("--max-ms").map(|_| a.num("--max-ms", 0).map(|ms| std::time::Duration::from_millis(ms as u64))).transpose()?;
                println!("{}", compacks::search_all(&std::env::current_dir().map_err(|e| e.to_string())?, &q, a.num("--limit", 20)?, budget));
                return Ok(());
            }
            let t = compacks::adapters::load(&transcript(a, None)?, format(a)?)?;
            for h in compacks::search(&t.events, &q, a.num("--limit", 12)?) {
                println!("{} {} {}", ui::cyan(&format!("‹{}›", h.n)), ui::muted(&format!("{:<11}", h.label)), ui::text(&h.snippet));
            }
            Ok(())
        }
        "expand" => {
            let arg = a.pos.first().ok_or("usage: compacks expand N (a transcript event) or an archive id")?;
            let Ok(n) = arg.trim_matches(['‹', '›']).parse::<usize>() else {
                let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
                let e = compacks::archive::get(&cwd, arg).ok_or_else(|| format!("no transcript event or archive entry `{arg}`"))?;
                print!("{}", compacks::archive::show(&e));
                return Ok(());
            };
            let t = compacks::adapters::load(&transcript(a, None)?, format(a)?)?;
            print!("{}", compacks::expand(&t.events, n, a.num("--around", 0)?));
            Ok(())
        }
        "pin" => {
            let kind = a.pos.first().and_then(|k| Kind::parse(k)).ok_or("usage: compacks pin constraint|decision|dead_end|note|task|id TEXT")?;
            let text = a.pos[1..].join(" ");
            if text.trim().is_empty() {
                return Err("nothing to pin".into());
            }
            let item = Item::new(kind, one_line(&text)).detail(a.get("--why").unwrap_or("")).source(Source::Pin).weight(95);
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            let session = if a.has("--session") {
                transcript(a, None).ok().and_then(|p| compacks::build(&p, None).ok()).map(|(p, _)| store::session_key(&p))
            } else {
                None
            };
            let scope = if session.is_some() { store::Scope::Session } else { store::Scope::Project };
            let done = compacks::pin(&cwd, session.as_deref(), scope, &item, a.get("--replaces"))?;
            println!("{} pinned {} {}", ui::cyan("✓"), ui::muted(&format!("{kind:?}").to_lowercase()), ui::text(&done.stored.text));
            for r in &done.retired {
                println!("  {} {}", ui::dim("replaces"), ui::muted(&r.text));
            }
            for m in &done.similar {
                println!("  {} {} {}", ui::dim("similar, kept:"), ui::muted(&m.text), ui::dim(&format!("(--replaces {} to retire it)", m.id)));
            }
            Ok(())
        }
        "archive" => {
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            match a.pos.first().map(String::as_str) {
                Some("import") => {
                    let file = a.pos.get(1).ok_or("usage: compacks archive import <file.jsonl>")?;
                    let r = compacks::archive::import(&cwd, std::path::Path::new(file))?;
                    println!("{} archive: {} added, {} updated, {} skipped", ui::cyan("✓"), r.added, r.updated, r.skipped);
                    println!("  {}", ui::dim(&compacks::archive::path(&cwd).display().to_string()));
                }
                Some("remove") => println!("{} removed {}", ui::cyan("✓"), compacks::archive::remove(&cwd, &a.pos[1..])?),
                Some("clear") => println!("{} cleared {} entries", ui::cyan("✓"), compacks::archive::clear(&cwd)?),
                Some("list") | None => {
                    let mut entries = compacks::archive::load(&cwd);
                    entries.sort_by_key(|e| std::cmp::Reverse(e.secs()));
                    for e in entries.iter().take(a.num("--limit", 50)?) {
                        if a.has("--json") {
                            println!("{}", serde_json::to_string(e).unwrap_or_default());
                        } else {
                            println!("{}  {:<9} {}", ui::dim(&e.id), ui::cyan(&e.kind), ui::text(&clip(&one_line(&e.text), 100)));
                        }
                    }
                }
                Some(other) => return Err(format!("unknown `archive {other}` (import, list, remove, clear)")),
            }
            Ok(())
        }
        "report" => {
            let files = if a.pos.is_empty() { compacks::report::discover() } else { a.pos.iter().map(PathBuf::from).collect() };
            let t = compacks::report::report(&files);
            if a.has("--json") {
                println!("{}", serde_json::to_string_pretty(&t).unwrap());
                return Ok(());
            }
            if t.compactions == 0 {
                println!("{}", ui::muted("no compactions with a readable summary found on this machine yet"));
                return Ok(());
            }
            let f = t.facts.max(1) as f64;
            let harnesses = t.by_harness.iter().map(|(h, n)| format!("{h} {n}")).collect::<Vec<_>>().join(", ");
            println!(
                "\n  {}  {}",
                ui::bold(&format!("{} compactions", t.compactions)),
                ui::muted(&format!("in {} sessions ({harnesses}) · {} facts that had to survive them", t.sessions, t.facts))
            );
            println!();
            for (label, k, extra) in [
                ("the harness summary", &t.native, format!("{} tokens", t.native.median_tokens)),
                ("the Compacks pack", &t.pack, format!("{} tokens, no model", t.pack.median_tokens)),
                ("summary + Compacks repair", &t.summary_plus_repair, format!("+{} tokens", t.summary_plus_repair.median_tokens)),
            ] {
                let frac = k.kept as f64 / f;
                println!(
                    "  {:<27} {} {}  {}",
                    ui::text(label),
                    ui::bar(frac, 24),
                    ui::bold(&format!("{:>4.0}%", frac * 100.0)),
                    ui::muted(&format!("median {extra}"))
                );
            }
            println!("\n  {}", ui::muted("by kind                    summary   compacks"));
            for (kind, (n, p, total)) in &t.by_kind {
                let pct = |x: &usize| format!("{:.0}%", 100.0 * *x as f64 / (*total).max(1) as f64);
                println!("  {:<27}{:>7}   {:>8}   {}", ui::text(kind), pct(n), pct(p), ui::dim(&format!("of {total}")));
            }
            let (req, sn, sp) = t.cumulative;
            println!(
                "\n  {}",
                ui::muted(&format!(
                    "across whole sessions: summaries keep {:.0}% of {req} facts, Compacks {:.0}%",
                    100.0 * sn as f64 / req.max(1) as f64,
                    100.0 * sp as f64 / req.max(1) as f64
                ))
            );
            println!("  {}\n", ui::dim("numbers only: safe to share (compacks report --json)"));
            Ok(())
        }
        "pins" => {
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            if a.has("--history") {
                for p in store::pin_history(&cwd) {
                    let when = p.at.and_then(|s| compacks::archive::date(s as i64)).unwrap_or_default();
                    let line = format!("{when:<10} {:<10} {}", format!("{:?}", p.kind).to_lowercase(), p.text);
                    match p.status {
                        Status::Superseded => {
                            println!("{} {}", ui::dim(&format!("− {line}")), ui::muted(&p.detail.map(|d| format!("— {d}")).unwrap_or_default()))
                        }
                        _ => println!("{} {}", ui::cyan("+"), ui::text(&line)),
                    }
                }
                return Ok(());
            }
            let pins = store::pins(&cwd, None);
            if pins.is_empty() {
                println!("{}", ui::muted("no pins in this project yet: compacks pin constraint \"…\""));
            }
            for p in pins {
                println!(
                    "{}  {:<10} {}{}",
                    ui::dim(&p.id),
                    ui::cyan(&format!("{:?}", p.kind).to_lowercase()),
                    ui::text(&p.text),
                    p.detail.map(|d| ui::muted(&format!(" — {d}"))).unwrap_or_default()
                );
            }
            Ok(())
        }
        "handoff" => {
            let task = a.pos.join(" ");
            let pack = match transcript(a, None) {
                Ok(p) => compacks::build(&p, format(a)?)?.0,
                Err(_) => Pack {
                    v: PACK_VERSION,
                    harness: "memory".into(),
                    items: store::pins(&std::env::current_dir().unwrap_or_default(), None),
                    ..Default::default()
                },
            };
            print!("{}", compacks::handoff(&pack, &task, a.num("--budget", 2000)?));
            Ok(())
        }
        "distill" => {
            let llm = a
                .get("--llm")
                .map(String::from)
                .or_else(|| std::env::var("COMPACKS_LLM").ok())
                .ok_or("pass --llm 'claude -p' (or any command that reads a prompt on stdin), or set COMPACKS_LLM")?;
            let path = transcript(a, a.pos.first())?;
            let (mut pack, t) = compacks::build(&path, format(a)?)?;
            let reply = distill::run(
                &llm,
                &distill::prompt(&pack, &distill::recent_text(&t.events, 40_000)),
                std::time::Duration::from_secs(a.num("--timeout", 180)? as u64),
            )?;
            let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
            let o = distill::apply(&mut pack, &reply, &src)?;
            store::save_pack(&pack)?;
            if !a.has("--quiet") {
                println!(
                    "distilled: +{} items, {} retired{}",
                    o.added,
                    o.retired,
                    if o.rejected.is_empty() { String::new() } else { format!(", {} rejected:\n  {}", o.rejected.len(), o.rejected.join("\n  ")) }
                );
            }
            Ok(())
        }
        "diff" => {
            let (pack, _) = compacks::build(&transcript(a, a.pos.first())?, format(a)?)?;
            let cps = store::checkpoints(&store::session_key(&pack));
            let load = |p: &PathBuf| -> Option<Pack> { serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() };
            let (old, new) = match cps.as_slice() {
                [.., a, b] => (load(a).unwrap_or_default(), load(b).unwrap_or_default()),
                [b] => (Pack::default(), load(b).unwrap_or_default()),
                [] => return Err("no saved packs yet (they are saved by the hooks, or `compacks pack --save`)".into()),
            };
            for it in new.items.iter().filter(|i| !old.items.iter().any(|o| o.id == i.id)) {
                println!("+ {:<11} {}", format!("{:?}", it.kind).to_lowercase(), clip(&it.text, 110));
            }
            for it in old.items.iter().filter(|o| !new.items.iter().any(|i| i.id == o.id)) {
                println!("- {:<11} {}", format!("{:?}", it.kind).to_lowercase(), clip(&it.text, 110));
            }
            for it in new.items.iter() {
                if let Some(o) = old.items.iter().find(|o| o.id == it.id && (o.status != it.status || o.detail != it.detail)) {
                    println!(
                        "~ {:<11} {} ({} → {})",
                        format!("{:?}", it.kind).to_lowercase(),
                        clip(&it.text, 80),
                        o.detail.as_deref().unwrap_or("-"),
                        it.detail.as_deref().unwrap_or("-")
                    );
                }
            }
            Ok(())
        }
        "prompt" => {
            print!("{}", distill::HARNESS_PROMPT);
            Ok(())
        }
        "serve" => {
            let addr = a.get("--addr").map(String::from).unwrap_or_else(|| format!("127.0.0.1:{}", std::env::var("PORT").unwrap_or_else(|_| "7377".into())));
            serve::run(&addr)
        }
        "path" => {
            match compacks::path::ensure() {
                Some(note) => println!("{} {}", ui::cyan("✓"), ui::text(&note)),
                None if compacks::path::our_dir().is_some() => println!("{} {}", ui::cyan("✓"), ui::text("compacks is already on your PATH")),
                None => println!("{}", ui::muted("this compacks isn't the one in ~/.compacks/bin (a dev or cargo build): PATH left alone")),
            }
            Ok(())
        }
        "update" => {
            let quiet = a.has("--quiet");
            // Every update also makes sure the install folder is on PATH, so older installs fix themselves.
            if let Some(note) = compacks::path::ensure().filter(|_| !quiet) {
                println!("{} {}", ui::cyan("✓"), ui::text(&note));
            }
            // And repoints hooks / MCP entries an older init wrote with the bare name `compacks`.
            if compacks::path::our_dir().is_some() {
                for fixed in install::repair().into_iter().filter(|_| !quiet) {
                    println!("{} {}", ui::cyan("✓"), ui::text(&format!("now uses the full path: {fixed}")));
                }
            }
            if a.has("--check") {
                let tag = compacks::update::latest()?;
                let newer = compacks::update::parse(&tag) > compacks::update::parse(env!("CARGO_PKG_VERSION"));
                println!(
                    "{} {}",
                    if newer { ui::cyan("update available:") } else { ui::muted("up to date:") },
                    ui::text(&format!("{} (latest {tag})", env!("CARGO_PKG_VERSION")))
                );
                return Ok(());
            }
            match compacks::update::update() {
                Ok(compacks::update::Outcome::UpToDate(v)) if !quiet => println!("{} {}", ui::cyan("✓"), ui::text(&format!("compacks {v} is the latest"))),
                Ok(compacks::update::Outcome::Updated { from, to }) if !quiet => {
                    println!("{} {}", ui::cyan("✓"), ui::text(&format!("updated compacks {from} → {to}")))
                }
                Err(e) if !quiet => return Err(e),
                Err(_) => compacks::update::retry_soon(), // the daily background run: try again in an hour
                _ => {}
            }
            Ok(())
        }
        "init" => {
            println!("\n{}\n", ui::banner());
            if let Some(note) = compacks::path::ensure() {
                println!("  {} {}", ui::cyan("✓"), ui::text(&note));
            }
            install::init(&a.pos, a.has("--project"), a.has("--dry-run"))
        }
        other => Err(format!("unknown command `{other}` (compacks --help)")),
    }
}
