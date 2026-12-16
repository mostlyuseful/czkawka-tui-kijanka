#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
revision=$(git rev-parse --verify HEAD)
version=$(git show "$revision:Cargo.toml" | awk -F '"' '/^version = "/ {print $2; exit}')
rust=$(git show "$revision:mise.toml" | awk -F '"' '/^rust = "/ {print $2; exit}')
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || ! $rust =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo 'Expected stable Cargo and Rust versions (X.Y.Z)' >&2
    exit 1
fi
if (( $# > 1 )) || { (( $# == 1 )) && [[ $1 != "v$version" ]]; }; then
    echo "Expected release tag v$version from Cargo.toml" >&2
    exit 1
fi
status=$(git status --porcelain --untracked-files=normal --ignore-submodules=none)
if [[ -n $status ]]; then
    echo 'Release builds require a clean Git working tree (including untracked files)' >&2
    exit 1
fi
image=$(git show "$revision:packaging/Dockerfile" | awk '/^FROM rust:/ {print $2}')
if [[ $image != "rust:$rust-slim-trixie@"* || ! ${image#*@} =~ ^sha256:[a-f0-9]{64}$ ]]; then
    echo "Expected a Rust $rust image matching mise.toml" >&2
    exit 1
fi
# A failed or unavailable RustSec check must stop both local and CI releases.
git show "$revision:Cargo.lock" | cargo audit --file -
mkdir -p dist
stage=$(mktemp -d dist/.build.XXXXXXXX)
trap 'rm -rf -- "$stage"' EXIT
# Archive immutable blobs from the audited commit, never paths from the filesystem.
git archive --format=tar "$revision" -- \
    Cargo.toml Cargo.lock README.md LICENSE mise.toml .pre-commit-config.yaml \
    .github/workflows/release.yml scripts/package.sh \
    packaging/{Dockerfile,notices.sh,install-docs.sh,arch/PKGBUILD,debian/build.sh} \
    patches 'src/*.rs' 'docs/*.md' docs/kijanka.{png,svg} 'tests/*.rs' 'tests/*.sh' |
    docker buildx build --builder default --platform linux/amd64 --progress plain \
        --build-arg "VERSION=$version" \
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
