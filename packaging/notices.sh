#!/usr/bin/env bash
set -euo pipefail
printf '\nThird-party Rust dependencies (see matching source archive for full sources)\n'
cargo tree --frozen --edges normal --prefix none --format '{p} {l}' --no-dedupe | LC_ALL=C sort -u
printf '\nLocal dependency changes:\n'
cat patches/README.md
find vendor patches -mindepth 2 -maxdepth 2 -type f \( -iname 'license*' -o -iname 'copying*' -o -iname 'notice*' \) -print0 |
    LC_ALL=C sort -z | while IFS= read -r -d '' file; do
        printf '\n--- %s ---\n' "$file"
        cat "$file"
    done
