#!/bin/sh
# Usage : generate.sh DOSSIER_SOURCES_AMC
set -eu

amc=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
fixtures=$here/../../crates/amc-project/tests/fixtures
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Modules Perl utilisables sans installer AMC.
cp -r "$amc/AMC-perl" "$work/lib"
find "$work/lib" -name '*.pm.in' | while read -r file; do
  sed -E 's#@/[A-Z_]+/@#unknown#g' "$file" >"${file%.in}"
done

upgrade() { perl -I"$work/lib" "$here/upgrade.pl" "$1/data"; }

mkdir -p "$fixtures/expected"
cp -r "$fixtures/mult-copies" "$work/mult-copies"
upgrade "$work/mult-copies"
sqlite3 "$work/mult-copies/data/capture.sqlite" .dump >"$fixtures/expected/mult-copies-capture.sql"

mkdir -p "$work/seeds/data" "$work/seeds/cr/zooms/1-1"
printf 'image' >"$work/seeds/cr/zooms/1-1/1-1.png"
for module in layout capture scoring association report; do
  sqlite3 "$work/seeds/data/$module.sqlite" <"$fixtures/seeds/$module.sql"
done
upgrade "$work/seeds"
for module in layout capture scoring association report; do
  sqlite3 "$work/seeds/data/$module.sqlite" .dump >"$fixtures/expected/$module.sql"
done

for file in "$fixtures"/options/*.xml; do
  perl "$here/options.pl" "$file" >"$fixtures/expected/options-$(basename "$file" .xml).json"
done
