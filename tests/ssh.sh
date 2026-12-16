#!/usr/bin/env bash
# Real OpenSSH PTY over pipes (no listening socket), inside a private tmux server.
set -euo pipefail
umask 077
bin=$(realpath "${1:-target/debug/kijanka}")
interrupt_test=$(realpath tests/interruption.sh)
sshd=$(command -v sshd)
[[ -x $bin && -x $sshd && $EUID -ne 0 ]] || { echo 'Build first, then run as an unprivileged user.' >&2; exit 1; }
mkdir -p .tmp
fixture=$(mktemp -d "$PWD/.tmp/ssh-test.XXXXXXXX")
cd "$fixture"
tm() { tmux -S "$fixture/server" "$@"; }
cleanup() {
    tm kill-server 2>/dev/null || true
    for marker in ssh.pid pid; do
        if [[ -s $marker ]]; then
            local pid
            pid=$(<"$marker")
            if [[ $pid =~ ^[0-9]+$ && $(readlink "/proc/$pid/exe") == "$bin" && $(readlink "/proc/$pid/cwd") == "$fixture" ]]; then
                kill -KILL "$pid" 2>/dev/null || true
            fi
        fi
    done
    rm -rf -- "$fixture"
}
trap cleanup EXIT
# Avoid interpolating arbitrary checkout paths into OpenSSH shell commands.
[[ $fixture =~ ^/[a-zA-Z0-9._/-]+$ && $bin =~ ^/[a-zA-Z0-9._/-]+$ && $sshd =~ ^/[a-zA-Z0-9._/-]+$ ]] || exit 1
mkdir -p data ref conf/kijanka cache trash
printf '%s\n' '[bindings]' 'setup_scan = "S"' 'profile_new = "N"' 'selection_apply = "A"' > conf/kijanka/config.toml
mode=(--protocol text)
if [[ ${KIJANKA_MEDIA_SSH:-0} == 1 ]]; then
    mode=(--tool similar-images --protocol blocks)
    ffmpeg -v error -f lavfi -i testsrc=size=320x240 -frames:v 1 -threads 1 ref/photo.png
    cp ref/photo.png data/copy.png
fi
printf 'keyboard fixture' > data/a.txt
cp data/a.txt data/b.txt
cp data/a.txt ref/protected.txt
printf 'second' > data/c.bin
cp data/c.bin ref/other.bin
ssh-keygen -q -t ed25519 -N '' -f host
ssh-keygen -q -t ed25519 -N '' -f client
printf 'fixture %s\n' "$(<host.pub)" > known
printf '%s\n' "HostKey $fixture/host" "AuthorizedKeysFile $fixture/client.pub" \
    'StrictModes no' 'AuthenticationMethods publickey' 'PermitUserEnvironment no' \
    'PermitUserRC no' 'DisableForwarding yes' 'PasswordAuthentication no' 'UsePAM no' \
    "ForceCommand cd $fixture && echo \$\$ > ssh.pid && exec env XDG_CONFIG_HOME=$fixture/conf XDG_CACHE_HOME=$fixture/cache XDG_DATA_HOME=$fixture/trash $bin ${mode[*]} --scan data --reference ref" > sshd_config
sshcmd="ssh -F /dev/null -tt -o 'ProxyCommand=$sshd -i -e -f $fixture/sshd_config' -o IdentitiesOnly=yes -o IdentityAgent=none -i $fixture/client -o UserKnownHostsFile=$fixture/known -o StrictHostKeyChecking=yes -o BatchMode=yes fixture"
expect_text() {
    local screen deadline=$((SECONDS+5))
    while ((SECONDS < deadline)); do
        screen=$(tm capture-pane -p)
        [[ $screen == *"$1"* ]] && return
        sleep .04
    done
    printf 'Expected %s\n%s\n' "$1" "$screen" >&2
    exit 1
}
tm -f /dev/null new-session -d -x 80 -y 24 "$sshcmd; echo status=\$?; sleep 15"
expect_text 'Scan complete'
expect_text 'REF K'
if [[ ${KIJANKA_MEDIA_SSH:-0} == 1 ]]; then
    expect_text 'Hamming'
    tm send-keys P
    expect_text 'Preview · Blocks'
    expect_text '▀'
    tm resize-window -x 128 -y 35
    expect_text 'Png · 320×240'
    expect_text '▀'
    rendered=$(tm capture-pane -p)
    [[ $(grep -o 'Preview · Blocks' <<<"$rendered" | wc -l) == 2 ]]
    tm send-keys q
    expect_text 'status=0'
    echo 'OpenSSH side-by-side image preview rendered at two sizes'
    exit 0
