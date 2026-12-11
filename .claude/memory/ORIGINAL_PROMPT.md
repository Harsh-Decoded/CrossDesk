# Original Prompt (verbatim, kept for reference)

> Saved on 2026-12-04. Do not edit. Product was first named "RemoteX"; it is now **CrossDesk**.
> The protocol was first named "RXP"; it is now **CDRP** (CrossDesk Remote Protocol).

---

# CrossDesk — Enterprise Engineering Standards & Development Blueprint

**Cross-platform remote desktop | Windows + Linux + Android + iOS | Proprietary RXP protocol**

I recommend upgrading the previous architecture into an **enterprise-grade engineering blueprint**.

We should not just build software that works. We should build software that is maintainable, testable, secure, scalable and commercially distributable.

This means adopting industry-standard engineering principles from day one, including:

- SOLID principles.
- Clean Architecture.
- Domain-Driven Design (DDD).
- Hexagonal Architecture.
- DRY, KISS and YAGNI.
- Secure Software Development Lifecycle (SSDLC).
- OWASP security practices.
- Clean Code and coding conventions.
- Automated testing.
- Static code analysis.
- SonarQube / SonarCloud.
- CI/CD.
- Software Composition Analysis (SCA).
- Software Bill of Materials (SBOM).
- Code signing and secure releases.

Here is the revised plan I would approve.

# 1. Final technology architecture

| Layer | Technology |
| --- | --- |
| Core engine | Rust |
| Desktop UI | Tauri 2 + React |
| Android UI | Kotlin + Jetpack Compose |
| iOS UI | Swift + SwiftUI |
| Shared mobile engine | Rust via UniFFI |
| Backend (future) | Go |
| Protocol | Proprietary RXP |
| Transport | QUIC / Quinn |
| Serialization | Protobuf |
| Windows capture | Windows Graphics Capture |
| Linux capture | PipeWire + XDG Portal |
| Android capture | MediaProjection |
| iOS screen sharing | ReplayKit |
| Video codec | H.264 |
| Authentication | Argon2id + device identity |
| Database | None required for initial LAN MVP |
| Discovery | mDNS |
| Installer | WiX / platform-specific packaging |

**Architecture principle:** One shared business and networking core, with native operating-system adapters.

---

# 2. Software architecture principles

We should formally adopt the following principles.

## A. SOLID principles

Apply SOLID to the Rust core, backend and application architecture.

| Principle | Application in RemoteX |
| --- | --- |
| Single Responsibility | Separate capture, encoding, networking, authentication and transfer |
| Open/Closed | Add new transports without modifying existing session logic |
| Liskov Substitution | Platform adapters must honour common interfaces |
| Interface Segregation | Separate capture, input, clipboard and transfer interfaces |
| Dependency Inversion | Core engine depends on abstractions, not Windows/Linux APIs |

Example:

Instead of making the remote session directly depend on Windows capture:

```rust
pub trait ScreenCapture {
    fn start(&mut self) -> Result<(), CaptureError>;

    fn stop(&mut self) -> Result<(), CaptureError>;

    fn next_frame(
        &mut self,
    ) -> Result<Option<VideoFrame>, CaptureError>;
}
```

We implement separate adapters:

```text
ScreenCapture
    |
    +-- WindowsCapture
    |
    +-- LinuxCapture
    |
    +-- AndroidCapture
    |
    +-- IOSCapture (where supported)
```

The session engine doesn't need to know which operating system is capturing the screen.

## B. Clean Architecture

Use four architectural layers.

```text
+----------------------------------------+
|              PRESENTATION              |
|       React / Tauri / Kotlin / Swift   |
+----------------------------------------+
|              APPLICATION               |
|     Session Use Cases / Device Logic   |
+----------------------------------------+
|                DOMAIN                  |
|    Identity / Permissions / Sessions  |
+----------------------------------------+
|             INFRASTRUCTURE             |
|  QUIC / OS APIs / Capture / Storage    |
+----------------------------------------+
```

Rules:

- Domain logic must not depend on UI frameworks.
- Business logic must not depend on network implementations.
- Infrastructure implements interfaces defined by inner layers.
- UI communicates through defined application interfaces.
- Platform-specific APIs remain isolated.

