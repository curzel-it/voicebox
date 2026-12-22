#!/bin/bash
# the engine for Android: platforms/android/jni built by cargo ndk into voicebox/src/main/jniLibs for four ABIs, then the AAR (--no-aar to skip it).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
android="$root/platforms/android"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/Volumes/SLEEPTUBE/AndroidDev/sdk}}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$sdk/ndk/$(ls "$sdk/ndk" | sort -V | tail -1)}"
cd "$android/jni"
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -t x86 --platform 24 -o "$android/voicebox/src/main/jniLibs" build --release
# cargo ndk also copies the cdylibs this crate depends on; only libvoicebox_jni.so, which carries the engine inside it, ships.
find "$android/voicebox/src/main/jniLibs" -name '*.so' ! -name 'libvoicebox_jni.so' -delete
[ -f "$android/local.properties" ] || echo "sdk.dir=$sdk" > "$android/local.properties"
if [ "${1:-}" != "--no-aar" ]; then
  cd "$android" && ./gradlew -q :voicebox:assembleRelease
  echo "platforms/android/voicebox/build/outputs/aar/voicebox-release.aar"
fi
