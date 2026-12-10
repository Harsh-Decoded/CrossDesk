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
cd apps/desktop && pnpm install && pnpm lint && pnpm format:check && pnpm typecheck && pnpm test
cargo clippy --target x86_64-pc-windows-gnu -p cdrp-platform -p cdrp-media -p crossdesk-service -p crossdesk-desktop --all-targets -- -D warnings
cd apps/android && ./gradlew detekt ktlintCheck testDebugUnitTest assembleDebug   # needs ANDROID_HOME, ANDROID_NDK_HOME
cd fuzz && cargo +nightly fuzz run -O wire_messages -- -max_total_time=60
```

## CI and releases
- Failures appear as check annotations: `gh api repos/Harsh-Decoded/CrossDesk/check-runs/<id>/annotations`. Full job logs: `gh api repos/Harsh-Decoded/CrossDesk/actions/jobs/<check run id>/logs` (worked on 2026-12-10 while the repo was public; earlier sessions got no access).
- A push to the branch starts CI. Re-running failed jobs worked on 2026-12-10: `gh api -X POST repos/Harsh-Decoded/CrossDesk/actions/runs/<run id>/rerun-failed-jobs`. Tags and starting workflows: the user does those in the Actions tab.
- Releases start from GitHub → Actions → Release → Run workflow (it creates the tag). Release shows there only if the default branch has `release.yml`. See docs/RELEASE_PROCESS.md.
- `main` was reset to one empty commit at the user's request; code lives on the work branch. Ask before pushing to `main`.
