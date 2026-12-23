//! The optional model half of a pack, done the anchored way: the model never rewrites the pack, it
//! returns a small delta (narrative, decisions with reasons, dead ends with reasons, next step, items to
//! retire) that is checked against the transcript and merged in. Any model works: Compacks pipes the
//! prompt into a command you choose (`claude -p`, `codex exec`, `gemini -p`, `ollama run qwen3`, ...).
use crate::model::*;
use crate::render::{self, Options};
use serde::Deserialize;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Deserialize, Default)]
struct Delta {
    #[serde(default)]
    narrative: Option<String>,
    #[serde(default)]
    decisions: Vec<Why>,
    #[serde(default)]
    dead_ends: Vec<Why>,
    #[serde(default)]
    next_step: Option<String>,
    #[serde(default)]
    retire: Vec<String>,
}

#[derive(Deserialize)]
struct Why {
    text: String,
    #[serde(default)]
    why: Option<String>,
}

pub struct Outcome {
    pub added: usize,
    pub retired: usize,
    pub rejected: Vec<String>,
}

pub fn prompt(pack: &Pack, recent: &str) -> String {
    let current = render::render(pack, &Options { budget: 6000, ..Default::default() });
    let llm_items: Vec<String> =
        pack.items.iter().filter(|i| i.source == Source::Llm && i.status == Status::Active).map(|i| format!("{} [{:?}] {}", i.id, i.kind, i.text)).collect();
    format!(
        r#"You maintain the working memory of a coding agent whose context will be compacted. Below are (1) the facts already extracted from its transcript, (2) items you added earlier, (3) the most recent part of the transcript.

Return ONLY a JSON object, no prose, with these keys:
- "narrative": at most 120 words: what the session is doing, where it stands, what is about to happen. Concrete: name files, commands, ids.
- "decisions": [{{"text": "...", "why": "..."}}] choices made that are NOT already in the facts, each with its reason.
- "dead_ends": [{{"text": "...", "why": "..."}}] approaches that were tried and failed or were rejected, with why, so they are not retried.
- "next_step": the single next action.
- "retire": ids of your earlier items that are no longer true.

Rules: copy file paths, identifiers and error messages exactly; never invent a path; skip anything you are unsure of; do not repeat facts already listed.

# (1) Facts
{current}
# (2) Your earlier items
{}
# (3) Recent transcript
{recent}"#,
        if llm_items.is_empty() { "(none)".to_string() } else { llm_items.join("\n") }
    )
}

/// Set for the model's command: an agent CLI run by `distill` (`claude -p`) has our hooks too, and must not save its
/// session as this project's last one or start another distill.
pub const DISTILLING: &str = "COMPACKS_DISTILLING";
/// How every `distill` prompt opens, to tell its transcripts from the user's.
pub const PROMPT_START: &str = "You maintain the working memory of a coding agent whose context will be compacted.";

