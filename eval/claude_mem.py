"""claude-mem vs Compacks on the same real sessions.

claude-mem stores LLM-written observations (title, facts, narrative, files) per tool use, plus session
summaries, and injects a short index of them at session start. Here we score the upper bound: ALL of
its stored text for a session, against the facts that session must keep (the same required facts
as the other benchmarks), exact and with the semantic judge from methods.py.

Run: python3 eval/claude_mem.py /tmp/compacks-bench [~/.claude-mem/claude-mem.db]
"""
import glob, json, os, sqlite3, subprocess, sys

D = sys.argv[1]
DB = sys.argv[2] if len(sys.argv) > 2 else os.path.expanduser("~/.claude-mem/claude-mem.db")
BIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "release", "compacks")
sys.argv = [sys.argv[0], D]
from methods import exact_kept, judge  # noqa: E402

con = sqlite3.connect(f"file:{DB}?mode=ro", uri=True)
rows = []
for content_id, memory_id in con.execute("select content_session_id, memory_session_id from sdk_sessions"):
    paths = glob.glob(os.path.expanduser(f"~/.claude/projects/*/{content_id}.jsonl"))
    if not paths or not memory_id:
        continue
    pack = json.loads(subprocess.run([BIN, "pack", paths[0], "--json", "--budget", "100000"], capture_output=True, text=True, env={**os.environ, "COMPACKS_HOME": "/tmp/compacks-eval-home"}).stdout)
    req = [i for i in pack["items"] if i["kind"] == "constraint" or i.get("source") == "pin" or i["kind"] == "goal"
           or (i["kind"] == "file" and any(w in (i.get("detail") or "") for w in ("edited", "written")))
           or (i["kind"] in ("error", "delegation", "task") and i.get("status", "active") == "active")]
    obs = con.execute("select coalesce(title,''), coalesce(subtitle,''), coalesce(facts,''), coalesce(narrative,''), coalesce(files_read,''), coalesce(files_modified,'') from observations where memory_session_id=?", (memory_id,)).fetchall()
    sums = con.execute("select coalesce(request,''), coalesce(investigated,''), coalesce(learned,''), coalesce(completed,''), coalesce(next_steps,''), coalesce(files_read,''), coalesce(files_edited,''), coalesce(notes,'') from session_summaries where memory_session_id=?", (memory_id,)).fetchall()
    memory = "\n".join(" ".join(r) for r in obs + sums)
    ours = subprocess.run([BIN, "pack", paths[0], "--budget", "4000"], capture_output=True, text=True, env={**os.environ, "COMPACKS_HOME": "/tmp/compacks-eval-home"}).stdout
    facts = [{"kind": i["kind"], "text": i["text"]} for i in req]
    cache = os.path.join(D, "methods", f"claude-mem-{content_id[:8]}")
    rows.append({
        "session": content_id[:8], "facts": len(facts), "observations": len(obs), "summaries": len(sums),
        "claude_mem": {"exact": sum(exact_kept(f, memory) for f in facts), "semantic": sum(judge(facts, memory, cache + ".judge.txt")) if memory else 0, "tokens": len(memory) // 4},
        "compacks": {"exact": sum(exact_kept(f, ours) for f in facts), "semantic": sum(judge(facts, ours, cache + ".compacks.judge.txt")), "tokens": len(ours) // 4},
    })
    print(rows[-1], flush=True)
json.dump(rows, open(os.path.join(D, "claude_mem.json"), "w"), indent=1)
