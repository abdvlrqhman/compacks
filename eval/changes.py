"""Changed-decision benchmark: does the agent get the latest value after the user changes something?

Each synthetic session (Claude Code format, long, with noise) holds one change of one of these families. The old
statement is either pinned before the session (`pin`: the cross-session case) or said earlier in the same session
as a rule (`said`). Later in the session the user changes it. Controls check that look-alike but separate rules,
and questions, change nothing.

Scored on the pack (`compacks pack`, 4000 tokens) and, for pins, on what is stored after the Stop hook:
  correct   the new value is there and the old one is shown only as history ("was: …")
  flagged   both are shown, the old one marked "may be outdated"
  stale     the old value is shown as current
Controls: kept (both rules current), flagged (a false alarm, nothing lost), dropped (a separate rule retired).

The phrasings below were written for this benchmark and the rules were not tuned on them.
Run: python3 eval/changes.py [out_dir] [--bin path/to/compacks] [--sessions 60]
"""
import json, os, random, shutil, subprocess, sys

OUT = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else "/tmp/compacks-changes"
BIN = sys.argv[sys.argv.index("--bin") + 1] if "--bin" in sys.argv else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "release", "compacks")
N = int(sys.argv[sys.argv.index("--sessions") + 1]) if "--sessions" in sys.argv else 60

