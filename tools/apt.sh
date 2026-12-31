#!/bin/sh
# Make an apt repository with one package, signed with a key of gpg.
#
#     APT_SIGNING_KEY=… sh tools/apt.sh FOLDER PACKAGE.deb
#
# The key is private, in text, without a password. FOLDER receives the package, the
# indexes and `amcv2.gpg`, the public key that users give to apt.
set -eu

folder=$1
package=$2
GNUPGHOME=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "$GNUPGHOME"' EXIT
printf '%s\n' "$APT_SIGNING_KEY" | gpg --batch --quiet --import

name=$(dpkg-deb --field "$package" Package)
version=$(dpkg-deb --field "$package" Version)
pool=pool/main
index=dists/stable/main/binary-amd64
mkdir -p "$folder/$pool" "$folder/$index"
cp "$package" "$folder/$pool/${name}_${version}_amd64.deb"

cd "$folder"
dpkg-scanpackages --arch amd64 "$pool" > "$index/Packages"
gzip --keep --best --no-name "$index/Packages"
cd dists/stable
{
  echo "Origin: AMCv2"
  echo "Label: AMCv2"
  echo "Suite: stable"
  echo "Codename: stable"
  echo "Architectures: amd64"
  echo "Components: main"
  echo "Date: $(date --utc --rfc-email)"
  echo "SHA256:"
  for file in main/binary-amd64/Packages main/binary-amd64/Packages.gz; do
    echo " $(sha256sum "$file" | cut -d ' ' -f 1) $(stat --format %s "$file") $file"
  done
} > Release
gpg --batch --clearsign --output InRelease Release
gpg --batch --armor --detach-sign --output Release.gpg Release
cd - > /dev/null
gpg --batch --export --output amcv2.gpg
