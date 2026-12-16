#!/usr/bin/env bash
# Run inside the Debian 13 build stage, from the project root.
set -euo pipefail
version=$1
out=$2
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
install -Dm755 target/release/kijanka "$root/usr/bin/kijanka"
strip --strip-unneeded "$root/usr/bin/kijanka"
bash packaging/install-docs.sh "$root"
cat LICENSE THIRD-PARTY.txt > "$root/usr/share/doc/kijanka/copyright"
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: kijanka
Version: $version-1
Architecture: amd64
Section: utils
Priority: optional
Maintainer: Kijanka contributors <kijanka@users.noreply.github.com>
Depends: libc6 (>= 2.41), libgcc-s1
Recommends: ffmpeg
Description: SSH-friendly terminal frontend for Czkawka
 Scan for duplicates, compare media and review file operations interactively.
EOF
deb="$out/kijanka_${version}-1_amd64.deb"
dpkg-deb --root-owner-group --build "$root" "$deb"
