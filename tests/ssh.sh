#!/usr/bin/env bash
# Real OpenSSH PTY over pipes (no listening socket), inside a private tmux server.
set -euo pipefail
umask 077
bin=$(realpath "${1:-target/debug/kijanka}")
sshd=$(command -v sshd)
[[ -x $bin && -x $sshd && $EUID -ne 0 ]] || { echo 'Build first, then run as an unprivileged user.' >&2; exit 1; }
mkdir -p .tmp
fixture=$(mktemp -d "$PWD/.tmp/ssh-test.XXXXXXXX")
cd "$fixture"
tm() { tmux -S "$fixture/server" "$@"; }
cleanup() {
    tm kill-server 2>/dev/null || true
    rm -rf -- "$fixture"
}
trap cleanup EXIT
# Avoid interpolating arbitrary checkout paths into OpenSSH shell commands.
[[ $fixture =~ ^/[a-zA-Z0-9._/-]+$ && $bin =~ ^/[a-zA-Z0-9._/-]+$ && $sshd =~ ^/[a-zA-Z0-9._/-]+$ ]] || exit 1
mkdir data ref conf cache trash
printf 'keyboard fixture' > data/a.txt
cp data/a.txt data/b.txt
cp data/a.txt ref/protected.txt
ssh-keygen -q -t ed25519 -N '' -f host
ssh-keygen -q -t ed25519 -N '' -f client
printf 'fixture %s\n' "$(<host.pub)" > known
printf '%s\n' "HostKey $fixture/host" "AuthorizedKeysFile $fixture/client.pub" \
    'StrictModes no' 'AuthenticationMethods publickey' 'PermitUserEnvironment no' \
    'PermitUserRC no' 'DisableForwarding yes' 'PasswordAuthentication no' 'UsePAM no' \
    "ForceCommand cd $fixture && env XDG_CONFIG_HOME=$fixture/conf XDG_CACHE_HOME=$fixture/cache XDG_DATA_HOME=$fixture/trash $bin --protocol text --scan data --reference ref" > sshd_config
sshcmd="ssh -F /dev/null -tt -o 'ProxyCommand=$sshd -i -e -f $fixture/sshd_config' -o IdentitiesOnly=yes -o IdentityAgent=none -i $fixture/client -o UserKnownHostsFile=$fixture/known -o StrictHostKeyChecking=yes -o BatchMode=yes fixture"
expect_text() {
    local screen
    screen=$(tm capture-pane -p)
    [[ $screen == *"$1"* ]] || { printf 'Expected %s\n%s\n' "$1" "$screen" >&2; exit 1; }
}
tm -f /dev/null new-session -d -x 80 -y 24 "$sshcmd; echo status=\$?; sleep 15"
sleep 1.5
expect_text 'Scan complete'
expect_text 'REF K'
tm send-keys a
sleep .3
tm send-keys Enter / b . t x t Enter
sleep .3
tm send-keys d
sleep .4
expect_text '1 hidden marks included'
expect_text 'HIDDEN '
test -f data/a.txt && test -f data/b.txt
tm resize-window -x 135 -y 35
tm send-keys Y
sleep .6
expect_text 'Report'
cmp trash/Trash/files/a.txt ref/protected.txt
cmp trash/Trash/files/b.txt ref/protected.txt
test ! -f data/a.txt && test ! -f data/b.txt
tm send-keys Escape
sleep .2
tm send-keys q
sleep .6
expect_text 'status=0'
# Interrupt a second real process during a large scan. Compare terminal flags
# in the parent shell instead of trusting an exit code as proof of restoration.
truncate -s 1G data/large-a data/large-b
tm new-window -n interrupted "before=\$(stty -g); env XDG_CONFIG_HOME=$fixture/conf XDG_CACHE_HOME=$fixture/cache XDG_DATA_HOME=$fixture/trash $bin --protocol text --scan data </dev/tty & pid=\$!; echo \$pid > $fixture/pid; wait \$pid; [ \"\$before\" = \"\$(stty -g)\" ] && echo restored; sleep 15"
sleep .2
expect_text '^C stop'
pid=$(<pid)
[[ $(readlink "/proc/$pid/exe") == "$bin" ]]
kill -TERM "$pid"
sleep .5
expect_text 'restored'
[[ -f data/large-a && -f data/large-b ]]
echo 'SSH review, trash, resize and interruption checks passed.'
