"""Scores compaction methods on the same pre-compaction windows of real sessions.

Inputs come from `cargo run --release --example bench -- <dir> <transcripts...>` (see eval/README.md).
Every method summarizes the same window; every summary is scored two ways:
  exact     the fact's text (or a changed file's name) appears in the summary: what a tool can check
  semantic  an LLM judge says an agent reading only the summary would know the fact (paraphrase is fine)

Model calls go through a CLI (default `claude -p --model sonnet`), cached on disk, so reruns are free.
Run: python3 eval/methods.py /tmp/compacks-bench [--windows 8] [--model sonnet]
"""
import concurrent.futures as cf, glob, json, os, re, subprocess, sys, time

D = sys.argv[1]
ARGS = sys.argv[2:]
opt = lambda k, d: ARGS[ARGS.index(k) + 1] if k in ARGS else d
NWIN = int(opt("--windows", "8"))
MODEL = opt("--model", "sonnet")
JOBS = int(opt("--jobs", "4"))
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(D, "methods")
os.makedirs(OUT, exist_ok=True)
SCRATCH = "/tmp/compacks-eval-cwd"
os.makedirs(SCRATCH, exist_ok=True)
METHODS = ["codex", "gemini", "goose", "aider", "claude-9", "compacks-prompt"]

def llm(prompt, cache):
    if os.path.exists(cache) and os.path.getsize(cache) > 0:
        return open(cache).read(), 0.0
    t = time.time()
    for attempt in range(3):
        # Run from a scratch folder so these one-off calls never mix with real sessions of the project.
        r = subprocess.run(["claude", "-p", "--model", MODEL], input=prompt, capture_output=True, text=True, timeout=600, cwd=SCRATCH)
        if r.returncode == 0 and r.stdout.strip():
            open(cache, "w").write(r.stdout)
            return r.stdout, time.time() - t
        time.sleep(5 * (attempt + 1))
    raise RuntimeError(f"model call failed: {r.stderr[:300]}")

def norm(s):
    # quote markers gone, whitespace collapsed (same as render::normalize)
    return " ".join(" ".join(l.lstrip().lstrip(">").lstrip() for l in s.splitlines()).split()).lower()

def exact_kept(fact, summary):
    hay = norm(summary)
    t = norm(fact["text"])
    if t[:200 if fact["kind"] == "file" else 60] in hay:
        return True
    base = fact["text"].rsplit("/", 1)[-1]
    return fact["kind"] == "file" and len(base) >= 6 and base.lower() in hay

JUDGE = """You check whether a summary written for a coding agent preserves specific facts.
For each numbered fact, answer true if an agent that reads ONLY the summary would know that fact precisely enough to act on it
(paraphrase is fine; for a rule, the agent must know the rule; for a file, its path or unambiguous name; for an error, what failed),
and false if it is missing, vague ("updated some files"), or wrong.

Reply with only a JSON array of booleans, one per fact, in order.

# Facts
{facts}

# Summary
{summary}
"""

def judge(facts, summary, cache):
    if not facts:
        return []
    listing = "\n".join(f"{i + 1}. [{f['kind']}] {f['text'][:300]}" for i, f in enumerate(facts))
    out, _ = llm(JUDGE.format(facts=listing, summary=summary[:60000]), cache)
    m = re.search(r"\[[\s\S]*\]", out)
    v = json.loads(m.group(0)) if m else []
    return [bool(x) for x in v][: len(facts)] + [False] * max(0, len(facts) - len(v))

def windows():
    ws = []
    for f in glob.glob(os.path.join(D, "windows", "*.facts.json")):
        wid = os.path.basename(f)[: -len(".facts.json")]
        ws.append((len(json.load(open(f))), wid))
    ws.sort(reverse=True)
    picked, per = [], {}
    for n, w in ws:  # the richest windows, at most two per session, so one session can't dominate
        s = w.split("-")[0]
        if n >= 5 and per.get(s, 0) < 2:
            picked.append(w); per[s] = per.get(s, 0) + 1
    return picked[:NWIN]

def run_method(wid, m):
    w = os.path.join(D, "windows", wid)
    facts = json.load(open(w + ".facts.json"))
    if m == "compacks":
        summary, secs = open(w + ".compacks.txt").read(), 0.0
    else:
        prompt = open(os.path.join(HERE, "prompts", ("compacks" if m == "compacks-prompt" else m) + ".md")).read()
        conv = open(w + ".txt").read()
        summary, secs = llm(f"{prompt}\n\n<conversation>\n{conv}\n</conversation>", os.path.join(OUT, f"{wid}.{m}.txt"))
    ex = [exact_kept(f, summary) for f in facts]
    sem = judge(facts, summary, os.path.join(OUT, f"{wid}.{m}.judge.txt"))
    return {"window": wid, "method": m, "facts": len(facts), "exact": sum(ex), "semantic": sum(sem), "tokens": len(summary) // 4, "seconds": round(secs, 1)}

def run_native(wid):
    w = os.path.join(D, "windows", wid)
    lost = json.load(open(w + ".native-lost.json"))
    sem = judge(lost, open(w + ".summary.txt").read(), os.path.join(OUT, f"{wid}.native-lost.judge.txt"))
    return {"window": wid, "lost_exact": len(lost), "kept_semantic": sum(sem)}

if __name__ == "__main__":
    ws = windows()
    jobs = [(w, m) for w in ws for m in METHODS + ["compacks"]]
    natives = sorted({os.path.basename(f)[: -len(".native-lost.json")] for f in glob.glob(os.path.join(D, "windows", "*.native-lost.json"))})
    rows, nrows = [], []
    with cf.ThreadPoolExecutor(JOBS) as ex:
        futs = {ex.submit(run_method, w, m): ("m", w, m) for w, m in jobs}
        futs.update({ex.submit(run_native, w): ("n", w, None) for w in natives})
        for i, fu in enumerate(cf.as_completed(futs)):
            kind, w, m = futs[fu]
            try:
                (rows if kind == "m" else nrows).append(fu.result())
            except Exception as e:
                print("failed", kind, w, m, e, flush=True)
            if i % 10 == 0:
                print(f"{i + 1}/{len(futs)} done", flush=True)
    json.dump({"methods": rows, "native": nrows, "model": MODEL, "windows": ws}, open(os.path.join(D, "methods.json"), "w"), indent=1)
    print("wrote", os.path.join(D, "methods.json"))
