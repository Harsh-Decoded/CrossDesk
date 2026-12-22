# CrossDesk — agent instructions

Cross-platform remote desktop. Rust core + CDRP protocol over QUIC. Desktop: Tauri 2 + React. Android: Kotlin + Compose. iOS: Swift + SwiftUI.

## Read first
- `.claude/memory/ORIGINAL_PROMPT.md` — the approved blueprint and the user's answers. Source of truth for scope.
- `.claude/memory/PROGRESS.md` — what is done, what is next. Update it at the end of every work session.
- `.claude/memory/LESSONS.md` — mistakes made before. Read before coding; add new ones when something breaks.
- `docs/` — product docs (architecture, protocol spec, security, ADRs).
- `docs/design/DESIGN.md` — read before any work on screens, colours, wording or company branding. The design lives in `docs/design/`; the apps do not have it yet.

## Rules
- Clean + Hexagonal architecture. Domain has no I/O. Application talks to the world only through port traits in `cdrp-application::ports`. Adapters live in `cdrp-platform`, `cdrp-media`, `cdrp-storage`, `cdrp-transport`.
- SOLID, DRY, KISS, YAGNI. Code must be easy for a beginner to read. Only necessary comments.
- No `unwrap()`/`expect()` in production paths (clippy enforces `unwrap_used`, `expect_used`).
- Never log secrets (passwords, keys, PAKE material, clipboard text, file contents).
- Every host-side message handler checks the session's `PermissionSet` before acting.
- Conventional Commits. Do not push to `main`.
- Reproduce a reported bug before fixing it, test every reported scenario in the container before delivering (Linux hosts: the headless GNOME rig; phones: FFI tests), and review the code at the end of a round. A bug seen on one platform may be on all of them.

## Commands
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
docs/design/check/all.sh   # after a change in docs/design
cd apps/desktop && pnpm install && pnpm lint && pnpm format:check && pnpm typecheck && pnpm test
cargo clippy --target x86_64-pc-windows-gnu -p cdrp-platform -p cdrp-media -p crossdesk-service -p crossdesk-desktop --all-targets -- -D warnings
cd apps/android && ./gradlew detekt ktlintCheck testDebugUnitTest assembleDebug   # needs ANDROID_HOME, ANDROID_NDK_HOME
cd fuzz && cargo +nightly fuzz run -O --target x86_64-unknown-linux-gnu wire_messages -- -max_total_time=60
xvfb-run -a cargo test -p cdrp-platform --lib -- --ignored   # X11 adapter test
scripts/headless-gnome.sh cargo test -p cdrp-platform --test wayland_portal -- --ignored   # packages: docs/TESTING_STRATEGY.md
(cd apps/desktop && pnpm build) && cargo build -p crossdesk-desktop --features tauri/custom-protocol && cargo build -p cdrp-ffi --example phone
scripts/headless-gnome.sh scripts/desktop-host-scenarios.sh   # the real desktop app as host
```
In the cloud container `python3` has no Atspi bindings: set `CROSSDESK_PYTHON=/usr/bin/python3.12` for the GNOME commands.

## CI and releases
- Failures appear as check annotations: `gh api repos/Harsh-Decoded/CrossDesk/check-runs/<id>/annotations`. Full job logs: `gh api repos/Harsh-Decoded/CrossDesk/actions/jobs/<check run id>/logs` (worked on 2026-12-10 while the repo was public; earlier sessions got no access).
- A push to the branch starts CI. Re-running failed jobs worked on 2026-12-10: `gh api -X POST repos/Harsh-Decoded/CrossDesk/actions/runs/<run id>/rerun-failed-jobs`. Tags and starting workflows: the user does those in the Actions tab.
- iOS failing with "Unable to find a device … iPhone 16" means the runner had no simulators: re-run the failed job. A push cancels the running CI (concurrency): push follow-up commits such as a version bump only after CI is green.
- Releases start from GitHub → Actions → Release → Run workflow (it creates the tag). Release shows there only if the default branch has `release.yml`. See docs/RELEASE_PROCESS.md.
- `main` was reset to one empty commit at the user's request; code lives on the work branch. Ask before pushing to `main`.
