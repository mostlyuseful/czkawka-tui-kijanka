#!/usr/bin/env bash
# Source from a fixture test. Run only the compiled binary, on a private tmux
# server and with a private profile/cache/trash, at ordinary SSH dimensions.
set -euo pipefail
export LC_ALL=C.UTF-8
bin=$PWD/target/debug/kijanka
mkdir -p .tmp
base=$(mktemp -d "$PWD/.tmp/terminal.XXXXXXXX")
export HOME=$base XDG_CONFIG_HOME=$base/config XDG_CACHE_HOME=$base/cache XDG_DATA_HOME=$base/share
unset CZKAWKA_CACHE_PATH CZKAWKA_CONFIG_PATH
tm() { tmux -S "$base/socket" -f /dev/null "$@"; }
finish() {
    tm kill-server 2>/dev/null || true
    if [[ $base == "$PWD"/.tmp/terminal.???????? && -O $base ]]; then
        rm -rf -- "$base"
    fi
}
trap finish EXIT
begin() {
    local tool=$1
    shift
    tm new-session -d -x 80 -y 24 -s fixture "$bin" --scan --protocol text --tool "$tool" "$base/data" --reference "$base/ref" "$@"
}
screen() { tm capture-pane -pt fixture; }
expect() {
    local end=$((SECONDS + 12))
    while ! screen | grep -Fq -- "$1"; do
        if (( SECONDS > end )); then
            echo "Missing: $1" >&2
            screen
            exit 1
        fi
        sleep .04
    done
}
send() { tm send-keys -t fixture "$@"; }
palette() { send -l ":$1"; send Enter; }
end_session() {
    send q
    local end=$((SECONDS + 4))
    while tm has-session -t fixture 2>/dev/null; do
        (( SECONDS <= end )) || exit 1
        sleep .05
    done
}
mkdir "$base"/{data,ref}
