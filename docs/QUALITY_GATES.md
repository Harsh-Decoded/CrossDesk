# Quality gates

A pull request merges only when every gate is green.

| Gate | Tool | Rule |
| --- | --- | --- |
| Format | rustfmt, Prettier, ktlint, SwiftLint | No diff |
| Lint | clippy (`-D warnings`), ESLint, detekt, SwiftLint `--strict` | Zero warnings |
| Types | rustc, `tsc --noEmit` | Zero errors |
| Tests | cargo test, Vitest, Gradle unit tests, XCTest | All pass on Linux, Windows, Android and iOS |
| Scenarios | Headless GNOME (`scripts/headless-gnome.sh`) | Wayland portal tests, PipeWire sound tests and the desktop host scenarios pass |
| Supply chain | cargo-deny, pnpm audit | No known vulnerability (high or above), only approved licences, crates.io only |
| Secrets | gitleaks | No findings |
| Fuzzing | cargo-fuzz (weekly workflow) | No crashes; a crash input is uploaded as an artifact and must get a regression test |
| Static analysis | SonarQube Cloud | Quality gate "Sonar way": no new bugs or vulnerabilities, security hotspots reviewed, ≥ 80 % coverage and ≤ 3 % duplication on new code, maintainability rating A |
| Review | GitHub | One approval; two for security-sensitive crates |

## SonarQube Cloud

The repository is private, so CrossDesk uses **SonarQube Cloud** (hosted, no server to maintain; the paid Team plan covers private repositories, and it becomes free when the project is open-sourced). Setup:

1. Import the repository at sonarcloud.io; organization `harsh-decoded`, project key `Harsh-Decoded_CrossDesk` (see `sonar-project.properties`).
2. Turn off "Automatic analysis" (CI analysis uploads coverage).
3. Add the token as the `SONAR_TOKEN` repository secret. The CI job skips itself while the secret is missing.
