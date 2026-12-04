## What and why

## How it was tested

## Checklist
- [ ] `cargo fmt`, `cargo clippy -D warnings` and `cargo test --workspace` pass
- [ ] Desktop UI: `pnpm lint`, `pnpm typecheck`, `pnpm test` pass (if touched)
- [ ] Host-side handlers check the session's permissions before acting
- [ ] No secrets, passwords, clipboard text or file contents in logs
- [ ] Docs and ADRs updated if behaviour or architecture changed
