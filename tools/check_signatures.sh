#!/bin/sh
# Check the signatures of tools/sign.sh with the public key of the application,
# as it does before it replaces itself. Needs minisign and jq.
#
#     sh tools/check_signatures.sh RELEASE SIGNATURES
set -eu

keys=$(mktemp -d)
trap 'rm -r "$keys"' EXIT
jq -r .plugins.updater.pubkey "$(dirname "$0")/../app/src-tauri/tauri.conf.json" | base64 -d > "$keys/public"
for file in macos-universal.app.tar.gz linux-x86_64.AppImage windows-x64-setup.exe; do
  base64 -d < "$2/AMCv2-$file.sig" > "$keys/signature"
  minisign -V -p "$keys/public" -x "$keys/signature" -m "$1/AMCv2-$file"
done
