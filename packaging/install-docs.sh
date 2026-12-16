#!/usr/bin/env bash
set -euo pipefail
dest="$1/usr/share/doc/kijanka"
install -Dm644 -t "$dest" README.md LICENSE
find docs -type f \( -name '*.md' -o -name '*.svg' -o -name '*.png' \) -print0 |
    while IFS= read -r -d '' path; do
        install -Dm644 "$path" "$dest/$path"
    done
# Links to these examples are relative to the installed README.
for path in .github/workflows/release.yml packaging/arch/PKGBUILD packaging/debian/build.sh tests/ssh.sh; do
    install -Dm644 "$path" "$dest/$path"
done