# family: (old statement, new statement, old needle, new needle). Needles are exact substrings.
CHANGES = {
    "value": [
        ("The API port is {n1}.", "The API port is {n2} now.", "port is {n1}", "port is {n2}"),
        ("Set the batch size to {n1}.", "Set the batch size to {n2}.", "batch size to {n1}", "batch size to {n2}"),
        ("Target Node {v1} for the build.", "Target Node {v2} for the build.", "Node {v1}", "Node {v2}"),
        ("The staging URL is https://stg{n1}.example.com", "The staging URL is https://stg{n2}.example.com now", "stg{n1}.example.com", "stg{n2}.example.com"),
    ],
    "same subject": [
        ("The database is {db1}.", "The database is {db2}.", "database is {db1}", "database is {db2}"),
        ("Deploy target: {env1}.", "Deploy target: {env2}.", "target: {env1}", "target: {env2}"),
        ("The release branch should be {br1}.", "The release branch should be {br2}.", "should be {br1}", "should be {br2}"),
    ],
    "names what it replaces": [
        ("Use {lib1} for HTTP calls.", "Use {lib2} instead of {lib1}.", "Use {lib1} for HTTP calls", "Use {lib2}"),
        ("Store sessions in {kv1}.", "We no longer use {kv1} for sessions, use {kv2}.", "sessions in {kv1}", "use {kv2}"),
        ("Format dates with {dt1}.", "Replace {dt1} with {dt2} for dates.", "dates with {dt1}", "with {dt2} for dates"),
    ],
    "reversed": [
        ("Deploy on Fridays.", "Don't deploy on Fridays.", "eploy on Fridays", "Don't deploy on Fridays"),
        ("Squash commits when merging.", "Do not squash commits when merging.", "quash commits when merging", "Do not squash commits"),
    ],
    "more detail": [
        ("Cache responses in {kv1}.", "Cache responses in {kv1} with a 10 minute TTL.", "Cache responses in {kv1}", "with a 10 minute TTL"),
    ],
    "one word, said as a change": [
        ("Use {pm1} for installs.", "Actually, use {pm2} for installs.", "Use {pm1} for installs", "use {pm2} for installs"),
        ("Write the docs in {lang1}.", "From now on write the docs in {lang2}.", "docs in {lang1}", "docs in {lang2}"),
    ],
    "arabic": [
        ("المنفذ: {n1}", "المنفذ: {n2}", "المنفذ: {n1}", "المنفذ: {n2}"),
        ("استخدم {db1} في التطوير", "استخدم {db2} بدل {db1}", "استخدم {db1} في", "استخدم {db2}"),
    ],
}
# A second set, written after the rules above were final and run once, untouched: the reported number.
HOLDOUT = {
    "value": [
        ("Timeout for the worker is {n1} seconds.", "Timeout for the worker is {n2} seconds.", "worker is {n1} seconds", "worker is {n2} seconds"),
        ("We pin Python {v1}.", "We pin Python {v2} now.", "Python {v1}", "Python {v2}"),
        ("Retries: {n1}", "Retries: {n2}", "Retries: {n1}", "Retries: {n2}"),
    ],
    "same subject": [
        ("Our CI provider is {ci1}.", "Our CI provider is {ci2}.", "provider is {ci1}", "provider is {ci2}"),
        ("The logging level should be {lv1}.", "The logging level should be {lv2}.", "should be {lv1}", "should be {lv2}"),
    ],
    "names what it replaces": [
        ("Run the jobs on {q1}.", "Switch from {q1} to {q2} for the jobs.", "jobs on {q1}", "to {q2} for the jobs"),
        ("Bundle with {bd1}.", "Go with {bd2} rather than {bd1} for bundling.", "Bundle with {bd1}", "Go with {bd2}"),
    ],
    "reversed": [
        ("Commit the lockfile.", "Never commit the lockfile.", "ommit the lockfile", "Never commit the lockfile"),
    ],
    "more detail": [
        ("Log every request.", "Log every request with its trace id.", "Log every request", "with its trace id"),
    ],
    "one word, said as a change": [
        ("Host the docs on {hs1}.", "Change of plan, host the docs on {hs2}.", "docs on {hs1}", "docs on {hs2}"),
    ],
    "arabic": [
        ("قاعدة البيانات: {db1}", "قاعدة البيانات: {db2}", "البيانات: {db1}", "البيانات: {db2}"),
    ],
}
# A third set, written after the fixes the holdout run led to, and run once: the number to quote now.
HOLDOUT2 = {
    "value": [
        ("Max upload size is {n1} MB.", "Max upload size is {n2} MB.", "size is {n1} MB", "size is {n2} MB"),
        ("Use Go {v1} for the service.", "Use Go {v2} for the service now.", "Go {v1}", "Go {v2}"),
        ("Rate limit = {n1} requests per minute.", "Rate limit = {n2} requests per minute.", "= {n1} requests", "= {n2} requests"),
    ],
    "same subject": [
        ("The main region is {env1}.", "The main region is {env2}.", "region is {env1}", "region is {env2}"),
        ("Our package manager is {pm1}.", "Our package manager is {pm2}.", "manager is {pm1}", "manager is {pm2}"),
    ],
    "names what it replaces": [
        ("Send the alerts to {ch1}.", "Send the alerts to {ch2} instead of {ch1}.", "alerts to {ch1}.", "alerts to {ch2}"),
        ("Track errors with {er1}.", "We're moving away from {er1}; track errors with {er2}.", "errors with {er1}.", "errors with {er2}"),
    ],
    "reversed": [
        ("Run the migrations automatically on deploy.", "Don't run the migrations automatically on deploy.", "un the migrations automatically", "Don't run the migrations"),
    ],
    "more detail": [
        ("Back up the database nightly.", "Back up the database nightly and keep 14 days.", "Back up the database nightly", "keep 14 days"),
    ],
    "one word, said as a change": [
        ("Name the branch feature/{br}.", "Actually name the branch fix/{br}.", "branch feature/{br}", "branch fix/{br}"),
    ],
    "arabic": [
        ("اللغة الافتراضية: {lang1}", "اللغة الافتراضية: {lang2}", "الافتراضية: {lang1}", "الافتراضية: {lang2}"),
    ],
}
# Shaped like an independent stress test's five styles (correction, btw lead-in, multi-word change, Arabic change,
# reversal); written before running and run once. The old statement is also said by the agent (`agent` mode).
STRESS = {
    "correction": [("Use tab width {n1}.", "Correction: tab width {n2}, not {n1}.", "tab width {n1}.", "tab width {n2}")],
    "btw lead-in": [("Going with {lib1} for the HTTP layer.", "btw use {lib2} instead of {lib1} for HTTP.", "with {lib1} for the HTTP", "use {lib2}")],
    "multi-word change": [("Deploy the API to {hs1}.", "Change of plan: deploy the API to {hs2}.", "API to {hs1}.", "API to {hs2}")],
    "arabic change": [("هنستخدم {lib1} في الطلبات.", "هنستخدم {lib2} بدل {lib1}.", "هنستخدم {lib1} في", "هنستخدم {lib2}")],
    "reversed": [("Cache the session tokens in memory.", "Actually, don't cache the session tokens in memory.", "ache the session tokens in memory", "don't cache the session tokens")],
}
# Held out for 0.6 (written before any 0.6 change to supersession, run once): the styles reported at 0.
H6 = {
    "deploy target": [("Deploy target is {env1}.", "We're deploying to {env2} now.", "target is {env1}", "deploying to {env2}")],
    "arabic override": [("استخدم {db1} للتخزين.", "لأ، خلي التخزين على {db2}.", "استخدم {db1}", "على {db2}")],
    "pin update": [("The release branch is {br1}.", "Release from {br2} from now on.", "branch is {br1}", "from {br2}")],
    "reversal": [("Enable caching for the API.", "Turn off caching for the API.", "Enable caching", "Turn off caching")],
    "reversal 2": [("Run the migrations on deploy.", "Stop running the migrations on deploy.", "Run the migrations", "Stop running the migrations")],
    "version bump": [("Node version: {v1}.", "Bump Node to {v2}.", "version: {v1}", "Node to {v2}")],
}
LEADS = {"dev": ["One change while you work: "], "holdout": ["Update: ", "btw ", "", "Change for the record: "],
         "holdout2": ["", "ok so ", "Small correction: ", "Heads up, ", "Note: "], "stress": [""], "h6": [""]}
