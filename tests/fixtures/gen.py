"""Writes the demo transcripts used by the tests, the screenshots and the eval:
one Claude Code session, one Codex session and one OpenAI-style message list, all telling the same
story (Stripe webhooks for a billing service) with planted facts a compaction must keep.
Run: python3 tests/fixtures/gen.py"""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
CWD = "/home/dev/acme"
SID = "5d0c6a52-9f1e-4c2b-8a77-3e1f0b9d2c41"

def claude():
    lines, n = [], [0]
    def row(kind, content, **extra):
        n[0] += 1
        r = {"type": kind, "uuid": f"u{n[0]:03d}", "sessionId": SID, "cwd": CWD, "gitBranch": extra.pop("branch", "main"),
             "timestamp": f"2026-12-18T10:{n[0]:02d}:00Z", "message": {"role": kind, "content": content}}
        r.update(extra)
        lines.append(r)
    tid = [0]
    def tool(name, inp, out, err=False, branch="main"):
        tid[0] += 1
        i = f"toolu_{tid[0]:02d}"
        row("assistant", [{"type": "tool_use", "id": i, "name": name, "input": inp}], branch=branch)
        row("user", [{"type": "tool_result", "tool_use_id": i, "content": out, "is_error": err}], branch=branch)
    say = lambda t, b="main": row("assistant", [{"type": "text", "text": t}], branch=b)
    user = lambda t, b="main": row("user", t, branch=b)

    user("Add Stripe webhooks to the billing service in services/billing. Use pnpm, never npm. "
         "Never edit migrations/0001_init.sql, it is shared with prod. Keep the public API backwards compatible.")
    say("Starting with the billing service layout.")
    tool("Read", {"file_path": f"{CWD}/services/billing/src/server.ts"}, "import express from 'express'\nconst app = express()\napp.use(express.json())\n...")
    tool("Read", {"file_path": f"{CWD}/services/billing/package.json"}, '{ "name": "billing", "scripts": { "test": "vitest" } }')
    tool("Bash", {"command": "cd services/billing && pnpm add stripe"}, "+ stripe 17.4.0")
    tool("Write", {"file_path": f"{CWD}/services/billing/src/webhooks.ts", "content": "export function handleWebhook() {}"}, "File created")
    tool("Edit", {"file_path": f"{CWD}/services/billing/src/server.ts", "old_string": "a", "new_string": "b"}, "File updated")
    tool("Bash", {"command": "cd services/billing && pnpm test"},
         "FAIL src/webhooks.test.ts > signature > rejects bad signature\nError: No signatures found matching the expected signature for payload\nExit code 1", err=True)
    say("The raw body is parsed by express.json() before verification, which breaks the signature check. "
        "Tried redis-mock for the idempotency store but it didn't work because it lacks SET NX PX. "
        "Decided to use an in-memory Map behind an IdempotencyStore interface instead.")
    tool("Edit", {"file_path": f"{CWD}/services/billing/src/server.ts", "old_string": "express.json()", "new_string": "express.raw({ type: 'application/json' })"}, "File updated")
    tool("Write", {"file_path": f"{CWD}/services/billing/src/idempotency.ts", "content": "export interface IdempotencyStore {}"}, "File created")
    tool("Bash", {"command": "cd services/billing && pnpm test"}, "Test Files  4 passed (4)\nTests  31 passed (31)")
    user("Also make sure webhook events are idempotent, store event ids for 24h. And don't log full card data, ever.")
    tool("Task", {"subagent_type": "general-purpose", "description": "Audit logging for card data",
                  "prompt": "Find every place services/billing logs request bodies or card fields."},
         "Found 2 places: src/logger.ts:41 logs req.body, src/routes/charge.ts:88 logs card.number.")
    tool("mcp__plugin_devdash_devdash__delegate_task", {"agent": "codex", "title": "Load-test the webhook endpoint",
                  "task": "Run k6 against POST /webhooks/stripe at 200 rps for 5 minutes and report p99."},
         json.dumps({"id": "7c1e2a90-4b3d-4f0e-9a61-2d8c5b7e1f03", "status": "started", "folder": "/home/dev/worktrees/acme/7c1e2a90"}))
    tool("TodoWrite", {"todos": [
        {"content": "Verify Stripe signatures on the raw body", "status": "completed"},
        {"content": "Idempotency store with 24h TTL", "status": "in_progress"},
        {"content": "Redact card data in src/logger.ts and src/routes/charge.ts", "status": "pending"},
        {"content": "Document the webhook endpoint in docs/billing.md", "status": "pending"}]}, "Todos updated")
    tool("Bash", {"command": "git checkout -b feat/stripe-webhooks"}, "Switched to a new branch 'feat/stripe-webhooks'")
    tool("Bash", {"command": "git commit -am 'Add Stripe webhook endpoint'"}, "[feat/stripe-webhooks 3f9c2d1] Add Stripe webhook endpoint\n 4 files changed", branch="feat/stripe-webhooks")
    tool("Bash", {"command": "cd services/billing && pnpm lint"}, "src/idempotency.ts:12:5  error  'ttl' is assigned a value but never used\nExit code 1", err=True, branch="feat/stripe-webhooks")
    tool("mcp__compacks__compacks_pin", {"kind": "decision", "text": "Idempotency store: in-memory Map behind IdempotencyStore; Redis in prod",
                  "why": "redis-mock lacks SET NX PX"}, "pinned", branch="feat/stripe-webhooks")
    # The harness compacts here, with a typical lossy summary.
    n[0] += 1
    lines.append({"type": "user", "uuid": f"u{n[0]:03d}", "sessionId": SID, "cwd": CWD, "gitBranch": "feat/stripe-webhooks", "isCompactSummary": True,
                  "message": {"role": "user", "content": "This session is being continued from a previous conversation. Summary: We added Stripe webhooks to the "
                              "billing service. Created webhooks.ts and updated server.ts to verify signatures. Tests pass. Next: idempotency."}})
    user("great, continue", b="feat/stripe-webhooks")
    return "\n".join(json.dumps(l) for l in lines) + "\n"

