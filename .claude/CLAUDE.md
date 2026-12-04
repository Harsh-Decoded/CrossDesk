# CrossDesk — agent instructions

Cross-platform remote desktop. Rust core + CDRP protocol over QUIC. Desktop: Tauri 2 + React. Android: Kotlin + Compose. iOS: Swift + SwiftUI.

## Read first
- `.claude/memory/ORIGINAL_PROMPT.md` — the approved blueprint and the user's answers. Source of truth for scope.
- `.claude/memory/PROGRESS.md` — what is done, what is next. Update it at the end of every work session.
- `.claude/memory/LESSONS.md` — mistakes made before. Read before coding; add new ones when something breaks.
- `docs/` — product docs (architecture, protocol spec, security, ADRs).

## Rules
- Clean + Hexagonal architecture. Domain has no I/O. Application talks to the world only through port traits in `cdrp-application::ports`. Adapters live in `cdrp-platform`, `cdrp-media`, `cdrp-storage`, `cdrp-transport`.
- SOLID, DRY, KISS, YAGNI. Code must be easy for a beginner to read. Only necessary comments.
- No `unwrap()`/`expect()` in production paths (clippy enforces `unwrap_used`, `expect_used`).
- Never log secrets (passwords, keys, PAKE material, clipboard text, file contents).
- Every host-side message handler checks the session's `PermissionSet` before acting.
- Conventional Commits. Do not push to `main`.

## Commands
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd apps/desktop && pnpm install && pnpm lint && pnpm typecheck && pnpm test
```
