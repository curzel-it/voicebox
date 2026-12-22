#!/bin/bash
# the wasm a JavaScript host loads: platforms/ffi built for wasm32-unknown-unknown, raw exports, no generator. writes web/voicebox.wasm and package.json's version.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/platforms/ffi"
cargo build -q --release --lib --target wasm32-unknown-unknown --config 'profile.release.strip=true'
target="$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
cp "$target/wasm32-unknown-unknown/release/voicebox_ffi.wasm" "$root/web/voicebox.wasm"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
sed -i '' "s/\"version\": \"[^\"]*\"/\"version\": \"$version\"/" "$root/package.json"
echo "web/voicebox.wasm $(wc -c < "$root/web/voicebox.wasm" | tr -d ' ') bytes, package $version"