## C. Hexagonal Architecture

Use ports and adapters for OS integrations.

Example:

```text
                REMOTEX CORE
                     |
          +----------+----------+
          |          |          |
       Capture     Input     Clipboard
         Port       Port       Port
          |          |          |
       Windows     Windows    Windows
       Linux       Linux      Linux
       Android     Android    Android
       iOS         iOS        iOS
```

This prevents platform-specific functionality from spreading throughout the codebase.

## D. DRY, KISS and YAGNI

- DRY: No duplicated authentication, session or protocol implementations.
- KISS: Start with a modular monolith, not unnecessary microservices.
- YAGNI: Don't build relay infrastructure, billing or cloud management before required.
- Prefer composition over inheritance.
- Avoid premature abstractions.
- Keep modules small and focused.

---

# 3. Code quality standards

We should establish coding standards for every language.

## Rust standards

Follow:

- Official Rust API Guidelines.
- Rustfmt formatting.
- Clippy linting.
- Explicit error handling.
- No unexplained `unwrap()` or `expect()` in production paths.
- Avoid unnecessary `unsafe`.
- Document public APIs.
- Prefer strongly typed identifiers.
- Avoid shared mutable state where practical.

Recommended CI commands:

```bash
cargo fmt --all -- --check

cargo clippy --workspace --all-targets --all-features -- -D warnings

cargo test --workspace

cargo audit

cargo deny check
```

Useful tools:

