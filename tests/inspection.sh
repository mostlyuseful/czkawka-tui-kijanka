#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh
printf '{' > "$base/data/broken.json"
printf '{' > "$base/data/unreadable.json"
chmod 000 "$base/data/unreadable.json"
printf '{"test":1}' > "$base/data/valid.json"
printf '[' > "$base/ref/protected.json"
begin broken-files
expect 'Scan complete · 1 item ·'
expect 'broken.json'
expect 'Markup: EOF'
send w
expect 'Unreadable'
send Escape
expect 'item · scan order'
send Space d
expect 'Review file operations'
send Y
expect 'OK '
send Escape
expect 'Batch ended'
[[ ! -e $base/data/broken.json && -f $base/data/valid.json && -f $base/ref/protected.json ]]
end_session
echo 'Inspected malformed, valid, protected and inaccessible markup'

# Exercise both patched archive readers with valid and truncated inputs.
(
    cd "$base/data"
    zip -q good.zip valid.json
    zstd -q valid.json -o good.zst
    head -c 4 good.zip > truncated.zip
    head -c 4 good.zst > truncated.zst
)
begin broken-files
expect 'Scan complete · 2 items'
expect 'truncated.zip'
expect 'truncated.zst'
end_session
chmod 600 "$base/data/unreadable.json"
echo 'ZIP and Zstandard: accepted valid archives and identified both truncated inputs'

printf 'data' > "$base/data/test.TXT"
printf 'ref' > "$base/ref/protected.TXT"
begin bad-names
expect 'Scan complete · 1 item ·'
expect '→ test.txt'
send Space o Enter
expect 'Rename in place'
send Y
expect 'OK '
[[ $(< "$base/data/test.txt") == data && -f $base/ref/protected.TXT ]]
send Escape
expect 'Batch ended'
end_session
echo 'Corrected filename, reference preserved'

# A generated PNG, an extensionless copy and a mismatched copy.
ffmpeg -v error -f lavfi -i 'testsrc=size=32x32' -frames:v 1 -threads 1 "$base/data/source.png"
cp "$base/data/source.png" "$base/data/image.jpg"
cp "$base/data/image.jpg" "$base/ref/image.jpg"
cp "$base/data/image.jpg" "$base/data/unknown"
begin bad-extensions
expect 'Scan complete · 1 item ·'
expect '→ image.png'
send Space
expect '1 marked'
palette rename
expect 'Rename in place'
[[ -e $base/data/image.jpg && ! -e $base/data/image.png ]]
send Y
expect 'OK '
send Escape
expect 'Batch ended'
cmp "$base/data/image.png" "$base/data/source.png"
[[ -e $base/ref/image.jpg && -e $base/data/unknown ]]
end_session
echo 'Corrected extension with identical bytes; protected and ambiguous files untouched'
