use compacks::adapters::Format;
use compacks::model::*;
use compacks::render::{self, Options};
use compacks::{distill, hooks, install, mcp, serve, store, verify};
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "compacks — compaction that keeps what matters, for any AI agent harness

USAGE
  compacks init [claude|codex|gemini|opencode|cursor|all] [--project] [--dry-run]
                                      wire Compacks into your harnesses (default: every one found)
  compacks pack [TRANSCRIPT]          the compact pack for a session (default: newest in this folder)
        --budget N   token budget (4000)      --json        pack as JSON
        --format F   claude|codex|messages    --summary F   repair mode: only what file F lacks
        --save       store it (for diff, restore)
  compacks verify [TRANSCRIPT] [--summary FILE]
                                      what a summary lost (default: the harness's own last summary)
  compacks search QUERY [--limit N]   search the full transcript, compacted parts included
  compacks expand N [--around K]      exact text of transcript event ‹N›
  compacks pin KIND TEXT [--why W] [--session]
                                      pin a constraint|decision|dead_end|note|task|id (project scope by default)
  compacks handoff TASK [--budget N]  brief for delegating TASK to another agent
  compacks distill [TRANSCRIPT] --llm CMD
                                      add the model half (narrative, decisions, dead ends) with any CLI model,
                                      e.g. --llm 'claude -p' | 'codex exec' | 'gemini -p' | 'ollama run qwen3'
  compacks diff [TRANSCRIPT]          what changed between the last two saved packs
  compacks prompt                     a compaction prompt for harnesses that accept a custom one
  compacks hook                       lifecycle hook entry (Claude Code, Codex): JSON on stdin
  compacks mcp                        MCP server on stdio
  compacks serve [--addr HOST:PORT]   HTTP API (default 127.0.0.1:$PORT or :7377)

Every command that reads a transcript takes --transcript PATH (or $COMPACKS_TRANSCRIPT).
Docs: https://github.com/abdvlrqhman/compacks · by Spacie, https://spacie.net";

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(raw: Vec<String>) -> Args {
        const VALUED: [&str; 11] = ["--format", "--budget", "--summary", "--transcript", "--limit", "--around", "--why", "--llm", "--addr", "--text", "--timeout"];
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
            println!("{HELP}");
            Ok(())
        }
        "-V" | "--version" | "version" => {
            println!("compacks {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => run(&cmd, &a),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("compacks: {e}");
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
            print!("{}", render::render(&pack, &Options { budget: a.num("--budget", 4000)?, format: fmt, missing_from: summary.as_deref() }));
            Ok(())
        }
        "verify" => {
            let (pack, t) = compacks::build(&transcript(a, a.pos.first())?, format(a)?)?;
            let text = match a.get("--summary").or(a.get("--text")) {
                Some(f) => std::fs::read_to_string(f).map_err(|e| e.to_string())?,
                None => t.events.iter().rev().find_map(|e| if let EventKind::Summary(s) = &e.kind { Some(s.clone()) } else { None }).ok_or("this transcript has no compaction summary yet; pass --summary FILE")?,
            };
            let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
            let r = verify::verify(&pack, &text, Some(&src));
            if a.has("--json") {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
                return Ok(());
            }
            println!("kept {}/{} required facts ({:.0}%)", r.kept, r.required, r.score * 100.0);
            for m in &r.missing {
                println!("  lost  {:<11} {}{}", format!("{:?}", m.kind).to_lowercase(), m.text, m.refs.first().map(|n| format!("  ‹{n}›")).unwrap_or_default());
            }
            for p in &r.invented_paths {
                println!("  invented path  {p}");
            }
            Ok(())
        }
        "search" => {
            let q = a.pos.join(" ");
            let t = compacks::adapters::load(&transcript(a, None)?, format(a)?)?;
            for h in compacks::search(&t.events, &q, a.num("--limit", 12)?) {
                println!("‹{}› {:<11} {}", h.n, h.label, h.snippet);
            }
            Ok(())
        }
        "expand" => {
            let n = a.pos.first().and_then(|s| s.trim_matches(['‹', '›']).parse().ok()).ok_or("usage: compacks expand N")?;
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
            let session = if a.has("--session") { transcript(a, None).ok().and_then(|p| compacks::build(&p, None).ok()).map(|(p, _)| store::session_key(&p)) } else { None };
            let scope = if session.is_some() { store::Scope::Session } else { store::Scope::Project };
            println!("pinned → {}", store::add_pin(&cwd, session.as_deref(), scope, &item)?.display());
            Ok(())
        }
        "handoff" => {
            let task = a.pos.join(" ");
            let pack = match transcript(a, None) {
                Ok(p) => compacks::build(&p, format(a)?)?.0,
                Err(_) => Pack { v: PACK_VERSION, harness: "memory".into(), items: store::pins(&std::env::current_dir().unwrap_or_default(), None), ..Default::default() },
            };
            print!("{}", compacks::handoff(&pack, &task, a.num("--budget", 2000)?));
            Ok(())
        }
        "distill" => {
            let llm = a.get("--llm").map(String::from).or_else(|| std::env::var("COMPACKS_LLM").ok()).ok_or("pass --llm 'claude -p' (or any command that reads a prompt on stdin), or set COMPACKS_LLM")?;
            let path = transcript(a, a.pos.first())?;
            let (mut pack, t) = compacks::build(&path, format(a)?)?;
            let reply = distill::run(&llm, &distill::prompt(&pack, &distill::recent_text(&t.events, 40_000)), std::time::Duration::from_secs(a.num("--timeout", 180)? as u64))?;
            let src: String = t.events.iter().map(|e| e.kind.text()).collect::<Vec<_>>().join("\n");
            let o = distill::apply(&mut pack, &reply, &src)?;
            store::save_pack(&pack)?;
            if !a.has("--quiet") {
                println!("distilled: +{} items, {} retired{}", o.added, o.retired, if o.rejected.is_empty() { String::new() } else { format!(", {} rejected:\n  {}", o.rejected.len(), o.rejected.join("\n  ")) });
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
                    println!("~ {:<11} {} ({} → {})", format!("{:?}", it.kind).to_lowercase(), clip(&it.text, 80), o.detail.as_deref().unwrap_or("-"), it.detail.as_deref().unwrap_or("-"));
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
        "init" => install::init(&a.pos, a.has("--project"), a.has("--dry-run")),
        other => Err(format!("unknown command `{other}` (compacks --help)")),
    }
}
