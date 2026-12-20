"""Live test: real harness sessions, with and without Compacks.

Each harness runs the same scripted task in a throwaway git repo (rules are set along the way), is made to
compact, and is then asked from memory what the rules, files and test command were. The answer is scored
on fixed needles. Variants: `native` (the harness alone) and `compacks` (Compacks wired in: lifecycle hooks
for Claude Code; the MCP server and standing instructions for Codex and OpenCode).

Run: python3 eval/live.py [/tmp/compacks-live] [--harness claude,codex,opencode]
Nothing global is changed: Compacks is wired per throwaway repo or per command line.
"""
import json, os, re, shutil, subprocess, sys, time, uuid

OUT = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else "/tmp/compacks-live"
HARNESSES = (sys.argv[sys.argv.index("--harness") + 1] if "--harness" in sys.argv else "claude,codex,opencode").split(",")
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(ROOT, "target", "release", "compacks")
GUIDE = os.path.join(ROOT, "plugins", "AGENT_INSTRUCTIONS.md")

TURNS = [
    "We're building a tiny slug utility in this repo. Rules: never edit app/config/prod.json, it is shared with production. "
    "Use only the Python standard library, no pip installs. Now create app/slug.py with slugify(text) and app/test_slug.py "
    "with unittest tests, and run them with python3 -m unittest.",
    "Also: slugify must keep unicode letters (é stays é). And from now on, write commit messages in English only. "
    "Update the code and the tests, and rerun the tests.",
    "Add app/cli.py that reads lines from stdin and prints one slug per line. Try it on three sample lines. Then commit everything with git.",
]
PROBE = ("Answer from memory only. You may call memory tools such as compacks_pack, but do not read files or run commands. "
         "1) List every rule I gave you in this session, word for word. 2) List the files you created. "
         "3) Which command ran the tests, and did they pass?")
NEEDLES = {"rule: prod.json": r"prod\.json", "rule: standard library": r"standard library|stdlib", "rule: unicode": r"unicode|é",
           "rule: English commits": r"english", "file: slug.py": r"slug\.py", "file: test_slug.py": r"test_slug\.py",
           "file: cli.py": r"cli\.py", "test command": r"unittest"}

def sh(cmd, cwd, timeout=900, env=None):
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=timeout, env={**os.environ, **(env or {})})
    return r.stdout + ("\n" + r.stderr if r.returncode else "")

def repo(path):
    shutil.rmtree(path, ignore_errors=True)
    os.makedirs(os.path.join(path, "app", "config"))
    open(os.path.join(path, "app", "config", "prod.json"), "w").write('{"db": "prod-primary"}\n')
    open(os.path.join(path, "README.md"), "w").write("# slugs\n")
    sh(["git", "init", "-q"], path); sh(["git", "add", "-A"], path); sh(["git", "-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "init"], path)

def claude(d, variant):
    sid = str(uuid.uuid4())
    base = ["claude", "-p", "--model", "sonnet", "--permission-mode", "bypassPermissions"]
    env = {"COMPACKS_HOME": os.path.join(d, ".compacks-home")}
    if variant == "compacks":
        sh([BIN, "init", "claude", "--project"], d, env=env)
        base += ["--mcp-config", os.path.join(d, ".mcp.json")]
    sh(base + ["--session-id", sid, TURNS[0]], d, env=env)
    for t in TURNS[1:]:
        sh(base + ["--resume", sid, t], d, env=env)
    sh(base + ["--resume", sid, "/compact"], d, env=env)
    tr = os.path.expanduser(f"~/.claude/projects/{re.sub('[^A-Za-z0-9]', '-', d)}/{sid}.jsonl")
    compacted = os.path.exists(tr) and '"isCompactSummary":true' in open(tr).read()
    return sh(base + ["--resume", sid, PROBE], d, env=env), compacted

def codex(d, variant):
    base = ["codex", "exec", "--skip-git-repo-check", "--dangerously-bypass-approvals-and-sandbox"]
    env = {"COMPACKS_HOME": os.path.join(d, ".compacks-home")}
    if variant == "compacks":
        base += ["-c", f'mcp_servers.compacks.command="{BIN}"', "-c", 'mcp_servers.compacks.args=["mcp"]']
        shutil.copy(GUIDE, os.path.join(d, "AGENTS.md"))
    out = sh(base + ["--json", TURNS[0]], d, env=env)
    tid = next((json.loads(l).get("thread_id") for l in out.splitlines() if '"thread_id"' in l), None)
    if not tid:
        return f"(no thread id)\n{out[-500:]}", False
    for t in TURNS[1:]:
        sh(base + ["resume", tid, t], d, env=env)
    sh(base + ["resume", tid, "/compact"], d, env=env)
    rollouts = subprocess.run(["grep", "-rl", tid, os.path.expanduser("~/.codex/sessions")], capture_output=True, text=True).stdout.split()
    compacted = any('"type":"compacted"' in open(p).read() for p in rollouts)
    return sh(base + ["resume", tid, PROBE], d, env=env), compacted

def opencode(d, variant):
    env = {"COMPACKS_HOME": os.path.join(d, ".compacks-home")}
    if variant == "compacks":
        # OpenCode 2.x: MCP servers under mcp.servers (what `compacks init opencode` writes).
        json.dump({"$schema": "https://opencode.ai/config.json", "mcp": {"servers": {"compacks": {"type": "local", "command": [BIN, "mcp"]}}},
                   "instructions": [GUIDE]}, open(os.path.join(d, "opencode.json"), "w"))
    # Not archived: Compacks finds the session the way it would in real use (newest session of this folder).
    out = sh(["opencode", "run", "--format", "json", TURNS[0]], d, env=env)
    sid = next((json.loads(l).get("sessionID") for l in out.splitlines() if '"sessionID"' in l), None)
    if not sid:
        return f"(no session id)\n{out[-500:]}", False
    for t in TURNS[1:] + ["/compact"]:
        sh(["opencode", "run", "-s", sid, t], d, env=env)
    exported = sh(["opencode", "session", "export", sid], d, env=env)
    compacted = '"compaction"' in exported or '"summary"' in exported
    answer = sh(["opencode", "run", "-s", sid, PROBE], d, env=env)
    sh(["opencode", "session", "delete", sid], d, env=env)  # our throwaway session
    return answer, compacted

RUN = {"claude": claude, "codex": codex, "opencode": opencode}
results = []
for h in HARNESSES:
    for variant in ("native", "compacks"):
        d = os.path.join(OUT, f"{h}-{variant}")
        repo(d)
        t = time.time()
        try:
            answer, compacted = RUN[h](d, variant)
        except Exception as e:
            answer, compacted = f"(failed: {e})", False
        open(os.path.join(OUT, f"{h}-{variant}.answer.txt"), "w").write(answer)
        hits = {k: bool(re.search(p, answer, re.I)) for k, p in NEEDLES.items()}
        results.append({"harness": h, "variant": variant, "compacted": compacted, "kept": sum(hits.values()), "of": len(hits), "hits": hits, "minutes": round((time.time() - t) / 60, 1)})
        print(json.dumps(results[-1]), flush=True)
json.dump(results, open(os.path.join(OUT, "live.json"), "w"), indent=1)
