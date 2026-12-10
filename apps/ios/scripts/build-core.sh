#!/usr/bin/env bash
# Builds the Rust core for iOS devices and simulators, packs it as an XCFramework and
# generates the Swift bindings. Run on macOS with Xcode and rustup installed.
set -euo pipefail

IOS_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_ROOT="$(cd "$IOS_DIR/../.." && pwd)"
OUT="$IOS_DIR/Generated"
LIB="libcrossdesk_ffi.a"
PROFILE="${PROFILE:-release}"
# Cargo puts the "dev" profile in target/<triple>/debug.
OUT_PROFILE_DIR="$([ "$PROFILE" = "dev" ] && echo debug || echo "$PROFILE")"

cd "$REPO_ROOT"
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios

for target in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  IPHONEOS_DEPLOYMENT_TARGET=16.0 cargo build -p cdrp-ffi --profile "$PROFILE" --target "$target"
done

rm -rf "$OUT"
mkdir -p "$OUT/Swift" "$OUT/headers" "$OUT/simulator"

cargo run -q -p cdrp-ffi --features cli --bin uniffi-bindgen -- generate \
  --library "target/aarch64-apple-ios/$OUT_PROFILE_DIR/$LIB" --language swift --out-dir "$OUT/Swift"
mv "$OUT/Swift/crossdesk_ffiFFI.h" "$OUT/headers/"
mv "$OUT/Swift/crossdesk_ffiFFI.modulemap" "$OUT/headers/module.modulemap"

lipo -create \
  "target/aarch64-apple-ios-sim/$OUT_PROFILE_DIR/$LIB" \
  "target/x86_64-apple-ios/$OUT_PROFILE_DIR/$LIB" \
  -output "$OUT/simulator/$LIB"

xcodebuild -create-xcframework \
  -library "target/aarch64-apple-ios/$OUT_PROFILE_DIR/$LIB" -headers "$OUT/headers" \
  -library "$OUT/simulator/$LIB" -headers "$OUT/headers" \
  -output "$OUT/CrossDeskCore.xcframework"

rm -rf "$OUT/simulator"
echo "Core ready in $OUT"
