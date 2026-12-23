# CrossDesk: agent instructions

This project's agent instructions and memory live in `.agent/`. Before any work, read in this order:

1. `.agent/instructions/01_ENGINEERING_STANDARD_FOR_AI_AGENTS.txt`
2. `.agent/instructions/02_PROJECT_ADDENDUM_CROSSDESK.txt`
3. `.agent/memory/PROJECT_CONTEXT.txt`
4. The latest entries of `.agent/memory/PROGRESS_LOG.txt`
5. The open items in `.agent/memory/TASK_TRACKER.txt` and `.agent/memory/OPEN_QUESTIONS.txt`
6. Before you write or debug code: `.agent/memory/LESSONS.txt`

Keep `.agent/memory/` updated while working. The rules live in `.agent/instructions/`, not in this file. What each file is for: `.agent/README.txt`.

Claude Code loads the first three through these lines:

@.agent/instructions/01_ENGINEERING_STANDARD_FOR_AI_AGENTS.txt
@.agent/instructions/02_PROJECT_ADDENDUM_CROSSDESK.txt
@.agent/memory/PROJECT_CONTEXT.txt
