#!/usr/bin/env bash
# Verify exported packages without installing anything on the host.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = "/ {print $2; exit}' Cargo.toml)
if error=$(bash scripts/package.sh "v$version-invalid" 2>&1); then
    echo 'Accepted a mismatched release tag' >&2
    exit 1
fi
grep -Fq 'Expected release tag' <<<"$error"
cd dist
sha256sum --check SHA256SUMS
arch="kijanka-$version-1-x86_64.pkg.tar.zst"
deb="kijanka_${version}-1_amd64.deb"
sources="kijanka-$version-source.tar.gz"
for file in "$arch" "$deb" "$sources"; do
    grep -Fxq "$(sha256sum "$file")" SHA256SUMS
done
[[ $(dpkg-deb -f "$deb" Version) == "$version-1" ]]
[[ $(dpkg-deb -f "$deb" Architecture) == amd64 ]]
[[ $(dpkg-deb -f "$deb" Recommends) == ffmpeg ]]
info=$(bsdtar -xOf "$arch" .PKGINFO)
grep -Fxq "pkgver = $version-1" <<<"$info"
grep -Fxq 'arch = x86_64' <<<"$info"
grep -q '^optdepend = ffmpeg:' <<<"$info"
tar -tzf "$sources" | grep -E '/vendor/rawler-[^/]+/Cargo.toml$' >/dev/null
# Byte equality preserves the checkout's tested links and anchors.
work=$(mktemp -d "$PWD/.verify.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/arch" "$work/source"
bsdtar -xf "$arch" -C "$work/arch"
dpkg-deb -x "$deb" "$work/deb"
tar -xzf "$sources" -C "$work/source"
src="$work/source/kijanka-$version"
cd ..
for tree in "$work"/{arch,deb}/usr/share/doc/kijanka "$src"; do
    for path in README.md LICENSE tests/ssh.sh .github/workflows/release.yml packaging/arch/PKGBUILD packaging/debian/build.sh; do
        cmp "$path" "$tree/$path"
    done
    git ls-files -z -- 'docs/*.md' docs/kijanka.{png,svg} |
        while IFS= read -r -d '' path; do cmp "$path" "$tree/$path"; done
done
git ls-files -z -- 'src/*.rs' 'tests/*.sh' 'tests/*.rs' scripts/package.sh \
    packaging/{Dockerfile,*.sh} Cargo.{toml,lock} mise.toml .pre-commit-config.yaml |
    while IFS= read -r -d '' path; do cmp "$path" "$src/$path"; done
# Catch extra inputs too, including ignored files accidentally picked up locally.
for dir in src docs tests; do
    (cd "$src" && find "$dir" -type f -print0) | LC_ALL=C sort -z > "$work/actual"
    git ls-files -z -- "$dir/*.rs" "$dir/*.sh" "$dir/*.md" "$dir/kijanka.png" "$dir/kijanka.svg" |
        LC_ALL=C sort -z > "$work/expected"
    cmp "$work/expected" "$work/actual"
done
diff -qr patches "$src/patches"
for notices in "$src/THIRD-PARTY.txt" \
    "$work/arch/usr/share/licenses/kijanka/THIRD-PARTY.txt" \
    "$work/deb/usr/share/doc/kijanka/copyright"; do
    for license in patches/*/LICENSE*; do
        grep -Fxq -- "--- $license ---" "$notices"
    done
done
test -s "$src/THIRD-PARTY.txt"
test -s "$src/.cargo/config.toml"
echo 'Verified metadata, checksums, installed documents and source build inputs'
