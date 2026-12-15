#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh
gen() { ffmpeg -v error -nostdin -threads 1 -filter_threads 1 -f lavfi -i "$@" ; }
gen testsrc=size=320x240 -frames:v 1 "$base/ref/original.png"
gen testsrc=size=320x240 -vf 'scale=256:192' -frames:v 1 "$base/data/resize.png"
gen testsrc2=size=320x240 -frames:v 1 "$base/data/different.png"
begin similar-images
expect 'Scan complete · 1 group'
expect 'Hamming'
expect 'Δ'
expect 'REF K'
if screen | grep -q 'different.png'; then exit 1; fi
send P
expect 'Png'
[[ $(screen | grep -o 'Preview · Text' | wc -l) == 2 ]]
tm resize-window -t fixture -x 128 -y 35
expect '320×240'
expect '256×192'
send P
expect 'Hamming'
send Down Space d
expect 'Individual media may be UNIQUE'
send Y
expect 'U accept unique-file risk'
send U
expect 'OK '
[[ -f $base/ref/original.png && -f $base/data/different.png && ! -e $base/data/resize.png ]]
send Escape
expect 'Batch ended'
end_session
echo "Images: resized match and unrelated control, text comparison, confirmed trash"

gen 'sine=frequency=440:duration=2' -metadata artist=Kijanka -metadata title=Track "$base/ref/one.flac"
gen 'sine=frequency=430:duration=3' -metadata artist=Kijanka -metadata title=Track "$base/data/two.flac"
gen 'sine=frequency=220:duration=3' -metadata artist=Kijanka -metadata title=Other "$base/data/three.flac"
begin same-music
expect 'Scan complete · 1 group'
expect 'tags: title + artist'
expect 'Kijanka — Track'
if screen | grep -q 'three.flac'; then exit 1; fi
end_session
echo "Music: selected tag match only"

gen 'testsrc2=size=320x240:rate=8:duration=70' -c:v libx264 -preset ultrafast -threads 2 "$base/ref/base.mp4"
cp "$base/ref/base.mp4" "$base/data/second.mp4"
gen 'testsrc=size=320x240:rate=8:duration=70' -c:v libx264 -preset ultrafast -threads 2 "$base/data/different.mp4"
begin similar-videos
expect 'Scan complete · 1 group'
expect 'visual · tolerance'
if screen | grep -q 'different.mp4'; then exit 1; fi
send P
expect '320×240'
send P
expect 'visual · tolerance'
end_session
echo "Videos: visual windows and text preview"
# Fingerprint content independent of the title / artist tags.
gen 'anoisesrc=color=pink:duration=30:seed=91' -metadata artist=X -metadata title=A "$base/ref/audio.flac"
cp "$base/ref/audio.flac" "$base/data/content.flac"
mkdir -p "$base/config/kijanka"
printf '[last.music]\naudio = true\n' > "$base/config/kijanka/config.toml"
begin same-music
expect 'audio fingerprint'
expect 'content.flac'
expect 'REF K'
end_session
echo 'Music: audio content comparison'
