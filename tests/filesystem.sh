#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh

for tool in empty-files empty-folders big-files temporary invalid-symlinks; do
    case $tool in
        empty-files) name=zero; why="zero bytes"; touch "$base/data/$name" "$base/ref/$name" ;;
        empty-folders) name=vacant; why="empty tree"; mkdir -p "$base"/{data,ref}/vacant/nested ;;
        big-files) name=large; why="8192 bytes"; truncate -s 8192 "$base/data/$name"; truncate -s 9000 "$base/ref/$name" ;;
        temporary) name=old.TMP; why="suffix .tmp"; echo x > "$base/data/$name"; touch "$base/ref/$name" ;;
        invalid-symlinks)
            name=dangling; why="missing target"
            ln -s ./missing "$base/data/$name"
            ln -s ./missing "$base/ref/$name"
            ;;
    esac
    begin "$tool"
    expect 'Scan complete · 1 item ·'
    expect "$why"
    send i
    expect 'File details'
    expect "$name"
    send Escape
    expect 'item · scan order'
    send Space o
    expect 'Operations on ALL'
    if screen | grep -q 'hardlinks'; then echo 'Offered invalid action' >&2; exit 1; fi
    send Enter
    expect 'Review file operations'
    expect "$name"
    [[ -e "$base/data/$name" || -L "$base/data/$name" ]]
    send Y
    expect 'OK '
    send Escape
    expect 'Batch ended · 0 items left'
    [[ ! -e "$base/data/$name" && ! -L "$base/data/$name" ]]
    [[ -e "$base/ref/$name" || -L "$base/ref/$name" ]]
    [[ -e "$base/share/Trash/files/$name" || -L "$base/share/Trash/files/$name" ]]
    end_session
    echo "$tool: selected and trashed; reference intact"
done
