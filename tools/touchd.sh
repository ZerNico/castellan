#!/usr/bin/env bash
# Builds touchd for every kind of processor Android runs on. The bot carries all of them
# inside. They're static and need no NDK.
set -euo pipefail
cd "$(dirname "$0")/.."
out=crates/touchd/dist
mkdir -p "$out"
while read -r target processor; do
  cargo build --release -p touchd --target "$target"
  cp "target/$target/release/touchd" "$out/touchd-$processor"
done <<'LIST'
aarch64-unknown-linux-musl arm64-v8a
armv7-unknown-linux-musleabihf armeabi-v7a
i686-unknown-linux-musl x86
x86_64-unknown-linux-musl x86_64
LIST
