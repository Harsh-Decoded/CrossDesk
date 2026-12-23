# Dependency policy

## Adding a dependency

Before adding a crate, npm package, Gradle library or Swift package, check:

1. **Need**: the standard library or an existing dependency cannot do it in a few lines.
2. **Licence**: on the allow list below.
3. **Health**: maintained (release in the last 12 months), widely used, no open critical advisories.
4. **Size**: does not pull in a large tree for a small feature.

Mention the new dependency and why in the pull request.

## Licences

Allowed (permissive, compatible with closed-source distribution and with open-sourcing later): MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, CC0-1.0, BSL-1.0, 0BSD, MIT-0, CDLA-Permissive-2.0, bzip2-1.0.6 (BSD-style; used to unpack Cisco's codec download). Icons come from Lucide (ISC): `lucide-react` on the desktop, converted vector drawables on Android (each file names its source); the iOS app draws our own icons, from `docs/design/src/parts.py`.
Allowed with care: MPL-2.0 (file-level copyleft; do not modify those files without publishing the changes).
Not allowed: GPL, LGPL, AGPL, SSPL and any licence without a clear grant.

`cargo deny check` enforces this for Rust (`deny.toml`). Exceptions to advisories are listed there with a reason and removed when a fix ships.

## Codec licensing

H.264 is patent-encumbered. Desktop apps do not ship an encoder: the installers (NSIS, MSI, deb) run `crossdesk-desktop --fetch-codec <folder>`, which downloads Cisco's prebuilt OpenH264 library from `ciscobinary.openh264.org` into the install folder (Windows) or `/var/lib/crossdesk/codecs` (Linux); the app downloads it into its own data folder on first use when that copy is missing (Cisco pays the royalties for binaries downloaded from Cisco), load it only if its SHA-256 matches a known Cisco release, and show "OpenH264 Video Codec provided by Cisco Systems, Inc." in Settings → About. Tests use OpenH264 compiled from source and never ship. Android and iOS use the platform codecs, licensed by the OS vendor. Have counsel confirm the Cisco binary licence terms before commercial release.

## Updates

Dependabot opens weekly grouped updates for Cargo, npm, Gradle and GitHub Actions. Security updates merge as soon as CI is green. `Cargo.lock` and `pnpm-lock.yaml` are committed.