fi
# Exercise the tool selector on a narrow PTY, then return via the palette.
tm send-keys Tab Tab Down Enter
expect_text 'SAMPLED: differences'
tm send-keys S
expect_text 'Scan preflight'
tm send-keys Enter
expect_text 'Scan complete'
expect_text 'SAMPLED'
tm send-keys -l ':hash'
tm send-keys Enter
expect_text 'Hash · review options'
tm send-keys Escape
expect_text 'No results to review'
tm send-keys s
expect_text 'Scan preflight'
tm send-keys Enter
expect_text 'Scan complete'
expect_text 'REF K'
tm send-keys w
expect_text 'Precedence: exclude'
tm send-keys Escape
expect_text 'Next scan'
tm send-keys c
expect_text 'S scan'
tm send-keys '?'
expect_text 'S  Review effective roots'
tm send-keys Escape
expect_text 'S scan'
tm send-keys Down Down Down Enter
expect_text 'Tab complete'
tm send-keys Escape
expect_text 'S scan'
tm send-keys Escape
expect_text 'Next scan'
tm send-keys r N
expect_text 'Save as profile'
tm send-keys -l ssh-test
tm send-keys Enter
expect_text 'Profile saved'
tm send-keys r Down Enter
expect_text 'Loaded ssh-test'
tm send-keys c S
expect_text 'Scan preflight'
expect_text 'Reference '
tm send-keys Enter
expect_text 'Scan complete'
tm send-keys f
for _ in {1..60}; do
    if ! tm capture-pane -p | grep -q 'Next scan'; then break; fi
    sleep .04
done
if tm capture-pane -p | grep -q 'Next scan'; then exit 1; fi
expect_text 'REF K'
tm send-keys f
expect_text 'Next scan'
tm send-keys -l ':custom'
tm send-keys Enter
expect_text 'Custom · AND'
tm send-keys Down Enter
tm send-keys -l '*.txt'
tm send-keys Enter
expect_text '→ 2 marked'
tm send-keys A
expect_text '2 marked · 0 hidden'
tm send-keys / b . t x t Enter
expect_text '2 marked · 1 hidden'
tm send-keys d
expect_text '1 hidden marks included'
expect_text 'HIDDEN '
test -f data/a.txt && test -f data/b.txt
tm resize-window -x 135 -y 35
# Wait for the remote application, not just tmux, to finish redrawing the
# wider review before sending its destructive confirmation.
expect_text "$(printf '─%.0s' {1..130})┘"
expect_text 'Y execute'
expect_text 'HIDDEN '
tm send-keys Y
expect_text 'Report'
expect_text 'Batch ended'
cmp trash/Trash/files/a.txt ref/protected.txt
cmp trash/Trash/files/b.txt ref/protected.txt
test ! -f data/a.txt && test ! -f data/b.txt
# The hidden, unaffected group is still usable without another scan.
tm send-keys Escape
expect_text 'No matches'
tm send-keys Escape
expect_text 'c.bin'
expect_text '1 group ·'
tm send-keys -l ':select all'
tm send-keys Enter
expect_text '→ 1 marked'
tm send-keys Enter
expect_text '1 marked · 0 hidden'
tm send-keys -l ':trash'
tm send-keys Enter
expect_text '1 mark (including hidden)'
test -f data/c.bin
tm send-keys Y
expect_text 'Batch ended · 0 groups left'
cmp trash/Trash/files/c.bin ref/other.bin
test ! -f data/c.bin
tm send-keys Escape
expect_text 'No results to review'
tm send-keys q
expect_text 'status=0'
# Interrupt a second real process during a large scan. Compare terminal flags
# in the parent shell instead of trusting an exit code as proof of restoration.
truncate -s 1G data/large-a data/large-b
tm new-window -n interrupted "before=\$(stty -g); env XDG_CONFIG_HOME=$fixture/conf XDG_CACHE_HOME=$fixture/cache XDG_DATA_HOME=$fixture/trash $bin --protocol text --scan data </dev/tty & pid=\$!; echo \$pid > $fixture/pid; wait \$pid; [ \"\$before\" = \"\$(stty -g)\" ] && echo restored; sleep 15"
expect_text '^C stop'
pid=$(<pid)
[[ $(readlink "/proc/$pid/exe") == "$bin" ]]
kill -TERM "$pid"
expect_text 'restored'
[[ -f data/large-a && -f data/large-b ]]
# Abrupt client loss while the server is waiting for input must not orphan it.
tm new-window -n disconnect "$sshcmd"
# Both matching groups were trashed; neither large file has a reference.
expect_text 'No duplicates found'
pid=$(<ssh.pid)
[[ $(readlink "/proc/$pid/exe") == "$bin" && $(readlink "/proc/$pid/cwd") == "$fixture" ]]
tm kill-window -t disconnect
for _ in {1..60}; do
    [[ ! -e /proc/$pid/exe ]] && break
    if grep -q '^CoreDumping:[[:space:]]*1' "/proc/$pid/status" 2>/dev/null; then
        echo 'Abort during PTY shutdown' >&2
        exit 1
    fi
    sleep .05
done
if [[ -e /proc/$pid/exe ]]; then
    echo 'Process survived PTY hangup' >&2
    ps -L -p "$pid" -o pid,ppid,stat,tty,comm,wchan:30 >&2
    exit 1
fi
echo 'SSH setup, profiles, custom selection, review, trash, resize and disconnect checks passed.'
bash "$interrupt_test" "$bin"
