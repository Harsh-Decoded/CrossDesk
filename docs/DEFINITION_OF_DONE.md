# Definition of Done

A change is done only when:

- [ ] It follows the architecture: domain without I/O, application through ports, adapters at the edge.
- [ ] Code follows [CODING_STANDARDS.md](CODING_STANDARDS.md).
- [ ] Unit tests pass, and integration tests where the change crosses the network or a port.
- [ ] A reported bug was reproduced first, and every reported scenario passes afterwards (Linux host flows: the Scenarios job; phones: FFI tests).
- [ ] No new critical security issue; host handlers check permissions.
- [ ] No new blocker or critical quality issue; the SonarQube quality gate passes.
- [ ] Clippy, compiler, linters and type checks pass with zero warnings.
- [ ] New dependency licences are approved (`cargo deny check`).
- [ ] Docs and ADRs are updated.
- [ ] Errors are handled and shown to people in plain language.
- [ ] Logs contain no secrets.
- [ ] Impact on Windows, Linux (X11 and Wayland), Android and iOS is assessed.
- [ ] The pull request is reviewed and approved.