- Rust Clippy (https://doc.rust-lang.org/clippy/)
- Rustfmt (https://rust-lang.github.io/rustfmt/)
- Cargo Audit
- Cargo Deny (https://github.com/EmbarkStudios/cargo-deny)

## TypeScript / React standards

Adopt:

- TypeScript strict mode.
- ESLint.
- Prettier.
- Component-based architecture.
- No uncontrolled `any`.
- Typed API boundaries.
- Centralized error handling.
- Accessible UI components.
- Consistent state management.

Recommended rules:

```json
{
  "compilerOptions": {
    "strict": true,
    "noImplicitAny": true,
    "strictNullChecks": true,
    "noUncheckedIndexedAccess": true
  }
}
```

## Kotlin standards

- Kotlin official coding conventions.
- Detekt.
- Ktlint.
- Coroutines for asynchronous operations.
- Structured concurrency.
- Explicit lifecycle management.
- No blocking network operations on the main thread.

## Swift standards

- Swift API Design Guidelines.
- SwiftLint.
- Swift concurrency.
- Explicit lifecycle management.
- Proper Keychain usage.
- Avoid unnecessary force unwrapping.

---

# 4. SonarQube / SonarCloud integration

Yes, we should include SonarQube or SonarCloud.

I recommend **SonarQube Server for self-hosted engineering environments**, or SonarCloud if we prefer managed code analysis.

Official resources:

- SonarQube Documentation (https://docs.sonarsource.com/sonarqube-server/)
- SonarCloud (https://sonarcloud.io/)

### What should be scanned?

| Component | Analysis |
| --- | --- |
| Rust | Clippy + SonarQube-supported analysis |
| TypeScript | SonarQube |
| React | SonarQube |
| Kotlin | SonarQube |
| Swift | SonarQube, subject to edition and analyzer support |
| Go (future) | SonarQube |

Important: SonarQube is not a complete Rust security analyzer. We should combine it with Clippy, Cargo Audit, Cargo Deny and specialized security testing.

### Quality Gate

I recommend establishing these initial release gates:

| Metric | Target |
| --- | --- |
| New-code coverage | ≥ 80% |
| New blocker issues | 0 |
| New critical issues | 0 |
| New high-severity security issues | 0 |
| Duplicated new code | < 3% |
| Maintainability rating | A |
| Reliability rating | A |
| Security rating | A |

These are project quality targets, not proof of security.

For security-sensitive modules, target higher test coverage and independent review.

**Important:** Coverage alone is not a quality guarantee. We need meaningful tests for authentication, session authorization, protocol parsing and file-transfer boundaries.

---

# 5. Security engineering standards

Remote desktop software deserves stronger controls than a typical business application.

I recommend using these standards as references.

| Standard / Framework | Purpose |
| --- | --- |
| OWASP ASVS | Application security requirements |
| OWASP MASVS | Mobile application security |
| OWASP MASWE | Mobile security weaknesses |
| NIST SSDF | Secure software development |
| NIST Cybersecurity Framework | Security governance |
| CWE Top 25 | Common software weaknesses |
| SLSA | Build and supply-chain security |
| OpenSSF Scorecard | Dependency and repository security |

Official references:

- OWASP ASVS (https://owasp.org/www-project-application-security-verification-standard/)
- OWASP MASVS (https://mas.owasp.org/MASVS/)
- NIST SSDF (https://csrc.nist.gov/projects/ssdf)
- SLSA (https://slsa.dev/)
- CWE Top 25 (https://cwe.mitre.org/top25/)

### RemoteX security requirements

1. Device identity must be cryptographically verifiable.
2. Passwords must never be stored in plaintext.
3. Session keys must be unique.
4. Every session must have explicit authorization.
5. File transfers must have independent permissions.
6. Clipboard access must be configurable.
7. Device revocation must invalidate future sessions.
8. Remote sessions must be visible to the host user.
9. Updates must be cryptographically signed.
10. Sensitive information must not appear in application logs.

For unattended access, implement an explicit owner-controlled enrollment process and secure device pairing.

---

# 6. Testing strategy

We should use a testing pyramid.

```text
                  E2E TESTS
                /           \
              INTEGRATION TESTS
             /                 \
           UNIT TESTS + PROPERTY TESTS
          /                       \
       STATIC ANALYSIS + SECURITY TESTS
```

## Unit tests

Test:

- Device identity.
- Password validation.
- Session state transitions.
- Permission decisions.
- RXP message parsing.
- Clipboard transformations.
- File-transfer state management.

## Integration tests

Test:

- Windows ↔ Windows.
- Windows ↔ Linux.
- Linux ↔ Linux.
- Android ↔ Windows.
- Android ↔ Linux.
- iOS Viewer ↔ Windows.
- iOS Viewer ↔ Linux.

## End-to-end tests

Test complete user journeys:

- Install.
- Enroll device.
- Configure unattended access.
- Connect through LAN IP.
- Authenticate.
- View remote screen.
- Control remote desktop.
- Copy/paste.
- Transfer files.
- Disconnect.

## Performance tests

Measure:

- Connection establishment time.
- Input latency.
- Video frame rate.
- CPU usage.
- RAM usage.
- Bandwidth consumption.
- Recovery after network interruption.

## Security tests

Include:

- Fuzz testing of RXP parsers.
- Authentication abuse testing.
- Session authorization testing.
- Dependency vulnerability scanning.
- File-transfer boundary testing.
- Permission escalation testing.
- Secure IPC testing.
- Independent penetration testing before commercial release.

---

# 7. CI/CD and DevSecOps

Use GitHub Actions as the initial CI/CD platform.

Every pull request should trigger automated quality checks.

### Proposed pipeline

```text
                 DEVELOPER PUSH
                        |
                  PULL REQUEST
                        |
               +--------+--------+
               |                 |
            BUILD             ANALYSIS
               |                 |
          Rust Compile        SonarQube
          UI Compile          Clippy
          Mobile Build        ESLint
               |              Detekt
               |              SwiftLint
               +--------+--------+
                        |
                  AUTOMATED TESTS
                        |
              SECURITY SCANNING
                        |
                  QUALITY GATE
                        |
                CODE REVIEW
                        |
                   MERGE
                        |
                RELEASE BUILD
                        |
                 CODE SIGNING
                        |
                DISTRIBUTION
```

### Recommended tools

| Purpose | Tool |
| --- | --- |
| Source control | GitHub |
| CI/CD | GitHub Actions |
| Static analysis | SonarQube |
| Rust linting | Clippy |
| Rust formatting | Rustfmt |
| Dependency scanning | Dependabot |
| Rust vulnerability audit | Cargo Audit |
| License compliance | Cargo Deny |
| Secrets scanning | Gitleaks |
| Container scanning (future) | Trivy |
| SBOM generation | Syft |
| Build provenance | SLSA |
| UI testing | Playwright |
| Rust integration testing | Cargo Test |
| Android UI testing | Espresso |
| iOS UI testing | XCTest |

---

# 8. Git workflow and development standards

Adopt a lightweight trunk-based development approach.

### Branches

```text
main
develop
feature/rxp-protocol
feature/windows-capture
feature/linux-capture
feature/android-viewer
feature/file-transfer
bugfix/clipboard-sync
release/v1.0.0
```

For a small team, avoid long-lived branches.

### Pull request requirements

Every PR must include:

- Description of the change.
- Related issue.
- Architecture impact.
- Tests added or updated.
- Security impact assessment.
- Dependency changes.
- Screenshots for UI changes.
- Successful CI checks.
- Reviewer approval.

No direct pushes to `main`.

### Commit convention

Use Conventional Commits:

```text
feat(protocol): add RXP session negotiation
feat(windows): implement screen capture
feat(linux): add PipeWire capture adapter
feat(android): add viewer connection
fix(clipboard): prevent synchronization loops
security(auth): improve session authorization
test(protocol): add malformed message tests
docs(architecture): document transport design
```

Reference: Conventional Commits (https://www.conventionalcommits.org/)

---

# 9. Revised project repository

I would organize the repository around bounded modules and explicit architectural boundaries.

```text
remotex/
│
├── apps/
│   ├── desktop/
│   ├── android/
│   └── ios/
│
├── crates/
│   ├── domain/
│   ├── application/
│   ├── rxp-protocol/
│   ├── rxp-transport/
│   ├── rxp-auth/
│   ├── rxp-identity/
│   ├── rxp-session/
│   ├── rxp-discovery/
│   ├── rxp-stream/
│   ├── rxp-input/
│   ├── rxp-clipboard/
│   ├── rxp-transfer/
│   ├── rxp-security/
│   ├── rxp-audit/
│   └── platform-abstraction/
│
├── platform/
│   ├── windows/
│   ├── linux/
│   ├── android/
│   └── ios/
│
├── protocol/
│   ├── protobuf/
│   ├── specifications/
│   └── compatibility/
│
├── tests/
│   ├── unit/
│   ├── integration/
│   ├── e2e/
│   ├── security/
│   ├── performance/
│   └── cross-platform/
│
├── quality/
│   ├── sonar/
│   ├── lint/
│   ├── security/
│   └── coverage/
│
├── infrastructure/
│   ├── github-actions/
│   ├── docker/
│   └── monitoring/
│
├── docs/
│   ├── architecture/
│   ├── adr/
│   ├── security/
│   ├── protocol/
│   ├── development/
│   └── release/
│
├── .github/
│   ├── workflows/
│   ├── PULL_REQUEST_TEMPLATE.md
│   └── ISSUE_TEMPLATE/
│
├── CONTRIBUTING.md
├── SECURITY.md
├── CODE_OF_CONDUCT.md
├── LICENSE
├── README.md
├── Cargo.toml
└── sonar-project.properties
```

---

# 10. Architecture Decision Records (ADR)

Whenever we make a major technical decision, document it.

```text
docs/adr/
ADR-001-rust-core.md
ADR-002-rxp-protocol.md
ADR-003-quic-transport.md
ADR-004-tauri-desktop.md
ADR-005-native-mobile.md
ADR-006-lan-discovery.md
ADR-007-video-codec.md
ADR-008-security-architecture.md
ADR-009-linux-wayland-support.md
ADR-010-unattended-access.md
```

Every ADR should contain: Context, Problem, Considered alternatives, Decision, Consequences, Security implications.

---

# 11. Revised development roadmap

| Phase | Deliverable | Estimate |
| --- | --- | --- |
| 1 | Architecture, ADRs, repository standards | 1 week |
| 2 | Rust core, RXP and authentication | 2 weeks |
| 3 | LAN networking and discovery | 1 week |
| 4 | Windows Host + Viewer | 2–3 weeks |
| 5 | Linux Host + Viewer | 2–3 weeks |
| 6 | Android Host + Viewer | 2–3 weeks |
| 7 | iOS Viewer | 2 weeks |
| 8 | Clipboard and file transfer | 1–2 weeks |
| 9 | Cross-platform integration | 1–2 weeks |
| 10 | Security assessment and production hardening | 2–3 weeks |

Estimated total: **16–22 weeks**, with parallel development by an experienced team.

---

# 12. Definition of Done (DoD)

A feature is complete only when:

- [ ] Implementation follows architecture guidelines.
- [ ] Code follows language conventions.
- [ ] Unit tests pass.
- [ ] Integration tests pass where applicable.
- [ ] No new critical security issues.
- [ ] No new blocker quality issues.
- [ ] SonarQube Quality Gate passes.
- [ ] Clippy and compiler checks pass.
- [ ] Dependency licenses are approved.
- [ ] Documentation is updated.
- [ ] Error handling is implemented.
- [ ] Logging contains no secrets.
- [ ] Cross-platform impact is assessed.
- [ ] Pull request is reviewed and approved.

---

# 13. Additional documents to establish before development

| Document | Purpose |
| --- | --- |
| `ARCHITECTURE.md` | System architecture |
| `CODING_STANDARDS.md` | Language and code-quality rules |
| `SECURITY.md` | Security policies |
| `THREAT_MODEL.md` | Threat analysis |
| `RXP_PROTOCOL_SPEC.md` | Proprietary protocol specification |
| `CONTRIBUTING.md` | Developer contribution rules |
| `TESTING_STRATEGY.md` | Testing requirements |
| `QUALITY_GATES.md` | SonarQube and CI requirements |
| `DEPENDENCY_POLICY.md` | License and dependency management |
| `RELEASE_PROCESS.md` | Signing and distribution |
| `ADR/` | Architecture decisions |
| `DEFINITION_OF_DONE.md` | Completion criteria |

## 14. Final engineering verdict

| Area | Final decision |
| --- | --- |
| Architecture | Clean + Hexagonal |
| Design principles | SOLID, DRY, KISS, YAGNI |
| Core engine | Rust |
| Desktop | Tauri 2 + React |
| Android | Kotlin + Compose |
| iOS | Swift + SwiftUI |
| Protocol | Proprietary RXP |
| Networking | Quinn + QUIC |
| Video | H.264 |
| Linux capture | PipeWire + XDG Portal |
| Windows capture | Windows Graphics Capture |
| Mobile integration | UniFFI / native APIs |
| Code quality | SonarQube + native linters |
| Security | OWASP + NIST SSDF |
| Dependency security | Cargo Audit + Cargo Deny |
| Testing | Unit + Integration + E2E + Fuzz |
| CI/CD | GitHub Actions |
| Release security | Signed builds + SBOM |
| Architecture documentation | ADRs |
| Development workflow | Pull requests + mandatory reviews |

[App Name was RemoteX- Changed to CrossDesk]
Confirm TechStack and protocol name with recommanded way to me and clarification to be asked any.

---

## Clarification answers (second user message, verbatim)

1. Protocol name?  CDRP.
2. First prototype scope? Need complete app first glance.
3. Docs? Maintain Each doc related to this product in separate doc folder in root, and .claude folder for agentic memories and docs too with tracking on going progress. Learn from mistakes. Keep original prompt saved.
4. License? Closed-source proprietary currently but keep open sourceabled
5. SonarCloud or self-hosted SonarQube? Choose best accordingly license repo is private.
6. Unattended access in the MVP? Full Flash product production ready at once including all features.
7. Crates? You may optimize structure and I dont mind about any crates but feature and priciples to be following strictly.
8. Minimum OS versions? Windows 10 1903+, Ubuntu 24.04+ (older releases lack the portal input support), Android 10+, iOS 16+. Are these OK? Yes ok

## User standing preferences

- Only necessary Markdown; product docs live in `docs/`.
- Follow SOLID and Sonar best practices.
- Code must be beginner friendly and easy to read.
- Only necessary comments.
- Ask clarifying questions only before prototyping.
- Test every reported scenario in the cloud container before delivering; a bug seen on one platform may exist on all of them (2026-12-10).
- Business logic stays common in the shared core; only platform-specific code differs; no quick or dirty fixes (2026-12-10).
- Finish each round of work with a complete code review (2026-12-10).
- Short waits (30 s), with the other side closing its dialogs when one side gives up, rather than long timeouts (2026-12-10).
- Uninstall removes all CrossDesk data: always on phones; desktops ask with a tick box (2026-12-10).
