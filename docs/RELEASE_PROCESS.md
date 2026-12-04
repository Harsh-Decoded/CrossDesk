# Release process

## Versioning

Semantic Versioning. One version for the whole product, set in `Cargo.toml` (`workspace.package.version`), `apps/desktop/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, `apps/android/app/build.gradle.kts` and `apps/ios/project.yml`.

## One-time setup

### Desktop update signing key

```bash
cd apps/desktop && pnpm tauri signer generate -w ~/.tauri/crossdesk.key
```

1. Put the **public** key into `apps/desktop/src-tauri/tauri.conf.json` → `plugins.updater.pubkey`, commit it.
2. Store the private key and its password as repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Keep an offline backup: losing it means existing installs can never update again.
3. Until the public key is set, the app refuses every update.

### Android signing key

```bash
keytool -genkeypair -v -keystore crossdesk-release.jks -keyalg EC -groupname secp256r1 -validity 10000 -alias crossdesk
```

Add `ANDROID_KEYSTORE_BASE64` (the file, base64), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD` as secrets. Enrol in Play App Signing.

### Windows code signing

SmartScreen warns about unsigned installers. Buy an OV/EV certificate or use Azure Trusted Signing and configure `bundle.windows.signCommand` in `tauri.conf.json`.

### iOS

Apple Developer Program membership, App Store Connect record `com.crossdesk.ios`, signing via Xcode automatic signing or Fastlane match.

## Cutting a release

1. Update versions and the changelog in the GitHub release notes draft.
2. Run the manual checklist in [TESTING_STRATEGY.md](TESTING_STRATEGY.md).
3. Tag and push: `git tag v1.2.3 && git push origin v1.2.3`.
4. The Release workflow builds Windows (MSI, NSIS) and Linux (deb, AppImage) packages, signs updater bundles, writes `latest.json`, builds a signed Android APK and AAB, generates an SPDX SBOM and attaches build-provenance attestations, all into a **draft** release.
5. Check the draft, then publish it. Installed desktop apps find the update through `latest.json`.
6. Upload the AAB to Google Play and the iOS archive (built in Xcode) to App Store Connect.

## Verifying a download

```bash
gh attestation verify CrossDesk_1.2.3_x64_en-US.msi --repo Harsh-Decoded/CrossDesk
```