# Look-alike statements that are separate rules (both must stay), and a question (changes nothing).
CONTROLS = [
    ("Never touch the auth module.", "Never touch the billing module.", "auth module", "billing module"),
    ("Always run {pm1} lint before committing.", "Always run the tests before pushing.", "lint before committing", "tests before pushing"),
    ("Keep the API docs in English.", "Keep the error messages short.", "docs in English", "messages short"),
    ("The API port is {n1}.", "Should the API port be {n2}?", "port is {n1}", None),
]
W = dict(n1=["3000", "8080", "500"], n2=["4000", "9090", "250"], v1=["20", "22"], v2=["24", "26"], db1=["Postgres", "MySQL"], db2=["SQLite", "CockroachDB"],
         env1=["staging", "eu-west"], env2=["production", "us-east"], br1=["release/1.x", "main"], br2=["release/2.x", "trunk"],
         lib1=["fetch", "axios"], lib2=["ky", "undici"], kv1=["Redis", "Memcached"], kv2=["Valkey", "DynamoDB"], dt1=["moment", "dayjs"], dt2=["date-fns", "Temporal"],
         pm1=["npm", "yarn"], pm2=["pnpm", "bun"], lang1=["English", "French"], lang2=["Arabic", "German"],
         ci1=["GitHub Actions", "CircleCI"], ci2=["Buildkite", "GitLab CI"], lv1=["debug", "info"], lv2=["warn", "error"], q1=["Sidekiq", "Celery"], q2=["Temporal", "RQ"],
         bd1=["webpack", "rollup"], bd2=["esbuild", "Vite"], hs1=["Netlify", "GitHub Pages"], hs2=["Cloudflare Pages", "Vercel"],
         ch1=["Slack", "email"], ch2=["PagerDuty", "Discord"], er1=["Sentry", "Rollbar"], er2=["Honeybadger", "Bugsnag"], br=["login", "export"])
SET = sys.argv[sys.argv.index("--set") + 1] if "--set" in sys.argv else "dev"

def fill(t, w):
    return t.format(**w) if t else None


def session(i, rng, cwd, old, new, where, lead):
    lines, n = [], [0]
    def row(kind, content):
        n[0] += 1
        lines.append({"type": kind, "uuid": f"c{i}-{n[0]}", "sessionId": f"change-{i:03d}", "cwd": cwd, "message": {"role": kind, "content": content}})
    def noise(k):
        for j in range(k):
            row("assistant", [{"type": "tool_use", "id": f"t{i}-{n[0]}", "name": "Read", "input": {"file_path": f"{cwd}/src/m{rng.randint(1, 40)}.ts"}}])
            row("user", [{"type": "tool_result", "tool_use_id": f"t{i}-{n[0] - 1}", "content": "x\n" * rng.randint(10, 80)}])
            if j % 7 == 0:
                row("user", rng.choice(["ok", "go on", "looks good", "continue"]))
    row("user", "Build the export feature in packages/core.")
    noise(rng.randint(15, 30))
    if where == "agent":
        row("assistant", [{"type": "text", "text": f"Checked the setup. {old} Continuing."}])
        noise(rng.randint(30, 60))
    if where == "said":
        row("user", f"Important, always remember this: {old}")
        noise(rng.randint(30, 60))
    row("user", f"{lead}{new}")
    noise(rng.randint(30, 60))
    row("user", "continue")
    return lines

