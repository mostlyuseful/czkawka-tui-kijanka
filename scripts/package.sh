#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = "/ {print $2; exit}' Cargo.toml)
rust=$(awk -F '"' '/^rust = "/ {print $2; exit}' mise.toml)
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || ! $rust =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo 'Expected stable Cargo and Rust versions (X.Y.Z)' >&2
    exit 1
fi
if (( $# > 1 )) || { (( $# == 1 )) && [[ $1 != "v$version" ]]; }; then
    echo "Expected release tag v$version from Cargo.toml" >&2
    exit 1
fi
# A failed or unavailable RustSec check must stop both local and CI releases.
cargo audit
mkdir -p dist
stage=$(mktemp -d dist/.build.XXXXXXXX)
trap 'rm -rf -- "$stage"' EXIT
# Pass an allowlist, not the checkout (which may contain private local fixtures).
{
    printf '%s\0' Cargo.toml Cargo.lock README.md LICENSE mise.toml .pre-commit-config.yaml \
        .github/workflows/release.yml scripts/package.sh \
        packaging/{Dockerfile,notices.sh,install-docs.sh,arch/PKGBUILD,debian/build.sh}
    find src docs tests -type f \( -name '*.rs' -o -name '*.md' -o -name '*.sh' \
        -o -path docs/kijanka.png -o -path docs/kijanka.svg \) -print0
} | tar -cf - --null -T - |
    docker buildx build --builder default --platform linux/amd64 --progress plain \
        --build-arg "VERSION=$version" --build-arg "RUST_IMAGE=rust:$rust-slim-trixie" \
        --file packaging/Dockerfile --output "type=local,dest=$stage" -
files=("kijanka-$version-1-x86_64.pkg.tar.zst" "kijanka_${version}-1_amd64.deb" "kijanka-$version-source.tar.gz")
(
    cd "$stage"
    sha256sum "${files[@]}" > SHA256SUMS
    sha256sum --check SHA256SUMS
    for file in "${files[@]}" SHA256SUMS; do
        mv -T -- "$file" "../$file"
    done
)
