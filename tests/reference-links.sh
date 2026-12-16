#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh

for tool in hash sampled; do
    for op in hardlink symlink; do
        source_file="$base/data/$tool-$op"
        original="$base/ref/$tool-$op"
        printf '%s-%s' "$tool" "$op" > "$source_file"
        cp "$source_file" "$original"
        source_id=$(stat -c %i "$source_file")
        ref_id=$(stat -c %i "$original")
        begin "$tool"
        expect 'Scan complete · 1 group'
        expect 'REF K'
        send Space
        expect '1 marked'
        palette "$op"
        expect 'REFERENCE LINKS'
        send Y
        if [[ $tool == sampled ]]; then
            expect 'R accept sampled'
            send R
        fi
        expect 'Writes through links can change protected references'
        send Y
        expect 'Review file operations'
        [[ $(stat -c %i "$source_file") == "$source_id" && $(stat -c %h "$original") == 1 ]]
        # Even on the same review, cancelling L must reset sample consent.
        send Y
        if [[ $tool == sampled ]]; then
            expect 'R accept sampled'
            send R
        fi
        expect 'L allow reference links'
        send L
        expect 'OK '
        [[ $(stat -c %i "$original") == "$ref_id" && $(< "$original") == "$tool-$op" ]]
        if [[ $op == hardlink ]]; then
            [[ ! -L "$source_file" && $(stat -c %i "$source_file") == "$ref_id" ]]
        else
            [[ $(readlink "$source_file") == "$original" ]]
        fi
        send Escape
        expect 'Batch ended'
        end_session
        echo "$tool/$op: separate consent, cancellation, target and original verified"
    done
done