def codex():
    out = [{"type": "session_meta", "payload": {"id": SID, "cwd": CWD, "git": {"branch": "main"}}}]
    item = lambda p: out.append({"type": "response_item", "payload": p})
    msg = lambda role, t: item({"type": "message", "role": role, "content": [{"type": "input_text" if role == "user" else "output_text", "text": t}]})
    msg("user", "<environment_context>cwd: /home/dev/acme</environment_context>")
    msg("user", "Add Stripe webhooks to services/billing. Use pnpm, never npm. Never edit migrations/0001_init.sql.")
    item({"type": "function_call", "name": "shell", "call_id": "c1", "arguments": json.dumps({"command": ["bash", "-lc", "pnpm test"]})})
    item({"type": "function_call_output", "call_id": "c1", "output": json.dumps({"output": "Error: No signatures found matching the expected signature", "metadata": {"exit_code": 1}})})
    item({"type": "custom_tool_call", "name": "apply_patch", "call_id": "c2",
          "input": "*** Begin Patch\n*** Update File: services/billing/src/server.ts\n@@\n-app.use(express.json())\n+app.use(express.raw())\n*** Add File: services/billing/src/idempotency.ts\n+export {}\n*** End Patch"})
    item({"type": "custom_tool_call_output", "call_id": "c2", "output": "Success"})
    item({"type": "function_call", "name": "shell", "call_id": "c3", "arguments": json.dumps({"command": ["bash", "-lc", "pnpm test"]})})
    item({"type": "function_call_output", "call_id": "c3", "output": json.dumps({"output": "Tests 31 passed", "metadata": {"exit_code": 0}})})
    item({"type": "function_call", "name": "update_plan", "call_id": "c4", "arguments": json.dumps({"plan": [
        {"step": "Verify signatures", "status": "completed"}, {"step": "Idempotency store with 24h TTL", "status": "in_progress"}]})})
    out.append({"type": "compacted", "payload": {"message": "Added webhooks; tests pass."}})
    msg("assistant", "Signature verification works now; the idempotency store is next.")
    return "\n".join(json.dumps(l) for l in out) + "\n"

def messages():
    return json.dumps([
        {"role": "system", "content": "You are a coding agent."},
        {"role": "user", "content": "Add Stripe webhooks to services/billing. Use pnpm, never npm."},
        {"role": "assistant", "content": None, "tool_calls": [{"id": "t1", "type": "function", "function": {"name": "write_file",
            "arguments": json.dumps({"path": "services/billing/src/webhooks.ts", "content": "..."})}}]},
        {"role": "tool", "tool_call_id": "t1", "content": "ok"},
        {"role": "assistant", "content": "Created the webhook handler. Going with express.raw() for signature checks."},
    ], indent=1) + "\n"

for name, body in [("claude.jsonl", claude()), ("codex.jsonl", codex()), ("messages.json", messages())]:
    with open(os.path.join(HERE, name), "w") as f:
        f.write(body)
    print("wrote", name)