/// Run `cmd` through the shell with `input` on stdin; stop it after `timeout`.
pub fn run(cmd: &str, input: &str, timeout: Duration) -> Result<String, String> {
    let (sh, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
    let mut child = Command::new(sh)
        .arg(flag)
        .arg(cmd)
        .env(DISTILLING, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot run `{cmd}`: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    let data = input.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(data.as_bytes());
    });
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            let _ = writer.join();
            let out = reader.join().unwrap_or_default();
            return if st.success() { Ok(out) } else { Err(format!("`{cmd}` exited with {st}")) };
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("`{cmd}` took longer than {}s", timeout.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn parse(out: &str) -> Result<Delta, String> {
    let (a, b) = (out.find('{'), out.rfind('}'));
    match (a, b) {
        (Some(a), Some(b)) if b > a => serde_json::from_str(&out[a..=b]).map_err(|e| format!("model reply is not the JSON asked for: {e}")),
        _ => Err("model reply has no JSON object".into()),
    }
}

/// Apply a model reply to the pack. Anything naming a path the transcript never mentions is rejected.
pub fn apply(pack: &mut Pack, reply: &str, transcript_text: &str) -> Result<Outcome, String> {
    let d = parse(reply)?;
    let mut rejected = vec![];
    let mut ok = |t: &str| {
        let r = crate::verify::verify(&Pack::default(), t, Some(transcript_text));
        if r.invented_paths.is_empty() {
            true
        } else {
            rejected.push(format!("{} (unknown path {})", clip(t, 80), r.invented_paths.join(", ")));
            false
        }
    };
    let mut add = vec![];
    for (list, kind, w) in [(&d.decisions, Kind::Decision, 55), (&d.dead_ends, Kind::DeadEnd, 52)] {
        for x in list.iter() {
            if ok(&format!("{} {}", x.text, x.why.as_deref().unwrap_or(""))) {
                add.push(
                    Item::new(kind, crate::redact::redact(&one_line(&x.text)))
                        .detail(crate::redact::redact(x.why.as_deref().unwrap_or("")))
                        .source(Source::Llm)
                        .weight(w),
                );
            }
        }
    }
    if let Some(n) = d.next_step.filter(|n| !n.trim().is_empty()) {
        if ok(&n) {
            pack.items.retain(|i| !(i.source == Source::Llm && i.kind == Kind::Task));
            add.push(Item::new(Kind::Task, crate::redact::redact(&one_line(&n))).detail("next step").source(Source::Llm).weight(82));
        }
    }
    if let Some(n) = d.narrative.filter(|n| !n.trim().is_empty()) {
        if ok(&n) {
            pack.narrative = Some(crate::redact::redact(n.trim()));
        }
    }
    let mut retired = 0;
    for it in pack.items.iter_mut().filter(|i| i.source == Source::Llm && d.retire.contains(&i.id)) {
        it.status = Status::Superseded;
        retired += 1;
    }
    let added = add.len();
    pack.items.extend(add);
    crate::extract::dedupe(&mut pack.items);
    Ok(Outcome { added, retired, rejected })
}

/// The last `max_chars` of the transcript as plain text, for the prompt. Secrets out: the model may not be local.
pub fn recent_text(events: &[Event], max_chars: usize) -> String {
    let mut parts = vec![];
    let mut used = 0;
    for e in events.iter().rev() {
        let t = format!("‹{}› {}: {}", e.n, e.kind.label(), clip(&crate::redact::redact(&e.kind.text()), 1500));
        used += t.len();
        if used > max_chars {
            break;
        }
        parts.push(t);
    }
    parts.reverse();
    parts.join("\n")
}

/// For harnesses that let you replace their compaction prompt (OpenCode's compaction agent, Goose's
/// `compaction.md`, Roo's condense prompt, Codex `compact_prompt`, Claude Code `/compact <instructions>`):
/// the same sections a pack has, so even the harness's own summary keeps what matters.
pub const HARNESS_PROMPT: &str = r#"Summarize this conversation so work can continue after the context is cleared. Write for the agent that resumes, not for a human. Use exactly these sections, in this order, and skip a section only if it is truly empty:

## Rules the user set
Every instruction, preference and prohibition the user gave ("never…", "always…", "don't…", "use X not Y"), copied word for word. Never paraphrase, never drop one, even if it seems minor or old.

## Goal
What the user asked for, in their words, and what "done" means.

## Decisions
Each choice made, with the reason. Mark any that replaced an earlier choice.

## Dead ends (do not retry)
Every approach that was tried and failed or was rejected, with why. These matter as much as what worked.

## Delegated work
Every task handed to another agent or subagent: who, the exact task, its id, branch or folder, status, and what to do with the result.

## Plan
Done steps, the current step, the remaining steps.

## Files
Exact paths created, edited or deleted, with what changed. Key paths that were read.

## Open errors
Unresolved errors, copied verbatim (message, file:line, command).

## Exact identifiers
Commit SHAs, branch names, URLs, ports, ids, versions, env vars: copied exactly.

## Latest from the user
Their last message(s), verbatim.

## Next step
The single next action.

Copy paths, identifiers, commands and error messages exactly. Never invent a path or a fact. Prefer a list over prose."#;