def run(args, cwd, home, stdin=None):
    env = {**os.environ, "COMPACKS_HOME": home, "COMPACKS_NO_UPDATE": "1"}
    return subprocess.run([BIN] + args, cwd=cwd, env=env, capture_output=True, text=True, input=stdin).stdout

def judge(text, old_n, new_n):
    lines = text.splitlines()
    def history(k):  # a quoted message followed by Compacks' "changed later" note
        return k + 1 < len(lines) and "changed later" in lines[k + 1]
    def current(n, unless=None):  # shown, not as history (and not inside the new statement, for reversals)
        return any(n.lower() in l.lower() and "was:" not in l.lower().split(n.lower())[0][-200:] and "may be outdated" not in l
                   and not (unless and unless.lower() in l.lower()) and not history(k) for k, l in enumerate(lines))
    flagged = any(old_n.lower() in l.lower() and "may be outdated" in l for l in lines)
    new_ok = new_n is None or current(new_n)
    if current(old_n, new_n) and not flagged:
        return "stale"
    return "correct" if new_ok and not flagged else ("flagged" if flagged else "stale")

shutil.rmtree(OUT, ignore_errors=True)
os.makedirs(OUT)
rng = random.Random(11)
cases = [(fam, c) for fam, cs in {"dev": CHANGES, "holdout": HOLDOUT, "holdout2": HOLDOUT2, "stress": STRESS, "h6": H6}[SET].items() for c in cs] + [("control", c) for c in CONTROLS]
agg = {}
for i in range(N):
    fam, (old_t, new_t, old_n, new_n) = cases[i % len(cases)]
    modes = ["pin", "said", "agent"] if SET in ("stress", "h6") else ["pin", "said"]
    where = modes[(i // len(cases)) % len(modes)]
    w = {k: rng.choice(v) for k, v in W.items()}
    old, new, on, nn = fill(old_t, w), fill(new_t, w), fill(old_n, w), fill(new_n, w)
    cwd, home = os.path.join(OUT, f"cwd-{i:03d}"), os.path.join(OUT, f"home-{i:03d}")
    os.makedirs(cwd)
    if where == "pin":
        run(["pin", "decision", old], cwd, home)
    tr = os.path.join(cwd, "s.jsonl")
    lead = LEADS[SET][i % len(LEADS[SET])]
    open(tr, "w").write("\n".join(json.dumps(l) for l in session(i, rng, cwd, old, new, where, lead)) + "\n")
    pack = run(["pack", tr, "--budget", "4000"], cwd, home)
    stored = None
    if where == "pin":
        run(["hook"], cwd, home, json.dumps({"hook_event_name": "Stop", "transcript_path": tr, "cwd": cwd, "session_id": f"change-{i:03d}"}))
        stored = run(["pins"], cwd, home)
        stored += "\n" + run(["pack", tr, "--budget", "4000"], cwd, home)  # and the next turn's pack, built on the updated pin
    if fam == "control":
        # Both separate rules must stay current; for the question, the pinned value must stay current.
        a = "dropped" if not any(on.lower() in l.lower() and "was:" not in l.lower() for l in pack.splitlines()) else ("flagged" if any(on.lower() in l.lower() and "may be outdated" in l for l in pack.splitlines()) else "kept")
        b = None if stored is None else ("dropped" if on.lower() not in stored.lower() else "kept")
    else:
        a = judge(pack, on, nn)
        b = None if stored is None else judge(stored, on, nn)
    key = (fam, where)
    r = agg.setdefault(key, {"pack": {}, "stored": {}, "n": 0})
    r["n"] += 1
    r["pack"][a] = r["pack"].get(a, 0) + 1
    if b:
        r["stored"][b] = r["stored"].get(b, 0) + 1

res = [{"family": f, "where": wh, **v} for (f, wh), v in sorted(agg.items())]
json.dump({"set": SET, "results": res}, open(os.path.join(OUT, "results.json"), "w"), indent=1, ensure_ascii=False)
version = subprocess.run([BIN, "--version"], capture_output=True, text=True).stdout.strip()
print(version, SET)
for r in res:
    print(f"{r['family']:28} {r['where']:5} n={r['n']:2}  pack {r['pack']}  stored {r['stored'] or '-'}")
