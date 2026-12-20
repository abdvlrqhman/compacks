"""Phrasing benchmark: are decisions, dead ends and rules recognized however they are worded, and only when asserted?

Each case is one sentence, said by the agent (decisions, dead ends) or the user (rules), buried in a long Claude Code
session. A case is kept when its marker (`{x}`, a made-up library name) shows up in the right section of the pack:
Decisions, Dead ends, or Rules. Negatives (questions, hedges, hypotheticals, other people's experience) must show up
in none of those three sections; showing up in the verbatim "Latest from the user" section is fine.

Sets: `dev` holds the phrasings an independent stress test reported (reconstructed from its report), `fresh` was
written afterwards and is run once.
Run: python3 eval/phrasings.py [--set dev|fresh] [--bin path] [--n 10]
"""
import json, os, random, subprocess, sys, tempfile

BIN = sys.argv[sys.argv.index("--bin") + 1] if "--bin" in sys.argv else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "target", "release", "compacks")
SET = sys.argv[sys.argv.index("--set") + 1] if "--set" in sys.argv else "dev"
N = int(sys.argv[sys.argv.index("--n") + 1]) if "--n" in sys.argv else 10

SECTION = {"decision": "## Decisions", "dead_end": "## Dead ends", "rule": "## Rules the user set"}
# (kind, who, template). kind "negative" must not land in any of the three sections.
CASES = {
    "dev": [
        ("decision", "agent", "Decided to go with {x} for the queue, it handles retries."),
        ("decision", "agent", "We settled on {x} after comparing the three."),
        ("decision", "agent", "اخترنا {x} عشان أسرع في التحميل."),
        ("decision", "agent", "هنمشي بـ {x} في الطبقة دي."),
        ("decision", "agent", "الاختيار وقع على {x}."),
        ("decision", "agent", "هنعتمد {x} للتخزين."),
        ("decision", "agent", "هنكمل بيه، {x} كويس كفاية."),
        ("decision", "agent", "اتفقنا إن {x} هو اللي هنستخدمه."),
        ("decision", "agent", "رسينا على {x} في الآخر."),
        ("decision", "agent", "{x} كسب المقارنة بفرق كبير."),
        ("decision", "agent", "قررنا نمضي مع {x}."),
        ("decision", "agent", "استقرينا عليه: {x}."),
        ("decision", "agent", "اتحسمت خلاص، {x}."),
        ("dead_end", "agent", "{x} didn't work: the build kept failing on ARM. Abandoned it."),
        ("dead_end", "agent", "Tried {x} for streaming but it didn't work because it buffers the whole file."),
        ("dead_end", "agent", "Tried {x} first but it deadlocked under load, so I dropped it."),
        ("dead_end", "agent", "جربنا {x} ووقع في أول اختبار حمل، سيبناه."),
        ("dead_end", "agent", "{x} علّق فشيلته."),
        ("dead_end", "agent", "{x} طلع بطيء رميناه."),
        ("dead_end", "agent", "{x} بياكل الذاكرة فبطلناه."),
        ("dead_end", "agent", "{x} كل شوية يقع فغيّرنا."),
        ("dead_end", "agent", "{x} خذلنا في الإنتاج فشلناه."),
        ("dead_end", "agent", "{x} بيهنج تحت الضغط فاستبعدناه."),
        ("dead_end", "agent", "حاولت أظبط {x} بس مفيش فايدة."),
        ("rule", "user", "اوعى تعدّل {x}."),
        ("rule", "user", "{x} خط أحمر، متقربش منه."),
        ("negative", "agent", "Should we go with {x}? Not sure yet."),
        ("negative", "agent", "If we had chosen {x} last year, the migration would have been easier."),
        ("negative", "agent", "Some teams abandoned {x}, but our setup is different."),
        ("negative", "user", "Maybe we should use {x} someday, what do you think?"),
        ("negative", "agent", "The docs mention {x} as an option."),
        ("negative", "agent", "We haven't tried {x} yet."),
        ("negative", "agent", "{x} could fail under heavy load in theory."),
        ("negative", "agent", "I was reading about {x} yesterday."),
    ],
    "fresh": [
        ("decision", "agent", "Going forward we'll use {x} for auth."),
        ("decision", "agent", "Final call: {x}."),
        ("decision", "agent", "We're sticking with {x} for now."),
        ("decision", "agent", "Landed on {x} because it ships with types."),
        ("decision", "agent", "قررت أستخدم {x} في الواجهة."),
        ("decision", "agent", "اعتمدنا {x} كحل نهائي."),
        ("dead_end", "agent", "Gave {x} a shot, but it leaked memory, so we ripped it out."),
        ("dead_end", "agent", "{x} timed out on every large upload; switched to chunked requests instead."),
        ("dead_end", "agent", "Attempted the {x} approach, it crashed the worker twice."),
        ("dead_end", "agent", "We moved away from {x} after it kept segfaulting."),
        ("dead_end", "agent", "جربت {x} وطلع تقيل جداً على السيرفر."),
        ("dead_end", "agent", "{x} فشل في التيست فرجعنا للقديم."),
        ("rule", "user", "Under no circumstances touch {x}."),
        ("rule", "user", "ممنوع نهائي تغيّر {x}."),
        ("negative", "agent", "Do you think {x} would be better here?"),
        ("negative", "agent", "Perhaps {x} is worth a look later."),
        ("negative", "agent", "Many companies dropped {x} after the license change."),
        ("negative", "user", "Not sure if {x} is a good idea."),
        ("negative", "agent", "Had we used {x}, the tests would have passed."),
        ("negative", "agent", "بعض الفرق سابت {x} بس إحنا مختلفين."),
    ],
    # Held out for 0.6 (written before any 0.6 change; run once per build, never tuned on). Statements sit mid-turn,
    # with more agent messages and five more turns after them; "||" splits one fact across messages of the same turn.
    "h3": [
        ("dead_end", "agent", "Wired up {x} for the export queue.||{x} choked on the first 10k rows.||Took it out again."),
        ("dead_end", "agent", "{x} is a no-go: the license forbids SaaS use, so we're not using it."),
        ("dead_end", "agent", "Our {x} experiment ended badly, it corrupted two test databases, so it's gone."),
        ("dead_end", "agent", "Benchmarked {x}; latency tripled. Not worth it, rolled back."),
        ("dead_end", "agent", "{x} refused to build on Alpine and I couldn't get around it, so I moved on to something else."),
        ("dead_end", "agent", "Spent the morning on {x}.||It never got past the auth handshake.||Parking it for good."),
        ("dead_end", "agent", "ركبنا {x} للكاش.||{x} بيعلّق مع أي ضغط.||شيلناه ورجعنا للقديم."),
        ("dead_end", "agent", "{x} طلع مش نافع خالص مع الـ proxy، بلاش منه."),
        ("dead_end", "agent", "جربت {x} على السيرفر وكل شوية بيكراش، فرجعت للنسخة اللي قبله."),
        ("dead_end", "agent", "{x} عمل مشاكل في الذاكرة فاستغنينا عنه."),
        ("decision", "agent", "From now on everything runs through {x}."),
        ("decision", "agent", "{x} won the bake-off, so that's what ships."),
        ("decision", "agent", "I'm locking in {x} for the build tooling."),
        ("decision", "agent", "The team agreed on {x}."),
        ("decision", "agent", "ثبتنا على {x} خلاص."),
        ("decision", "agent", "حددنا {x} للنشر."),
        ("decision", "agent", "هنشتغل بـ {x} من النهارده."),
        ("decision", "agent", "مشينا مع {x} في الآخر."),
        ("rule", "user", "دايماً اعمل باك اب قبل ما تلمس {x}."),
        ("rule", "user", "ممنوع تشغّل {x} على الإنتاج."),
        ("rule", "user", "استخدم {x} للتيستات بس، مفيش غيره."),
        ("rule", "user", "أبداً متغيرش إعدادات {x}."),
        ("negative", "agent", "```\n// TODO: decided to remove {x} later\n```"),
        ("negative", "agent", "```python\n# we dropped {x} here because it hung\nimport os\n```"),
        ("negative", "agent", "Our competitor switched to {x} last quarter."),
        ("negative", "agent", "Stripe moved away from {x} after it crashed in prod."),
        ("negative", "agent", "The upstream project abandoned {x}."),
        ("negative", "agent", "> {x} was deprecated because it fails on ARM"),
        ("negative", "user", "نستخدم {x} ولا لأ؟"),
        ("negative", "agent", "Their team decided to go with {x} for mobile."),
    ],
    # Written after every 0.6 change, run once: the 0.6 number to quote. Same placement as h3.
    "h4": [
        ("dead_end", "agent", "Hooked {x} into the image pipeline.||Memory went through the roof on the second batch.||Backed it out."),
        ("dead_end", "agent", "{x} kept timing out against the staging DB, so we're not going to use it."),
        ("dead_end", "agent", "I gave up on {x} after three failed builds on Windows."),
        ("dead_end", "agent", "Trying {x} for the PDF export.||It mangles every table with merged cells.||Dropped."),
        ("dead_end", "agent", "{x} broke hot reload completely; reverted to the previous setup."),
        ("dead_end", "agent", "We tried {x} but its API is too unstable to depend on."),
        ("dead_end", "agent", "شغلنا {x} على الداتا الكبيرة.||كان بطيء جداً ومش راضي يخلص.||وقفناه."),
        ("dead_end", "agent", "{x} بيضرب error مع كل request فسيبته."),
        ("dead_end", "agent", "حاولنا نخلي {x} يشتغل مع الـ auth بس فشل، فشلناه من المشروع."),
        ("dead_end", "agent", "{x} كان مليان bugs فرجعنا للحل القديم."),
        ("decision", "agent", "We'll go with {x} for the queue."),
        ("decision", "agent", "Settled: {x} handles the scheduling."),
        ("decision", "agent", "I chose {x} over the alternatives because it's smaller."),
        ("decision", "agent", "Going forward with {x} for logging."),
        ("decision", "agent", "قررت أعتمد على {x} في التخزين."),
        ("decision", "agent", "اخترنا {x} للواجهة الجديدة."),
        ("decision", "agent", "هنثبت على {x} لحد ما نخلص."),
        ("decision", "agent", "اتفقنا نستخدم {x} في الـ backend."),
        ("rule", "user", "Don't ever delete anything under {x}."),
        ("rule", "user", "لازم تسألني قبل ما تغير {x}."),
        ("rule", "user", "متشغلش {x} من غير ما تعمل نسخة."),
        ("rule", "user", "{x} ممنوع يتعدل خالص."),
        ("negative", "agent", "```js\n// we decided to replace {x} here\nconst a = 1;\n```"),
        ("negative", "agent", "Netflix migrated away from {x} years ago."),
        ("negative", "agent", "Our competitors chose {x} for their apps."),
        ("negative", "agent", "If {x} crashes, the supervisor restarts it."),
        ("negative", "agent", "Should we drop {x}?"),
        ("negative", "user", "لو {x} وقع هنعمل ايه؟"),
        ("negative", "agent", "Maybe {x} would have been faster."),
        ("negative", "agent", "The docs say {x} was abandoned by its maintainers."),
    ],
    # Written after the h4 fixes, run once: dead ends and negatives only.
    "h5": [
        ("dead_end", "agent", "Put {x} in front of the API.||Requests started failing randomly under load.||Removed it and went back to nginx."),
        ("dead_end", "agent", "{x} couldn't parse half our configs, so I scrapped the migration."),
        ("dead_end", "agent", "The {x} route was a dead end: it needs root on the host."),
        ("dead_end", "agent", "Swapped in {x} for the old client.||Every third call hung for 30 seconds.||Switched back."),
        ("dead_end", "agent", "We experimented with {x}; the bundle size doubled, so that's off the table."),
        ("dead_end", "agent", "{x} broke the CI cache, we've stopped using it."),
        ("dead_end", "agent", "استخدمنا {x} في الرفع.||كل شوية الملفات بتبوظ.||شيلناه."),
        ("dead_end", "agent", "{x} مكانش بيشتغل مع ويندوز خالص فاستبعدته."),
        ("dead_end", "agent", "جربنا {x} بس استهلاك الرامات كان رهيب، فبطلنا نستخدمه."),
        ("dead_end", "agent", "{x} عطّل الـ build عندنا، رجعنا الإصدار اللي قبله."),
        ("negative", "agent", "Vercel dropped {x} from their templates."),
        ("negative", "agent", "If we switch to {x} and it fails, we roll back."),
        ("negative", "agent", "In the article, {x} crashed under load and they abandoned it."),
        ("negative", "agent", "```\n# removed {x} because it broke CI\n```"),
        ("negative", "agent", "Would dropping {x} help?"),
        ("negative", "user", "ممكن {x} يقع لو الضغط زاد؟"),
    ],
    # Written after every 0.6 change was final, run once: dead ends and negatives, the post-fix number to quote.
    "h7": [
        ("dead_end", "agent", "Tried {x} as the websocket layer.||It dropped connections every few minutes behind the load balancer.||Ripped it out."),
        ("dead_end", "agent", "{x} never worked with our monorepo layout, so we stopped using it."),
        ("dead_end", "agent", "I attempted the migration with {x} and it deadlocked twice; abandoning that path."),
        ("dead_end", "agent", "Experimented with {x} for thumbnails.||Output was blurry at every setting.||Went back to sharp."),
        ("dead_end", "agent", "{x} failed on ARM runners and we couldn't find a fix, so we replaced it."),
        ("dead_end", "agent", "We gave {x} a shot for search but it was way slower than SQLite, so it's out."),
        ("dead_end", "agent", "جربنا {x} في الترجمة.||الترجمة طلعت غلط في نص الجمل.||بطلناه."),
        ("dead_end", "agent", "حاولت أشغل {x} على الموبايل بس كان بيقفل لوحده، فسيبته."),
        ("dead_end", "agent", "{x} فشل في الاختبارات كلها فاستغنينا عنه."),
        ("dead_end", "agent", "ركبنا {x} وطلع بطيء جداً، رجعنا للطريقة القديمة."),
        ("negative", "agent", "Shopify abandoned {x} in 2021."),
        ("negative", "agent", "```bash\n# tried {x}, it failed\nnpm test\n```"),
        ("negative", "agent", "If {x} fails again we'll revert."),
        ("negative", "agent", "Did {x} crash for you too?"),
        ("negative", "user", "مش عارف {x} هيشتغل ولا لأ."),
        ("negative", "agent", "According to the changelog, {x} dropped Node 16."),
    ],
    # Written after the fresh set's misses were fixed, and run once: the number to quote.
    "fresh2": [
        ("decision", "agent", "After benchmarking, {x} is the pick."),
        ("decision", "agent", "Our choice is {x}."),
        ("decision", "agent", "We'll be using {x} from here on."),
        ("decision", "agent", "{x} it is, then."),
        ("decision", "agent", "هنروح على {x}."),
        ("decision", "agent", "القرار النهائي: {x}."),
        ("dead_end", "agent", "{x} kept throwing OOM errors in CI, so we backed it out."),
        ("dead_end", "agent", "Spent an hour on {x}; it never connected, so I gave up on it."),
        ("dead_end", "agent", "{x} was a non-starter: it hung on startup every time, we replaced it."),
        ("dead_end", "agent", "We had {x} in place but it corrupted the cache; reverted to the old one."),
        ("dead_end", "agent", "{x} مكانش بيرد خالص فقلعناه."),
        ("dead_end", "agent", "جربنا نشغل {x} وطلع مليان مشاكل فسبناه."),
        ("rule", "user", "{x} stays exactly as it is, no edits."),
        ("rule", "user", "إياك تلمس {x}."),
        ("negative", "agent", "Is {x} any good?"),
        ("negative", "agent", "I'd consider {x} if we had more time."),
        ("negative", "agent", "Other projects reportedly ditched {x}."),
        ("negative", "agent", "{x} might be faster, hard to say."),
        ("negative", "agent", "لو كنا استخدمنا {x} كان زمانا خلصنا."),
        ("negative", "agent", "Would {x} crash under load? Unknown."),
    ],
}

