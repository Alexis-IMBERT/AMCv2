#!/bin/sh
# Sign the files that the application downloads to replace itself.
#
#     TAURI_SIGNING_PRIVATE_KEY=… sh tools/sign.sh VERSION RELEASE SIGNATURES
#
# RELEASE is the folder of the files, SIGNATURES that of what is written.
set -eu

release=$(realpath "$2")
mkdir -p "$3"
signatures=$(realpath "$3")
cd "$(dirname "$0")/../app"
for file in macos-universal.app.tar.gz linux-x86_64.AppImage windows-x64-setup.exe; do
  npx tauri signer sign --app-version "$1" "$release/AMCv2-$file" > /dev/null
  mv "$release/AMCv2-$file.sig" "$signatures"
done
