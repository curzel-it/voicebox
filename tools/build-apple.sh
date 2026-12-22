#!/bin/bash
# platforms/ffi as static libraries for iOS, the simulator and macOS, behind platforms/apple/include/VoiceBoxFFI/voicebox.h: platforms/apple/VoiceBoxFFI.xcframework.
# the headers sit in a VoiceBoxFFI/ folder so an app linking another Rust xcframework does not get two include/module.modulemap.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/platforms/ffi"
export IPHONEOS_DEPLOYMENT_TARGET=15.0 MACOSX_DEPLOYMENT_TARGET=12.0
target="$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
for t in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build -q --release --lib --target "$t"
  strip -S -x "$target/$t/release/libvoicebox_ffi.a" 2>/dev/null || true
done
out="$target/xcframework"; rm -rf "$out"; mkdir -p "$out/sim" "$out/mac" "$out/ios"
cp "$target/aarch64-apple-ios/release/libvoicebox_ffi.a" "$out/ios/libvoicebox.a"
lipo -create "$target/aarch64-apple-ios-sim/release/libvoicebox_ffi.a" "$target/x86_64-apple-ios/release/libvoicebox_ffi.a" -output "$out/sim/libvoicebox.a"
lipo -create "$target/aarch64-apple-darwin/release/libvoicebox_ffi.a" "$target/x86_64-apple-darwin/release/libvoicebox_ffi.a" -output "$out/mac/libvoicebox.a"
rm -rf "$root/platforms/apple/VoiceBoxFFI.xcframework"
xcodebuild -create-xcframework \
  -library "$out/ios/libvoicebox.a" -headers "$root/platforms/apple/include" \
  -library "$out/sim/libvoicebox.a" -headers "$root/platforms/apple/include" \
  -library "$out/mac/libvoicebox.a" -headers "$root/platforms/apple/include" \
  -output "$root/platforms/apple/VoiceBoxFFI.xcframework" >/dev/null
echo "platforms/apple/VoiceBoxFFI.xcframework"
