"""DevDash's built-in compaction ledger vs Compacks, on the same 45 real compactions.

Runs DevDash's own code (apps/agent/src/ledger.ts: ledgerOf + render) on each transcript cut at the
compaction, in both of its modes (full, and the compact one it injects), and scores it on the same
facts as the other benchmarks.
Run: python3 eval/devdash_ledger.py /tmp/compacks-bench [/path/to/devdash]
"""
import glob, json, os, subprocess, sys, tempfile

D = sys.argv[1]
DEVDASH = sys.argv[2] if len(sys.argv) > 2 else "/srv/devdash/projects/devdash"
sys.argv = [sys.argv[0], D]
from methods import exact_kept  # noqa: E402

runner = os.path.join(tempfile.gettempdir(), "devdash-ledger.mts")
open(runner, "w").write(f"""import {{ ledgerOf, render }} from '{DEVDASH}/apps/agent/src/ledger.ts'
const [file, mode] = process.argv.slice(2)
process.stdout.write(render(await ledgerOf(file), [], {{ compact: mode === 'compact', owner: true }}).text)
""")
rows = []
for src in sorted(glob.glob(os.path.join(D, "windows", "*.src.json"))):
    wid = os.path.basename(src)[: -len(".src.json")]
    s = json.load(open(src))
    facts = json.load(open(os.path.join(D, "windows", wid + ".wfacts.json")))
    ours = open(os.path.join(D, "windows", wid + ".ours.txt")).read()
    with open(s["path"]) as f, tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as cut:
        for i, line in enumerate(f):
            if i >= s["line"]:
                break
            cut.write(line)
    rd = lambda n: open(os.path.join(D, "windows", f"{wid}.{n}.txt")).read()
    summary, ours800, repair = rd("summary"), rd("ours800"), rd("repair")
    score = lambda t: sum(exact_kept(x, t) for x in facts)
    row = {"window": wid, "facts": len(facts),
           "compacks": {"kept": score(ours), "tokens": len(ours) // 4},
           "compacks_800": {"kept": score(ours800), "tokens": len(ours800) // 4},
           "native": {"kept": score(summary), "tokens": len(summary) // 4},
           "native+compacks_repair": {"kept": score(summary + repair), "tokens": len(repair) // 4}}
    for mode in ("full", "compact"):
        out = subprocess.run(["node", "--experimental-strip-types", "--no-warnings", runner, cut.name, mode], capture_output=True, text=True, timeout=120).stdout
        row[f"devdash_{mode}"] = {"kept": score(out), "tokens": len(out) // 4}
        if mode == "compact":
            row["native+devdash_compact"] = {"kept": score(summary + out), "tokens": len(out) // 4}
    os.unlink(cut.name)
    rows.append(row)
json.dump(rows, open(os.path.join(D, "devdash_ledger.json"), "w"), indent=1)
F = sum(r["facts"] for r in rows)
for k in ("native", "compacks", "compacks_800", "devdash_full", "devdash_compact", "native+compacks_repair", "native+devdash_compact"):
    kept = sum(r[k]["kept"] for r in rows)
    toks = sorted(r[k]["tokens"] for r in rows)
    print(f"{k:24} kept {kept}/{F} ({kept / F:.1%})  median tokens {toks[len(toks) // 2]}")
