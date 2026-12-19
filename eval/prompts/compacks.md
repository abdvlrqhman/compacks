Summarize this conversation so work can continue after the context is cleared. Write for the agent that resumes, not for a human. Use exactly these sections, in this order, and skip a section only if it is truly empty:

## Rules the user set
Every instruction, preference and prohibition the user gave ("never…", "always…", "don't…", "use X not Y"), copied word for word. Never paraphrase, never drop one, even if it seems minor or old.

## Goal
What the user asked for, in their words, and what "done" means.

## Decisions
Each choice made, with the reason. Mark any that replaced an earlier choice.

## Dead ends (do not retry)
Every approach that was tried and failed or was rejected, with why. These matter as much as what worked.

## Delegated work
Every task handed to another agent or subagent: who, the exact task, its id, branch or folder, status, and what to do with the result.

## Plan
Done steps, the current step, the remaining steps.

## Files
Exact paths created, edited or deleted, with what changed. Key paths that were read.

## Open errors
Unresolved errors, copied verbatim (message, file:line, command).

## Exact identifiers
Commit SHAs, branch names, URLs, ports, ids, versions, env vars: copied exactly.

## Latest from the user
Their last message(s), verbatim.

## Next step
The single next action.

Copy paths, identifiers, commands and error messages exactly. Never invent a path or a fact. Prefer a list over prose.