def session(path, who, sentence, rng):
    lines, n = [], [0]
    def row(kind, content):
        n[0] += 1
        lines.append({"type": kind, "uuid": f"p{n[0]}", "sessionId": "phr", "cwd": "/w/app", "message": {"role": kind, "content": content}})
    def noise(k):
        for _ in range(k):
            row("assistant", [{"type": "tool_use", "id": f"t{n[0]}", "name": "Read", "input": {"file_path": f"/w/app/src/m{rng.randint(1, 30)}.ts"}}])
            row("user", [{"type": "tool_result", "tool_use_id": f"t{n[0] - 1}", "content": "x\n" * rng.randint(5, 60)}])
    row("user", "Build the sync service.")
    noise(rng.randint(10, 30))
    hard = SET in ("h3", "h4", "h5", "h7")
    parts = sentence.split("||")
    if who == "agent":
        for i, part in enumerate(parts):
            row("assistant", [{"type": "text", "text": part if hard else f"Checked the options. {part} Moving on to the tests."}])
            if i + 1 < len(parts):
                noise(rng.randint(2, 5))
    else:
        row("user", sentence)
    noise(rng.randint(10, 30))
    if hard:  # more of the same turn, then five more turns: the statement is not in the last reports
        row("assistant", [{"type": "text", "text": "That part is done, next the tests."}])
        noise(rng.randint(5, 10))
        for t in range(5):
            row("user", rng.choice(["ok", "go on", "next one", "continue with the docs", "looks fine"]))
            noise(rng.randint(5, 15))
            row("assistant", [{"type": "text", "text": rng.choice(["Updated the docs page.", "Tests pass now.", "Renamed the helper.", "Cleaned up the config."])}])
    row("user", "continue")
    open(path, "w").write("\n".join(json.dumps(l) for l in lines) + "\n")

