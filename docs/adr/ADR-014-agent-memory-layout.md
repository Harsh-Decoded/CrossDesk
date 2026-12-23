# ADR-014: Agent instructions and memory in .agent/

Status: Accepted (by the owner, 2026-12-23)

## Context

The rules and memory for AI agents were in `.claude/`: one instruction file, the original prompt, a progress file and a lessons file. The owner had asked for that folder on 2026-12-04. The owner's engineering standard of 2026-12-14 (section 23) wants them in `.agent/`.

## Problem

Tools other than Claude Code do not read `.claude/`. One progress file also mixed the current state, open work, known limits and history, so the current state was hard to find.

## Considered alternatives

- Keep `.claude/memory/` and record it as an exception to the standard.
- Move everything to `.agent/` as the standard describes.

## Decision

Agent instructions and memory live in `.agent/`, in plain text, with the files of section 23.2 except the `CHANGELOG`, which the owner has not decided yet. `AGENTS.md` and `CLAUDE.md` in the root only point there. `.claude/` holds nothing but Claude Code's own settings, if any.

CrossDesk keeps two things the standard does not list: `memory/LESSONS.txt` and `instructions/ORIGINAL_PROMPT.txt`. Decision records stay in `docs/adr/`. The old progress file is kept unchanged as `memory/archive/PROGRESS_LOG_2026-12.txt`. The owner's standing preferences moved from the end of the original prompt to section 2 of the project addendum; the prompt and the answers are unchanged.

## Consequences

Every AI tool gets the same instructions. Open work, questions and limits have one place each. Agents must update several small files instead of one. Claude Code loads the whole standard at the start of every session, which costs context.

## Security implications

None for the product. The memory must hold no secrets and no personal data, because the repository can be public.
