#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh
mkdir -p "$base/config/kijanka"
config=$base/config/kijanka/config.toml
printf '[last]\nignored_tags=["Make"]\n' > "$config"

# libjxl (cjxl/djxl) is independent of the application's jxl-oxide decoder.
magick -size 96x48 gradient:navy-orange -depth 16 "$base/source.png"
photo="$base/data/photo.jxl"
out="$base/data/photo.czkawka_cleaned_exif.jxl"
cjxl --num_threads=1 -e 3 -d 0 --container=1 "$base/source.png" "$photo"
exiftool -q -overwrite_original -Make=Kijanka -Artist=Remove "$photo"
cp "$photo" "$base/ref/original.jxl"
djxl --num_threads=1 --bits_per_sample=16 "$photo" "$base/before.ppm"
[[ $(exiftool -s3 -Artist "$photo") == Remove ]]

review() {
    begin exif-removal
    expect 'Scan complete · 1 item'
    send Space o Enter
    expect 'Review file operations'
    expect 'Artist'
}
review
expect 'New files beside originals'
[[ ! -e $out ]]
send Y
expect 'OK '
cmp "$photo" "$base/ref/original.jxl"
djxl --num_threads=1 --bits_per_sample=16 "$out" "$base/after.ppm"
cmp "$base/before.ppm" "$base/after.ppm"
[[ $(exiftool -s3 -Make "$out") == Kijanka && -z $(exiftool -s3 -Artist "$out") ]]
send Escape
end_session
echo "JPEG XL: decoded 16-bit pixels identical, Make retained, Artist removed"
mv "$out" "$base/clean.jxl"

# The common remove-all case must also work in explicit replacement mode.
printf '[last.exif]\nreplace=true\n' > "$config"
review
expect 'REPLACE'
cmp "$photo" "$base/ref/original.jxl"
send Y
expect 'OK '
djxl --num_threads=1 --bits_per_sample=16 "$photo" "$base/replaced.ppm"
cmp "$base/before.ppm" "$base/replaced.ppm"
[[ -z $(exiftool -s3 -Make -Artist "$photo") && ! -e $out ]]
send Escape
end_session
echo "JPEG XL: confirmed replacement removed both tags, pixels identical"

# Corrupt only the image codestream; leave the EXIF box readable by Core.
cp "$base/ref/original.jxl" "$photo"
printf '[last]\nignored_tags=["Make"]\n[last.exif]\nreplace=true\n' > "$config"
reject() {
    local original=$base/bad.jxl
    cp "$photo" "$original"
    local inode
    inode=$(stat -c %i "$photo")
    review
    expect 'REPLACE'
    tm resize-window -x 200 -y 28
    expect "$(printf '─%.0s' {1..190})┘"
    send Y
    expect 'JPEG XL validation failed'
    expect 'FAILED'
    if [[ -n ${1:-} ]]; then expect "$1"; fi
    cmp "$original" "$photo"
    [[ $(stat -c %i "$photo") == "$inode" && ! -e $out ]]
    if compgen -G "$base/data/.kijanka-*" >/dev/null; then exit 1; fi
    send Escape
    end_session
}
offset=$(LC_ALL=C grep -abo -m1 'jxlc' "$photo" | head -1 | cut -d: -f1)
printf '\x00\x00' | dd of="$photo" bs=1 seek=$((offset+4)) conv=notrunc status=none
if djxl --num_threads=1 "$photo" "$base/invalid.ppm" 2>/dev/null; then exit 1; fi
reject
echo "JPEG XL: undecodable image rejected without replacement"

magick -size 32x24 -delay 12 xc:green xc:yellow -loop 0 "$base/animated.gif"
cjxl --num_threads=1 -e 3 -d 0 --container=1 "$base/animated.gif" "$base/animated.jxl"
mv "$base/animated.jxl" "$photo"
exiftool -q -overwrite_original -Make=Kijanka -Artist=Remove "$photo"
jxlinfo "$photo" | grep -F 'JPEG XL animation'
reject 'requires one complete JPEG XL still'
echo "JPEG XL: animation rejected without replacement"
