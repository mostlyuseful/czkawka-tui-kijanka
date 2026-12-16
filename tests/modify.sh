#!/usr/bin/env bash
# shellcheck source=tests/terminal.sh
source tests/terminal.sh
dir=$base/data
mkdir -p "$base/config/kijanka"
config=$base/config/kijanka/config.toml
printf '[last]\nignored_tags=["Make"]\n' > "$config"
ffmpeg -v error -f lavfi -i testsrc=size=320x240 -frames:v 1 -threads 1 "$dir/photo.jpg"
exiftool -q -overwrite_original -Make=Kijanka -Artist=Remove "$dir/photo.jpg"
cp "$dir/photo.jpg" "$base/ref/photo.jpg"
begin exif-removal
expect 'Scan complete · 1 item'
send Space o Enter
expect 'Review file operations'
expect 'Artist'
send Y
expect 'OK '
cmp "$dir/photo.jpg" "$base/ref/photo.jpg"
clean="$dir/photo.czkawka_cleaned_exif.jpg"
[[ $(exiftool -s3 -Make "$clean") == Kijanka && -z $(exiftool -s3 -Artist "$clean") ]]
expect 'Batch ended'
send Escape
end_session
echo "EXIF cleaned with Make preserved"
ffmpeg -v error -f lavfi -i testsrc2=size=320x240:duration=5 -f lavfi -i sine=duration=5 -c:a aac -c:v libx264 -threads 2 -crf 2 "$dir/movie.mp4"
cp "$dir/movie.mp4" "$base/ref/movie.mp4"
begin video-optimizer
expect 'Scan complete · 1 item'
send Space o Enter
expect 'Review file operations'
send Y
expect 'OK '
cmp "$dir/movie.mp4" "$base/ref/movie.mp4"
out="$dir/movie.czkawka_optimized.mp4"
expect "$(stat -c %s "$dir/movie.mp4") → $(stat -c %s "$out") bytes (-"
[[ $(stat -c %s "$out") -lt $(stat -c %s "$dir/movie.mp4") ]]
ffprobe -v error -show_entries stream=codec_name -of csv=p=0 "$out" | grep -Fx aac
expect 'Batch ended'
send Escape
end_session
echo "Video verified with audio"
# Even with replacement enabled, a file-management plan must never suggest
# that it will transform the file. Dismiss without performing any deletion.
printf '[last.optimize]\nreplace=true\n' > "$config"
begin video-optimizer
expect 'Scan complete · 2 items'
send Space d
expect 'Trash (no immediate savings)'
expect 'Individual items'
if screen | grep -Eq 'REPLACE|Lossy video'; then exit 1; fi
send Escape
expect 'item'
end_session
printf '[last]\nignored_tags=["Make"]\n' > "$config"
# Re-scan the original with an existing destination, then attempt a late conflict.
begin exif-removal
expect 'Scan complete · 1 item'
send Space o Enter
expect 'SKIP'
send Y
expect 'Report'
expect 'SKIP'
expect 'Batch ended'
expect '1 marked'
send Escape
cmp "$dir/photo.jpg" "$base/ref/photo.jpg"
end_session
mv "$clean" "$base/previous.jpg"
begin exif-removal
expect 'Scan complete · 1 item'
send Space o Enter
expect 'Review file operations'
printf unrelated > "$clean"
send Y
expect 'FAILED'
[[ $(< "$clean") == unrelated ]]
cmp "$dir/photo.jpg" "$base/ref/photo.jpg"
expect 'Batch ended'
send Escape
end_session
mv "$clean" "$base/conflict"
printf '[last]\nignored_tags=["Make"]\n[last.exif]\nreplace=true\n' > "$config"
begin exif-removal
expect 'Scan complete · 1 item'
send Space o Enter
expect 'REPLACE'
send Y
expect 'OK '
[[ -z $(exiftool -s3 -Artist "$dir/photo.jpg") && $(exiftool -s3 -Make "$dir/photo.jpg") == Kijanka ]]
[[ $(exiftool -s3 -Artist "$base/ref/photo.jpg") == Remove ]]
expect 'Batch ended'
send Escape
end_session
echo "EXIF collision and verified replacement"
mv "$out" "$base/previous.mp4"
printf '[last.optimize]\nreplace=true\nresize=true\nwidth=160\nheight=120\n' > "$config"
begin video-optimizer
expect 'Scan complete · 1 item'
send Space o Enter
expect 'REPLACE'
send Y
expect 'OK '
[[ $(ffprobe -v error -select_streams v -show_entries stream=width -of csv=p=0 "$dir/movie.mp4") == 160 ]]
[[ $(ffprobe -v error -select_streams v -show_entries stream=width -of csv=p=0 "$base/ref/movie.mp4") == 320 ]]
expect 'Batch ended'
send Escape
end_session
echo "Verified replacement with smaller dimensions"

