#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh

for tool in name size; do
    printf 'first' > "$base/data/match"
    printf 'other' > "$base/ref/match"
    begin "$tool"
    expect 'Scan complete · 1 group'
    expect 'UNVERIFIED'
    expect 'REF K'
    send Space
    expect '1 marked'
    send o
    expect 'Operations on ALL'
    if screen | grep -q 'hardlinks'; then exit 1; fi
    send Enter
    expect 'NOT proof of equal content'
    send Y
    expect 'SKIP'
    [[ $(< "$base/data/match") == first && $(< "$base/ref/match") == other ]]
    cp "$base/ref/match" "$base/data/match"
    send Escape
    expect 'Batch ended'
    send s
    expect 'Scan preflight'
    send Enter
    expect 'Scan complete · 1 group'
    send Space d
    expect 'Review file operations'
    send Y
    expect 'OK '
    [[ ! -e "$base/data/match" && $(< "$base/ref/match") == other ]]
    send Escape
    expect 'Batch ended'
    end_session
    echo "$tool: unequal content blocked, equivalent copy trashed"
done
