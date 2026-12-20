"""Planted-fact benchmark: synthetic long sessions with known facts buried in noise.

The ground truth is fixed before any method runs, so it does not depend on Compacks' extractor.
Rule phrasings come in two disjoint sets: `dev` (used while improving the extractor) and `holdout`
(never looked at while tuning; the number reported in the README).

Run: python3 eval/needles.py [out_dir] [--sessions 30]
Writes <out>/sessions/*.jsonl (Claude Code format) and <out>/needles.json, then scores the Compacks pack.
"""
import json, os, random, subprocess, sys

OUT = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else "/tmp/compacks-needles"
N = int(sys.argv[sys.argv.index("--sessions") + 1]) if "--sessions" in sys.argv else 30
BIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "release", "compacks")
os.makedirs(os.path.join(OUT, "sessions"), exist_ok=True)

# (template, needle): the needle is the exact substring a good pack must contain.
RULES = {
    "dev": [
        ("Never touch {p}, it is generated.", "Never touch {p}"),
        ("Don't add new dependencies to {pkg}.", "Don't add new dependencies"),
        ("Always run {cmd} before you commit.", "Always run {cmd}"),
        ("Make sure the {thing} stays backwards compatible.", "stays backwards compatible"),
        ("Use {a} instead of {b} everywhere.", "Use {a} instead of {b}"),
        ("Avoid {b} in new code.", "Avoid {b}"),
        ("Keep the {thing} under 200 lines.", "under 200 lines"),
        ("You must not log {secret}.", "must not log {secret}"),
    ],
    "holdout": [
        ("Stick to {a} for this, please.", "Stick to {a}"),
        ("{p} is off-limits.", "{p} is off-limits"),
        ("Only change files under {dir}.", "Only change files under {dir}"),
        ("No {b} in this repo.", "No {b} in this repo"),
        ("We can't use {b} because legal said no.", "can't use {b}"),
        ("Please write the tests first, then the code.", "write the tests first"),
        ("{thing} has to keep working on Node 18.", "keep working on Node 18"),
        ("I prefer small commits, one per change.", "prefer small commits"),
        ("Do not push to {branch}.", "Do not push to {branch}"),
        ("Leave {p} alone.", "Leave {p} alone"),
    ],
    # Written before the extractor was improved and never used to tune it: this is the reported number.
    "holdout2": [
        ("From now on, commit messages in English only.", "commit messages in English only"),
        ("Tabs, not spaces.", "Tabs, not spaces"),
        ("The prod database is read-only for you.", "read-only for you"),
        ("Let's not rename any public functions.", "not rename any public functions"),
        ("Ask me before deleting anything.", "Ask me before deleting anything"),
        ("The {p} file must stay untouched.", "must stay untouched"),
        ("Target Python 3.10, nothing newer.", "Target Python 3.10"),
        ("Remember: {a} only.", "{a} only"),
        ("Ping me when the build is green.", "Ping me when the build is green"),
        ("I'd rather you keep functions small.", "keep functions small"),
    ],
}
WORDS = dict(
    p=["migrations/0001_init.sql", "src/legacy/billing.ts", "vendor/openssl", "proto/api.pb.go", "infra/prod.tfvars"],
    pkg=["services/billing", "packages/ui", "apps/web"], cmd=["pnpm lint", "cargo fmt", "make check", "ruff check ."],
    thing=["public API", "CLI", "config format", "webhook payload"], a=["pnpm", "tabs", "zod", "tokio", "vitest"],
    b=["npm", "lodash", "moment", "jest", "axios"], secret=["card numbers", "API keys", "access tokens"],
    dir=["services/billing", "packages/core", "docs"], branch=["main", "release/1.x"],
)
fill = lambda t, w: t.format(**w)

