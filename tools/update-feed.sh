#!/usr/bin/env bash
# Signs a release's files and writes what the desktop app reads to update itself, latest.json.
# The key is in TAURI_SIGNING_PRIVATE_KEY, and its public half in tauri.conf.json.
#
#   tools/update-feed.sh FOLDER VERSION ADDRESS
#
# ADDRESS is where the files of the release will be.
set -euo pipefail
folder=$(cd "$1" && pwd) version=$2 address=$3
cd "$(dirname "$0")/../apps/desktop"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD=${TAURI_SIGNING_PRIVATE_KEY_PASSWORD-}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
jq -r .plugins.updater.pubkey src-tauri/tauri.conf.json | base64 -d >"$work/key.pub"

feed=$(jq -n --arg version "$version" '{$version, platforms: {}}')
add() {
  local system=$1 name=$2 file=$folder/$2
  pnpm exec tauri signer sign --app-version "$version" "$file" >/dev/null
  # With another key nobody could update any more.
  base64 -d <"$file.sig" >"$work/sig"
  minisign -Vq -p "$work/key.pub" -x "$work/sig" -m "$file"
  feed=$(jq --arg system "$system" --arg url "$address/$name" --rawfile signature "$file.sig" \
    '.platforms[$system] = {$url, $signature}' <<<"$feed")
  rm "$file.sig"
}
add darwin-aarch64 "Castellan_${version}_aarch64.app.tar.gz"
add windows-x86_64 "Castellan_${version}_x64-setup.exe"
add linux-x86_64 "Castellan_${version}_amd64.AppImage"
echo "$feed" >"$folder/latest.json"
