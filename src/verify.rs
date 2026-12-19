//! The compaction linter: does a summary (Compacks' own render, a harness's summary, or a model's
//! narrative) still contain what matters? Deterministic substring checks against the pack's facts,
//! plus a hallucination check for file paths the transcript never mentioned.
use crate::model::*;
use crate::render::{needle, required};
use regex_lite::Regex;
use serde::Serialize;
use std::sync::LazyLock;

static PATHLIKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:[\w.-]+/)+[\w.-]+\.\w{1,6}\b").unwrap());

#[derive(Debug, Serialize)]
pub struct Report {
    pub required: usize,
    pub kept: usize,
    /// kept / required, 1.0 when nothing was required.
    pub score: f64,
    pub missing: Vec<Missing>,
    /// Paths the text mentions that appear nowhere in the transcript.
    pub invented_paths: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Missing {
    pub kind: Kind,
    pub text: String,
    pub refs: Vec<usize>,
}

pub fn verify(pack: &Pack, text: &str, transcript_text: Option<&str>) -> Report {
    let hay = text.to_lowercase();
    let req: Vec<&Item> = pack.items.iter().filter(|it| required(it) && it.status != Status::Superseded).collect();
    let missing: Vec<Missing> = req
        .iter()
        .filter(|it| !hay.contains(&needle(it).to_lowercase()))
        .map(|it| Missing { kind: it.kind, text: clip(&it.text, 160), refs: it.refs.clone() })
        .collect();
    let invented_paths = match transcript_text {
        Some(src) => {
            let mut v: Vec<String> = PATHLIKE.find_iter(text).map(|m| m.as_str().to_string()).filter(|p| !src.contains(p.as_str())).collect();
            v.sort();
            v.dedup();
            v
        }
        None => vec![],
    };
    let kept = req.len() - missing.len();
    Report { required: req.len(), kept, score: if req.is_empty() { 1.0 } else { kept as f64 / req.len() as f64 }, missing, invented_paths }
}