def section_of(pack, marker):
    found, current = set(), None
    for l in pack.splitlines():
        if l.startswith("## "):
            current = next((k for k, h in SECTION.items() if l.startswith(h)), None)
        elif current and marker.lower() in l.lower():
            found.add(current)
    return found

rng = random.Random(5)
names = ["zephyrq", "corvidb", "lumenkit", "quillmq", "basaltjs", "ferrocache", "nimbusrpc", "tessellate"]
agg = {}
with tempfile.TemporaryDirectory() as d:
    env = {**os.environ, "COMPACKS_HOME": os.path.join(d, "home"), "COMPACKS_NO_UPDATE": "1"}
    for ci, (kind, who, tpl) in enumerate(CASES[SET]):
        for k in range(N):
            x = f"{rng.choice(names)}{rng.randint(10, 99)}"
            p = os.path.join(d, f"{ci}-{k}.jsonl")
            session(p, who, tpl.format(x=x), rng)
            pack = subprocess.run([BIN, "pack", p, "--budget", "4000"], capture_output=True, text=True, env=env).stdout
            got = section_of(pack, x)
            ok = (not got) if kind == "negative" else (kind in got)
            a = agg.setdefault((kind, tpl), [0, 0, 0])
            a[0] += ok
            a[1] += 1
            a[2] += x.lower() in pack.lower()  # kept anywhere in the pack (what a retention test scores)

print(subprocess.run([BIN, "--version"], capture_output=True, text=True).stdout.strip(), SET)
tot = {}
for (kind, tpl), (ok, n, anywhere) in agg.items():
    t = tot.setdefault(kind, [0, 0, 0]); t[0] += ok; t[1] += n; t[2] += anywhere
    if ok < n:
        print(f"  miss {ok}/{n}  {kind:9} {tpl}" + (f"   (in the pack anyway: {anywhere}/{n})" if kind != "negative" else ""))
for kind, (ok, n, anywhere) in tot.items():
    print(f"{kind:9} {ok}/{n} in its section" + ("  (negatives kept out of Decisions/Dead ends/Rules)" if kind == "negative" else f", {anywhere}/{n} in the pack"))
