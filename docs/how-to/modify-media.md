# Remove EXIF tags or optimize video without losing the original

**Leave *Replace original* off unless you have backups.** A separate file is the default, but a saved setup can enable replacement. Start with one file and inspect the result before processing a batch.

1. Start `kijanka --tool exif-removal ~/Pictures` or `kijanka --tool video-optimizer ~/Videos` on the host that stores the files.
2. Open setup with **c** if needed. Check *Replace original*, roots and filters. Both tools exclude reference trees. Stop other writers and allow free space beside each source for a private working copy and, for video, the encoded output too.
3. Configure the transformation below, then [review the plan](#review-the-plan-and-publish-the-output). A scan can list files that Kijanka cannot safely modify.

## Choose which EXIF tags to preserve

Enter exact, case-sensitive names separated by commas in *Keep EXIF tags*. For example, `Orientation,Make` keeps those two tags. An empty field proposes removing every eligible tag. Removing `Orientation` can change how a viewer displays the photo even when the pixels are unchanged.

Check the proposed removals by name, group and code. **EXIF removal does not guarantee privacy.** XMP, IPTC and other sources of private information may remain. Inspect the result before sharing it.

By default, `photo.jpg` produces `photo.czkawka_cleaned_exif.jpg` beside the unchanged original. Kijanka verifies that requested tags disappeared, retained tag values survived, and decoded pixels and dimensions match.

### Check whether the image can be verified

Kijanka publishes only independently decodable, single-image JPEG, PNG, WebP, TIFF or JPEG XL files. Limits are 128 MiB of input, 16,384 pixels per side and a 256 MiB decoder budget. Other formats may appear in results but are skipped for modification. Animated PNG or WebP and multipage TIFF aren't supported.

For **JPEG XL** (`.jxl`), Kijanka checks the full decoded image, including alpha, and every non-EXIF byte in the container. It requires one complete frame, at most one optional alpha channel, exactly one EXIF box and explicit 32-bit box lengths. Animations, embedded preview frames, unsupported extra channels, incomplete images and boxes with extended or to-end-of-file lengths are rejected before publication. Readable EXIF alone isn't enough: a damaged image can fail even in replacement mode. No external JPEG XL decoder is needed to run Kijanka.

## Choose how to encode or crop video

Install `ffmpeg` and `ffprobe` on the host. Check `ffmpeg -encoders` for an encoder for the selected codec, or install a build that provides it. Video Optimizer also needs safe thumbnail storage even with caching off.

- **Transcode** the full frame. To skip source codecs, enter comma-separated `ffprobe` names such as `hevc,av1` in *Excluded codecs*. Leave it empty to allow all. Re-encoding with the same codec can still reduce size. By default, `movie.mp4` produces `movie.czkawka_optimized.mp4` beside the original.
- **Crop black bars or static borders.** Adjust the detection threshold, border coverage, sample count and minimum crop size. Inspect the proposed left/top/right/bottom coordinates (`crop LTRB`): static content can include titles or captions. Cropping re-encodes the video and can permanently discard content. The separate outputs are `movie.czkawka_cropped_blackbars.mp4` or `movie.czkawka_cropped_staticcontent.mp4`.

*Crop: automatic codec* uses FFmpeg's MP4 default encoder and quality. Otherwise choose H.264, H.265, AV1 or VP9, an encoder and quality. For H.264/H.265 the range is 0–51; lower software CRF retains more detail. Hardware needs a compatible device, drivers and encoder support. A listed option doesn't establish support on your host. Failures never silently switch encoders.

Optionally limit width and height to downscale without upscaling, or enable HQDN3D noise reduction. Stronger smoothing can remove detail. Keep *Require smaller* on (the default) to reject an output that doesn't shrink, even in replacement mode. The report shows the measured byte change.

### Edit the software transcode template

In software transcode mode, press **Enter** on *FFmpeg template* to edit a generated line such as:

```text
ffmpeg -i {PATH} -nostdin -c:v libx264 -crf 23 -preset fast -c:a copy
```

This is a view of the settings, not a shell command. Edits update the typed options. Keep `ffmpeg`, the literal `-i {PATH}`, a supported `-c:v` codec, `-crf` and `-c:a copy`. You can use `-nostdin`, an x264/x265 speed preset and the generated `-vf` scale or HQDN3D filters (scale first if using both). Omitting the preset or filters clears those settings. Kijanka rejects other programs, shell commands, extra paths, output arguments, duplicate flags and arbitrary FFmpeg options. Kijanka supplies the actual input and output names.

### Understand what video verification covers

Kijanka requires exactly one video stream, copies any audio streams without re-encoding and refuses other stream types, including subtitles. Before publishing, it checks:

- The selected video codec (except for automatic crop encoding), audio codecs and packet counts for each stream.
- Exact source or crop dimensions without resizing. With resizing, neither dimension may exceed its configured limit or the corresponding source or crop dimension.
- A duration difference of **less than 0.25 seconds** and a successful full decode of the output.

Each `ffprobe` verification has a **30-minute** limit. Encoding and the full output decode each have a **six-hour** limit. These checks do not guarantee visual quality or retention of every container tag. Play the result and check the audio and framing yourself.

## Review the plan and publish the output

1. Press **s**, review resolved roots and output policy, then **Enter** to scan. Use **i** for details, **p** to toggle preview and **P** to expand it. Mark with **Space**.
2. Press **o**, then **Enter** for the tool's first action. Ordinary move/copy, trash and delete are separate actions; they don't transform files.
3. Read every marked path, including hidden marks, the proposed changes and destinations. Scroll horizontally with **←/→**. For separate outputs, expect *New files beside originals*. If you see *REPLACE* unexpectedly, press **Esc**, change setup and rescan. Only uppercase **Y** executes the reviewed plan.

Kijanka works on a private, BLAKE3-verified copy and rechecks the source, directory, reference protections and staged output before publication. It copies ordinary permission bits, not ownership, ACLs or extended attributes.

- **Separate output:** An existing destination is skipped. A conflict appearing after review can fail the item. Neither overwrites the conflicting file. Inspect that file before deciding how to resolve the conflict.
- **Explicit replacement:** The original must have a single hardlink and, for video, an `.mp4` extension. Kijanka exchanges the verified output with the original, then checks both identities before cleanup. **There is no automatic backup after success.**

## Handle cancellation, failures and uncertain replacements

Press **x** to cancel between safe steps or stop a running encoder. Scans and image codecs can take time to stop. Review per-file outcomes with **w**. Earlier successes aren't rolled back. Rescan to discover new outputs or retry changed files.

After a crash or uncertain exchange, **don't retry or delete staging files**. Even a `FAILED` item may have changed the target. Inspect the source, any sibling output and the entire reported `.kijanka-*` directory beside the source. Keep it private: `input` for EXIF or `verified.mp4` for video can hold the displaced original. Preserve recovery files and [check both sides of the exchange](recover-interrupted-operations.md#exif-or-video-replacement) before rescanning.

[Compare similar media](compare-media.md) · [Back to the README](../../README.md)