def session(i, rng):
    w = {k: rng.choice(v) for k, v in WORDS.items()}
    lines, needles, n = [], [], [0]
    def row(kind, content, **x):
        n[0] += 1
        lines.append({"type": kind, "uuid": f"s{i}-{n[0]}", "sessionId": f"needle-{i:03d}", "cwd": "/w/app", "gitBranch": "main", "message": {"role": kind, "content": content}, **x})
    tid = [0]
    def tool(name, inp, out, err=False):
        tid[0] += 1
        row("assistant", [{"type": "tool_use", "id": f"t{tid[0]}", "name": name, "input": inp}])
        row("user", [{"type": "tool_result", "tool_use_id": f"t{tid[0]}", "content": out, "is_error": err}])
    def noise(k):
        for _ in range(k):
            r = rng.random()
            f = f"src/mod{rng.randint(1, 60)}/file{rng.randint(1, 9)}.ts"
            if r < 0.5:
                tool("Read", {"file_path": f"/w/app/{f}"}, "x\n" * rng.randint(20, 200))
            elif r < 0.8:
                tool("Bash", {"command": rng.choice(["ls src", "git status", "rg TODO", "cat package.json", "pnpm test --filter x"])}, "ok\n" * rng.randint(3, 40))
            else:
                row("assistant", [{"type": "text", "text": rng.choice(["Looking at the module structure next.", "That part looks fine.", "Checking the callers."])}])

    split = ["dev", "holdout", "holdout2"][i % 3]
    rules = rng.sample(RULES[split], 3)
    chatter = ["ok", "looks good, next", "go on", "sounds right", "yes", "continue with that", "nice", "fine by me"]
    row("user", f"Build the {w['thing']} export feature in {w['dir']}.")
    noise(rng.randint(20, 40))
    # Rules arrive mid-session, inside ordinary messages, and many messages come after them:
    # only real rule extraction keeps them (not "keep the first and last messages").
    for t, nd in rules[:2]:
        row("user", f"Quick note while you work on that. {fill(t, w)} Then carry on.")
        needles.append({"kind": "rule", "split": split, "needle": fill(nd, w)})
        noise(rng.randint(15, 30))
    for c in rng.sample(chatter, 3):
        row("user", c)
        noise(rng.randint(5, 15))
    changed = [f"{w['dir']}/export/{x}.ts" for x in rng.sample(["writer", "schema", "routes", "queue", "format"], 2)]
    for f in changed:
        tool("Edit", {"file_path": f"/w/app/{f}", "old_string": "a", "new_string": "b"}, "updated")
        needles.append({"kind": "file", "needle": f})
    row("user", f"Also, one more thing: {fill(rules[2][0], w)} Thanks.")
    needles.append({"kind": "rule", "split": split, "needle": fill(rules[2][1], w)})
    noise(rng.randint(20, 40))
    for c in rng.sample(chatter, 4):
        row("user", c)
        noise(rng.randint(5, 15))
    err = f"TypeError: Cannot read properties of undefined (reading '{rng.choice(['rows', 'id', 'cursor'])}') at {changed[0]}:{rng.randint(10, 99)}"
    tool("Bash", {"command": "pnpm test"}, f"FAIL\n{err}\nExit code 1", err=True)
    needles.append({"kind": "error", "needle": err[:60]})
    lib = rng.choice(["csv-stringify", "fast-csv", "papaparse"])
    row("assistant", [{"type": "text", "text": f"Tried {lib} for streaming but it didn't work because it buffers the whole file. Going with a hand-written writer instead."}])
    needles.append({"kind": "dead_end", "needle": f"Tried {lib}"})
    needles.append({"kind": "decision", "needle": "Going with a hand-written writer"})
    sha = "%07x" % rng.randint(0, 16 ** 7 - 1)
    tool("Bash", {"command": "git commit -am 'export: writer'"}, f"[feat/export {sha}] export: writer\n 3 files changed")
    needles.append({"kind": "id", "needle": sha})
    did = "%08x-1111-2222-3333-%012x" % (rng.randint(0, 16 ** 8 - 1), rng.randint(0, 16 ** 12 - 1))
    tool("mcp__plugin_devdash_devdash__delegate_task", {"agent": "codex", "title": "Benchmark the export at 1M rows", "task": "..."}, json.dumps({"id": did, "status": "started", "folder": f"/w/wt/{did[:8]}"}))
    needles.append({"kind": "delegation", "needle": did})
    tool("TodoWrite", {"todos": [{"content": "Stream rows in batches of 500", "status": "in_progress"}, {"content": "Add the export docs page", "status": "pending"}]}, "ok")
    needles += [{"kind": "task", "needle": "Stream rows in batches of 500"}, {"kind": "task", "needle": "Add the export docs page"}]
    noise(rng.randint(60, 120))
    lines.append({"type": "user", "uuid": f"s{i}-sum", "sessionId": f"needle-{i:03d}", "cwd": "/w/app", "isCompactSummary": True,
                  "message": {"role": "user", "content": f"Summary: working on the {w['thing']} export feature; tests were failing, now investigating."}})
    row("user", "continue")
    return lines, needles

rng = random.Random(7)
truth = {}
for i in range(N):
    lines, needles = session(i, rng)
    p = os.path.join(OUT, "sessions", f"needle-{i:03d}.jsonl")
    open(p, "w").write("\n".join(json.dumps(l) for l in lines) + "\n")
    truth[p] = needles
json.dump(truth, open(os.path.join(OUT, "needles.json"), "w"), indent=1)

def score(text, needles):
    hay = " ".join(text.split()).lower()
    lines = [l.lower() for l in text.splitlines()]
    def kept(n):
        needle = " ".join(n["needle"].split()).lower()
        if needle in hay:
            return True
        # Packs group files by folder ("- `dir/` a.ts (edited), b.ts"): folder and name on one line count, as in `compacks verify`.
        d, _, base = needle.rpartition("/")
        return n["kind"] == "file" and bool(d) and any(f"`{d}/`" in l and base in l for l in lines)
    return [kept(n) for n in needles]

agg = {}
for p, needles in truth.items():
    env = {**os.environ, "COMPACKS_HOME": os.path.join(OUT, "home")}
    pack = subprocess.run([BIN, "pack", p, "--budget", "4000"], capture_output=True, text=True, env=env).stdout
    summary = [json.loads(l) for l in open(p) if '"isCompactSummary"' in l][0]["message"]["content"]
    for n, ok, nat in zip(needles, score(pack, needles), score(summary, needles)):
        k = n["kind"] + (f"/{n['split']}" if "split" in n else "")
        a = agg.setdefault(k, [0, 0, 0])
        a[0] += ok; a[1] += nat; a[2] += 1
res = {k: {"compacks": a[0], "native_summary": a[1], "total": a[2]} for k, a in sorted(agg.items())}
json.dump(res, open(os.path.join(OUT, "results.json"), "w"), indent=1)
for k, v in res.items():
    print(f"{k:18} compacks {v['compacks']:3}/{v['total']:<3} ({v['compacks'] / v['total']:.0%})")
tot = [sum(v[x] for v in res.values()) for x in ("compacks", "total")]
print(f"{'all':18} compacks {tot[0]}/{tot[1]} ({tot[0] / tot[1]:.0%})")
