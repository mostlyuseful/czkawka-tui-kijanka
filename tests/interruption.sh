#!/usr/bin/env bash
# Linux PTY integration test: interrupt a real two-file copy before publication.
set -euo pipefail
umask 077
bin=$(realpath "${1:-target/debug/kijanka}")
[[ -x $bin ]] || { echo 'Build kijanka first.' >&2; exit 1; }
command -v inotifywait >/dev/null || { echo 'Install inotify-tools.' >&2; exit 1; }
mkdir -p .tmp
fixture=$(mktemp -d "$PWD/.tmp/interruption.XXXXXXXX")
cd "$fixture"
unset TMUX TMUX_PANE
tm() { tmux -S "$fixture/server" "$@"; }
own_child() {
    [[ $1 =~ ^[1-9][0-9]*$ && $(readlink "/proc/$1/exe") == "$bin" &&
        $(readlink "/proc/$1/cwd") == "$fixture" &&
        $(awk '/^PPid:/ {print $2}' "/proc/$1/status") == "$parent" ]]
}
cleanup() {
    if [[ -s pid && -n ${parent:-} ]] && own_child "$(<pid)"; then
        local child
        child=$(<pid)
        kill -TERM "$child" 2>/dev/null || true
        for _ in {1..30}; do
            own_child "$child" || break
            sleep .05
        done
        if own_child "$child"; then kill -KILL "$child" 2>/dev/null || true; fi
    fi
    if [[ -n ${watcher:-} ]]; then
        kill -HUP "$watcher" 2>/dev/null || true
        wait "$watcher" 2>/dev/null || true
    fi
    tm kill-server 2>/dev/null || true
    rm -rf -- "$fixture"
}
trap cleanup EXIT
mkdir data ref dest conf cache trash
export XDG_CONFIG_HOME=$fixture/conf XDG_CACHE_HOME=$fixture/cache XDG_DATA_HOME=$fixture/trash
truncate -s 128M data/a data/b ref/protected expected

expect_text() {
    local screen deadline=$((SECONDS + 6))
    while (( SECONDS < deadline )); do
        screen=$(tm capture-pane -p)
        [[ $screen == *"$1"* ]] && return
        sleep .03
    done
    printf 'Expected %s\n%s\n' "$1" "$screen" >&2
    exit 1
}
# The pane shell expands its own PID and status variables.
# shellcheck disable=SC2016
parent=$(tm -f /dev/null new-session -d -P -F '#{pane_pid}' -x 120 -y 32 bash -c '
    stty -g > before || exit 1
    "$0" --protocol text --scan --sampled --sample-bytes 1K data --reference ref </dev/tty &
    pid=$!
    echo "$pid" > pid
    wait "$pid"
    status=$?
    stty -g > after || exit 1
    echo "exited=$status"
    sleep 12
' "$bin")
expect_text 'Scan complete'
expect_text 'REF K'
# Mark both non-reference files, choose copy and disable folder preservation.
tm send-keys a
expect_text '→ 2 marked'
tm send-keys Enter o Down Enter Enter d e s t Enter Down Space Down Space Down Down Enter
expect_text 'Copy — retain sources'
expect_text '2 marks (including hidden)'
tm send-keys Y
expect_text 'Samples can miss differences'

# Wait for watch installation before accepting the sampled plan. Keep watching
# through exit to catch even a short-lived second stage or published rename.
LC_ALL=C inotifywait -m -e create,moved_to --format '%e %f' dest >events 2>watch.log &
watcher=$!
deadline=$((SECONDS + 3))
until grep -q 'Watches established' watch.log; do
    (( SECONDS < deadline )) || { grep . watch.log >&2; exit 1; }
    sleep .02
done
tm send-keys R
deadline=$((SECONDS + 6))
until read -r event stage <events; do
    (( SECONDS < deadline )) || { echo 'No staged copy observed' >&2; exit 1; }
    sleep .005
done
[[ $event == CREATE && $stage == .kijanka-copy-* ]]
pid=$(<pid)
own_child "$pid"
while [[ ! -s dest/$stage ]]; do
    (( SECONDS < deadline )) || { echo 'No staged bytes observed' >&2; exit 1; }
    sleep .005
done
bytes=$(stat -c %s "dest/$stage")
(( 0 < bytes && bytes < 128 * 1024 * 1024 ))
kill -TERM "$pid"
expect_text 'exited=0'
cmp before after
# This marker drains preceding inotify events. No second stage or final name
# should ever have appeared, and the interrupted stage must have been removed.
touch dest/finished
deadline=$((SECONDS + 3))
until grep -qx 'CREATE finished' events; do
    (( SECONDS < deadline )) || exit 1
    sleep .02
done
printf 'CREATE %s\nCREATE finished\n' "$stage" | diff -u - events
rm dest/finished
rmdir dest
for file in data/a data/b ref/protected; do
    cmp expected "$file"
done
echo "Observed $bytes staged bytes before TERM; originals intact and terminal restored."
