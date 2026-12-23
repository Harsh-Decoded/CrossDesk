CROSSDESK: AGENT INSTRUCTIONS AND PROJECT MEMORY

This folder holds what an AI agent or a new person needs to continue the work. Any tool can
read it. The layout follows section 23 of the engineering standard.

READ BEFORE ANY WORK, IN THIS ORDER
  1. instructions/01_ENGINEERING_STANDARD_FOR_AI_AGENTS.txt  the owner's standard for all projects
  2. instructions/02_PROJECT_ADDENDUM_CROSSDESK.txt          rules and commands of this project
  3. memory/PROJECT_CONTEXT.txt                              what the app is and where it stands
  4. memory/PROGRESS_LOG.txt                                 the latest entries
  5. memory/TASK_TRACKER.txt and memory/OPEN_QUESTIONS.txt   the open items

READ WHEN NEEDED
  instructions/ORIGINAL_PROMPT.txt  the approved blueprint and the owner's answers: the source of
                                    truth for scope. Never edit it. Where it names a .claude
                                    folder, ADR-014 counts.
  memory/LESSONS.txt                mistakes made before. Read it before coding.
  memory/KNOWN_ISSUES.txt           limits, gaps and outdated documents
  memory/DECISIONS_INDEX.txt        one line per decision; the full records are in docs/adr/
  memory/GLOSSARY.txt               words this project uses
  memory/archive/                   older progress entries

KEEP IT CURRENT
  Update the tracker, questions and known issues while you work, and add a PROGRESS_LOG entry
  before you stop. Add a lesson when something broke. Use absolute dates. No secrets and no
  personal data: the repository can be public.

An approved feature brief goes into briefs/, one file per feature, named by its tracker id. The
folder appears with the first brief.
