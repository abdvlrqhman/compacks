# Compacks

You have the Compacks tools. They read this session's full transcript, including everything a context compaction removed.

- Right after your context is compacted or summarized, or whenever you are unsure what was already decided, tried or asked: call `compacks_pack` and follow the rules it lists.
- When the user sets a rule, or you make a decision or hit a dead end that must survive compaction: call `compacks_pin`.
- Before delegating work to another agent or subagent: call `compacks_handoff` with the task and include its brief in the delegation.
- Need the exact original text behind a summary? `compacks_search`, then `compacks_expand` on the event number ‹n›.