# A lossless encode of the already compressed clip would grow. The size
# policy must stop it before publication, even in replacement mode.
cp "$dir/movie.mp4" "$base/compressed.mp4"
printf '[last.optimize]\nquality=0\nreplace=true\n' > "$config"
begin video-optimizer
expect 'Scan complete · 1 item'
send Space o Enter
expect 'REPLACE'
tm resize-window -x 200 -y 28
expect 'require smaller'
send Y
expect 'output not smaller'
cmp "$base/compressed.mp4" "$dir/movie.mp4"
send Escape
end_session
echo "Rejected larger video, original preserved"

# Missing prerequisites: restrict only the tested application's PATH.
mkdir "$base/no-tools"
tm new-session -d -x 80 -y 24 -s fixture /usr/bin/env PATH="$base/no-tools" "$bin" --scan --protocol text --tool video-optimizer "$dir"
expect 'Install ffmpeg and ffprobe'
end_session
echo "Unavailable encoders diagnosed"

# No permission to create the staging directory after confirmation.
cp "$base/ref/photo.jpg" "$dir/photo.jpg"
printf '[last.exif]\nreplace=true\n' > "$config"
begin exif-removal
expect 'Scan complete · 1 item'
send Space o Enter
expect 'REPLACE'
chmod 500 "$dir"
send Y
expect 'FAILED'
chmod 700 "$dir"
cmp "$dir/photo.jpg" "$base/ref/photo.jpg"
send Escape
end_session
echo "Failed stage did not overwrite the original"

# Confirm a batch, substitute one of the files, and verify independent outcomes.
cp "$base/ref/photo.jpg" "$dir/other.jpg"
begin exif-removal
expect 'Scan complete · 2 items'
send Space Down Space o Enter
expect '2 marked (including hidden)'
mv "$dir/other.jpg" "$base/old-image"
cp "$base/old-image" "$dir/other.jpg"
send Y
expect 'FAILED'
expect 'OK '
expect 'rescan before retrying'
cmp "$dir/other.jpg" "$base/old-image"
[[ -z $(exiftool -s3 -Artist "$dir/photo.jpg") ]]
send Escape
end_session
echo "Partial success: changed inode retained, other replacement completed"

# Crop a generated black border. Verify actual geometry via the host reader.
mv "$dir/movie.mp4" "$base/small.mp4"
ffmpeg -v error -f lavfi -i testsrc2=size=320x240:duration=2 -vf pad=320:320:0:40:black -c:v libx264 -threads 2 -crf 2 "$dir/bars.mp4"
printf '[last.optimize]\nmode=1\nsamples=5\ncrop_auto=true\nsmaller=false\n' > "$config"
begin video-optimizer
expect 'Scan complete · 1 item'
send Space o Enter
expect 'Review file operations'
expect 'crop LTRB'
expect 'automatic codec'
send Y
expect 'OK '
cropped="$dir/bars.czkawka_cropped_blackbars.mp4"
[[ $(ffprobe -v error -select_streams v -show_entries stream=height -of csv=p=0 "$cropped") == 240 ]]
send Escape
end_session
echo "Black bars cropped to 320x240"
mv "$cropped" "$dir/bars.mp4" "$base/"

# Cancel during a real encoding job, not just during planning.
ffmpeg -v error -f lavfi -i testsrc2=size=960x540:duration=20 -c:v libx264 -threads 2 -preset ultrafast "$dir/long.mp4"
cp "$dir/long.mp4" "$base/ref/long.mp4"
printf '[last.optimize]\nreplace=true\n' > "$config"
begin video-optimizer
expect 'Scan complete · 1 item'
send Space o Enter
expect 'REPLACE'
send Y
expect 'Encoding libx264'
stage=( "$dir"/.kijanka-* )
[[ ${#stage[@]} == 1 && $(stat -c %a "${stage[0]}") == 700 ]]
send x
expect 'Batch ended'
expect 'Cancelled · FAILED'
cmp "$dir/long.mp4" "$base/ref/long.mp4"
[[ ! -e ${stage[0]} ]]
send Escape
end_session
echo "Cancelled active encode with the original intact and no staging directory"
