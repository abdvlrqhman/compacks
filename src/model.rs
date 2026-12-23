//! The two shapes everything else works on: `Event` (one step of any harness's transcript, normalized)
//! and `Pack` (the compact pack: typed items, each pointing back at the events it came from).
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One step of a transcript. `n` is its position in the source file (0-based), so `ref n` can always
/// be expanded back to the exact original text.
#[derive(Debug, Clone)]
pub struct Event {
    pub n: usize,
    pub kind: EventKind,
}

#[derive(Debug, Clone)]
pub enum EventKind {
    /// The person's own words (never machine-injected text).
    User(String),
    /// The agent's visible reply.
    Assistant(String),
    ToolCall {
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        id: String,
        output: String,
        error: bool,
    },
    /// A summary the harness wrote when it compacted (a compaction boundary).
    Summary(String),
    /// Text a harness injected in the user's turn (task notifications, command output): searchable,
    /// never treated as the user's words.
    System(String),
    Meta {
        cwd: Option<String>,
        branch: Option<String>,
        session: Option<String>,
    },
}

impl EventKind {
    /// The searchable text of an event.
    pub fn text(&self) -> String {
        match self {
            EventKind::User(t) | EventKind::Assistant(t) | EventKind::Summary(t) | EventKind::System(t) => t.clone(),
            EventKind::ToolCall { name, input, .. } => format!("{name} {input}"),
            EventKind::ToolResult { output, .. } => output.clone(),
            EventKind::Meta { cwd, branch, session } => {
                format!("cwd={} branch={} session={}", cwd.as_deref().unwrap_or("-"), branch.as_deref().unwrap_or("-"), session.as_deref().unwrap_or("-"))
            }
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            EventKind::User(_) => "user",
            EventKind::Assistant(_) => "assistant",
            EventKind::ToolCall { .. } => "tool_call",
            EventKind::ToolResult { .. } => "tool_result",
            EventKind::Summary(_) => "summary",
            EventKind::System(_) => "system",
            EventKind::Meta { .. } => "meta",
        }
    }
}

/// What an item is. The order here is the order a pack renders in: least volatile first,
/// so the start of a pack stays the same between compactions (good for prompt caching).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A rule the person set: "never…", "always…", "don't…". Never dropped.
    Constraint,
    /// What the session is for (the person's first message).
    Goal,
    Decision,
    /// Something tried that failed, and why, so it isn't retried.
    DeadEnd,
    /// Work handed to another agent: who, what, where, status.
    Delegation,
    /// The current plan / todo list.
    Task,
    File,
    Error,
    Command,
    /// Exact identifiers: commit SHAs, URLs, ports, PR numbers, branch names.
    Id,
    /// The person's most recent messages, verbatim.
    Ask,
    Note,
}

impl Kind {
    pub fn title(self) -> &'static str {
        match self {
            Kind::Constraint => "Rules the user set (verbatim, newest first; a newer rule wins)",
            Kind::Goal => "Goal",
            Kind::Decision => "Decisions",
            Kind::DeadEnd => "Dead ends (do not retry)",
            Kind::Delegation => "Delegated work",
            Kind::Task => "Plan",
            Kind::File => "Files",
            Kind::Error => "Open errors",
            Kind::Command => "Recent commands",
            Kind::Id => "Exact identifiers",
            Kind::Ask => "Latest from the user (verbatim)",
            Kind::Note => "Notes",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        serde_json::from_value(Value::String(s.trim().to_lowercase().replace(['-', ' '], "_"))).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Active,
    Done,
    Superseded,
}

/// Where an item came from. Extracted and pinned items are facts; `llm` items are the model's reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Extract,
    Pin,
    Llm,
    Child,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    /// Stable across rebuilds: a hash of kind + key text, so packs can be diffed and merged.
    pub id: String,
    pub kind: Kind,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Transcript events this came from (expand with `compacks expand <n>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<usize>,
    #[serde(default)]
    pub status: Status,
    #[serde(default)]
    pub source: Source,
    /// Higher renders first and survives tighter budgets. Pinned and constraint items are never cut.
    #[serde(default)]
    pub weight: i32,
    /// Pins: when (unix seconds) and where (`<session key>#<event count>`) it was pinned, so a newer statement in the
    /// transcript can be told from an older one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The id of the pin this one replaces (set when the user's newer words change a pinned value or decision).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
}

impl Item {
    pub fn new(kind: Kind, text: impl Into<String>) -> Item {
        let text = text.into();
        Item {
            id: item_id(kind, &text),
            kind,
            text,
            detail: None,
            refs: vec![],
            status: Status::Active,
            source: Source::Extract,
            weight: 0,
            at: None,
            from: None,
            replaces: None,
        }
    }
    pub fn detail(mut self, d: impl Into<String>) -> Item {
        let d = d.into();
        if !d.is_empty() {
            self.detail = Some(d);
        }
        self
    }
    pub fn refs(mut self, r: Vec<usize>) -> Item {
        self.refs = r;
        self
    }
    pub fn weight(mut self, w: i32) -> Item {
        self.weight = w;
        self
    }
    pub fn source(mut self, s: Source) -> Item {
        self.source = s;
        self
    }
    pub fn status(mut self, s: Status) -> Item {
        self.status = s;
        self
    }
    /// Never cut by the budget, always checked by `verify`.
    pub fn must_keep(&self) -> bool {
        self.kind == Kind::Constraint || self.source == Source::Pin
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Env {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The project's main folder (a worktree's main checkout), as it was when the pack was built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Stats {
    pub events: usize,
    /// Rough size of the transcript in tokens (chars / 4).
    pub tokens: usize,
    /// How many times the harness has compacted this session so far.
    pub compactions: usize,
}

/// The compact pack. Serialized as JSON (`.cpack.json`), rendered as Markdown for the model.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Pack {
    /// Format version.
    pub v: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    pub harness: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    #[serde(default)]
    pub env: Env,
    pub items: Vec<Item>,
    /// The model's short narrative of where things stand (only with `distill`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrative: Option<String>,
    #[serde(default)]
    pub stats: Stats,
}

pub const PACK_VERSION: u32 = 1;

/// FNV-1a, 64-bit: tiny, stable across platforms and versions (unlike std's hasher).
pub fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn item_id(kind: Kind, text: &str) -> String {
    let norm: String = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    format!("{:?}-{:08x}", kind, fnv(&norm) as u32).to_lowercase()
}

/// Rough token count, the same rule every harness uses for estimates.
pub fn tokens(s: &str) -> usize {
    s.len().div_ceil(4)
}

pub fn clip(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
