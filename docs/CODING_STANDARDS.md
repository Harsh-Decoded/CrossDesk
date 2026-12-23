# Coding standards

Code is read far more often than it is written. Write for a new team member.

## All languages

- SOLID, DRY, KISS, YAGNI. One reason to change per module.
- Names say what a thing is or does. No abbreviations except well-known ones (`id`, `url`, `fps`).
- Comments explain *why*, never *what*. Public items get a one-line doc comment when the name is not enough.
- No dead code, no commented-out code, no TODO without an issue link.
- Never log passwords, keys, PAKE material, clipboard text, sound or file contents.
- User-facing text: plain verbs, sentence case, says what happened and what to do next.

## Rust

- Edition 2024, `rustfmt` (max width 100), `clippy -D warnings` with the workspace lints.
- Denied: `unsafe_code`, `unwrap_used`, `expect_used`, `panic`, `todo`, `dbg_macro`. Tests may unwrap.
- Errors: `thiserror` enums per crate; no `anyhow` in libraries. Convert at layer boundaries.
- Domain types validate on construction (`new` returns `Result`). Invalid states are unrepresentable.
- The domain crate has no I/O and no async. The application crate depends on ports, not adapters.
- Blocking calls never run on an async task: use `spawn_blocking`.
- Secrets live in `Zeroizing` and have a redacted `Debug`.

## TypeScript / React

- Strict TypeScript, ESLint (typescript-eslint strict + jsx-a11y), Prettier.
- Components are small and named after what they show. Business logic belongs in Rust, not the UI.
- All backend access goes through the `Backend` interface so the UI runs against a mock.
- Accessible by default: labels on every control, visible focus, live regions for status changes.

## Kotlin (Android)

- ktlint and detekt (config in `apps/android/detekt.yml`).
- Compose UI is stateless where possible; state lives in small models (`AccessModel`, `SessionModel`, `Navigation`), which outlive the activity.
- Long or blocking work never runs on the main thread.

## Swift (iOS)

- SwiftLint (`apps/ios/.swiftlint.yml`). No force unwraps.
- SwiftUI views stay small; UIKit only where SwiftUI cannot do the job (video layer, key input).

## Commits

Conventional Commits: `feat(scope): …`, `fix(scope): …`, `docs: …`, `ci: …`, `refactor: …`, `test: …`, `chore: …`.
