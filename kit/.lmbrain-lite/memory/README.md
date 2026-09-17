# Project Memory

Project Memory stores concise, evidence-backed facts about other local Git repositories that are useful to this project. Records are created by the lead through `lite_memory_remember`; the Project Memory page is read-only.

`README.md` is kit-owned. Everything else below `memory/`, including `projects/MEM-NNN-*.md`, is project-owned state and is never replaced by kit migration. A record is portable with the project, but its local path is only a machine-specific hint; the normalized remote identifies a repository when one is available.

The lead may remember an inspected repository when authorized work reaches it and produces a durable, relevant observation with an evidence path. It must not scan disks, guess, copy secrets, or modify the external checkout. Sub-agents report observations to the lead rather than writing memory.
