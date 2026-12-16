#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh

# Hold the worker at its external-change check, not the terminal thread.
mkdir -p "$base/config/kijanka"
config="$base/config/kijanka/config.toml"
printf '# initial\n' > "$config"
tm new-session -d -x 100 -y 24 -s fixture "$bin" --protocol text "$base/data"
expect 'CLI overrides'

stall_save() {
    mv "$config" "$base/previous"
    mkfifo "$config"
    send r n
    expect 'Save as profile'
    send -l "$1"
    send Enter
    expect 'Saving profile'
}
release_save() {
    printf '%s\n' "$1" | timeout 4 tee "$config" >/dev/null
}
stall_save rejected
send '?'
expect 'Commands · arrows'
send Escape
expect 'Next scan'
release_save '# changed outside'
expect 'changed externally'
[[ -p $config ]]
# Restore the original snapshot to permit another save.
mv -T "$base/previous" "$config"
send Escape
expect 'Next scan'
stall_save accepted
send q
expect 'Waiting for profile save before quitting'
release_save '# initial'
deadline=$((SECONDS + 5))
while tm has-session -t fixture 2>/dev/null; do
    (( SECONDS <= deadline )) || exit 1
    sleep .05
done
[[ -f $config ]]
grep -Fq '[profiles.accepted]' "$config"
if grep -Fq '[profiles.rejected]' "$config"; then exit 1; fi
echo 'Profile writes: help responsive, conflict reported, quit drained accepted save'
