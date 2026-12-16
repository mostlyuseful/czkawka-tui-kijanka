# Tool reference

[Home](../../README.md) · [Command line](cli.md) · [Configuration and defaults](configuration.md) · [Terminal compatibility and upstream baseline](../compatibility.md)

Kijanka has **14 tool categories and 17 CLI modes**. Duplicates accounts for four modes; every other category has one. Use the exact ID with `--tool`, in the profile's `tool` field or in the command palette, for example `kijanka --tool big-files /srv` or **:big-files** followed by **Enter**.

**Tab** focuses Tools; **↑/↓** and **Enter** open setup. Switching modes requires clearing marks and discards results, not files. **c** opens setup, **s** reviews the resolved roots and **Enter** starts the scan. Launching with `--scan` skips the wait for confirmation, never the separate operation review.

## Mode index

Every mode offers **Trash** and **PERMANENT DELETE**. The last column lists **all additional operations** in **o**. Transfer means **Move / copy** (move by default); links means **Replace with hardlinks** or **Replace with symlinks**. Each operation is a separate choice. Preview types refer to the [limits below](#preview-limits).

| Category | `--tool` ID | Scan evidence | Preview | Additional operations |
| --- | --- | --- | --- | --- |
| Duplicates | `hash` | Size and full-content hash | Still | Transfer, links |
| Duplicates | `sampled` | Size and sampled BLAKE3 digest | Still | Transfer, links |
| Duplicates | `name` | Basename, optionally also size | Still | Transfer |
| Duplicates | `size` | Byte length only | Still | Transfer |
| Empty files | `empty-files` | Zero length or enabled byte-content criterion | Still | Transfer |
| Empty folders | `empty-folders` | Empty tree including nested directories | None | None |
| Big files | `big-files` | Ranked byte lengths | Still | Transfer |
| Temporary files | `temporary` | Matched filename suffix | Still | Transfer |
| Invalid symbolic links | `invalid-symlinks` | Link text and resolution failure | None | None |
| Broken files | `broken-files` | Core format-check diagnostic | Still | Transfer |
| Bad names | `bad-names` | Original and suggested filename | Still | Transfer, apply suggested names |
| Bad extensions | `bad-extensions` | Format signature and proposed correction | Still | Transfer, apply suggested names |
| Similar images | `similar-images` | Perceptual hash distance and dimensions | Still, comparison | Transfer |
| Similar videos | `similar-videos` | Visual windows or audio fingerprint; available stream metadata | Video | Transfer |
| Same music | `same-music` | Tag or fingerprint criterion and track metadata | None | Transfer |
| EXIF removal | `exif-removal` | Proposed tags by name, group and code | Still | Transfer, remove reviewed EXIF tags |
| Video optimization | `video-optimizer` | Proposed transcode or crop coordinates | Video | Transfer, optimize selected videos |

## Shared settings and safeguards

- **Host:** use a Linux terminal with `/proc`, `openat2` for regular-file checks, and `statx` mount IDs (Linux 5.8+) for actions. The filesystem must support the requested operation. External programs listed below run on the scan host.
- **Roots:** include at least one directory outside exclusions and references. Configured roots resolve symlinks. Exclusion wins over reference, then inclusion. **Duplicates and the three media comparisons** are grouped: with references configured, only groups containing both a reference and an ordinary member appear. Reference paths cannot be marked. **All other tools exclude reference trees** and report individual findings. There may be no other copy.
- **Filters:** every setup offers filesystem-boundary and path-pattern controls. Recursion is optional except for empty folders, where it is mandatory. Extension allow/exclude lists apply except to temporary files and empty folders. Minimum and maximum byte controls appear for duplicates, inspection, media comparison and modification, not the five filesystem searches. See [profile fields and tool tables](configuration.md#profile-fields) for exact keys, units, defaults and ranges.
- **Groups:** setup offers hardlink alias visibility and a preferred keeper directory. **u** toggles aliases; **K** chooses an unmarked keeper. **Space** marks a path. Filters and collapsed groups do not clear marks. Review **all** marked paths, including hidden ones. **i** shows details; **w** shows diagnostics and incomplete checks.
- **Cache:** *Use hash cache* and *Core media cache* share one profile switch, on by default. Disable it and rescan to recompute matches. Both video tools require safe thumbnail storage even with caching off. A cached match never authorizes an action.
- **Review:** plans use the scan's evidence, not newly edited settings. Rescan after changing scan inputs. **Esc** backs out; uppercase **Y** confirms the reviewed plan, subject to the additional prompts below. Kijanka rechecks source identity and metadata; a failed check can skip an item. Copies and cross-mount moves verify copied bytes. Trash never falls back to permanent deletion. **x** requests cancellation; completed changes are not rolled back. See [cleanup checks and recovery limits](../explanation/safety-model.md).

## Reading duplicate scan timings

After a scan, press **w** for timings: Core, metadata validation, group ordering, optional sampling, table construction and total elapsed time. Individual Core stage times marked with ~ are estimates based on progress notifications. Duplicate scans use at most four workers for metadata checks and show a count and ETA. After resolving the configured roots, Kijanka uses `openat2` to reject symlinks anywhere in a regular-file candidate's path.

## Duplicates

| Mode | Setup and interpretation | Verification after confirmation |
| --- | --- | --- |
| `hash` (fresh default) | BLAKE3, XXH3 or CRC32; cache minimum size, separate prehash cache switch and minimum. | Rehash each involved inode at least once per group. Unchanged checks can be reused within the group; strict mode repeats them per item, including retained files. XXH3 and CRC32 also require BLAKE3 agreement. |
| `sampled` | *Probabilistic search*: first and last blocks plus one block per interior section. Defaults: 16 interior blocks of 1 MiB each, at most 18 MiB total; smaller files are read in full. Uses the cache minimum and a separate `sample-v1.blake3` cache. | **Y → R** on every plan. Recheck selected and retained files without cache at the same deterministic positions. Differences outside the blocks can still be missed. Strict verification is incompatible. |
| `name` | Basename including extension; optional case sensitivity and equal size. Ambiguous non-UTF-8 names are skipped with a warning. | **UNVERIFIED** until every member of the marked group passes fresh full BLAKE3 comparison. A mismatch skips the whole group before its first action, even for copy. |
| `size` | Equal length only; no content sampling. Neither metadata mode uses hash caches. | Same whole-group BLAKE3 check and skip rule as `name`. |

Use `--sampled` **instead of** `--tool sampled` to override `--sample-blocks` (1–4096) or `--sample-bytes` (1 byte–64 MiB). For full assurance, rescan with `hash`; repeating a sampled check does not increase coverage.

`name` and `size` always require a survivor. Only `hash` and `sampled` allow a temporary keep-one override (**!** in selection); removing every original requires **A** after the ordinary and any sampling confirmation. Links always need an unmarked keeper. Linking to a reference keeper or known hardlink alias additionally requires **L** for this plan (**Y → L** or **Y → R → L**). Writes through either kind of link can change the keeper. Hardlinks share an inode and require the same filesystem; absolute symlinks can break if the keeper moves. See [Clean duplicates](../how-to/clean-duplicates.md).

## Filesystem searches

| Mode | Settings and restrictions |
| --- | --- |
| `empty-files` | Zero bytes by default. Optionally include NUL-only content or files without graphic ASCII bytes. The latter can include real non-ASCII text. Nonempty candidates are reread against the chosen criterion before action. |
| `empty-folders` | One row per empty tree, never the scan root. Review includes descendants. Kijanka rechecks the tree; permanent deletion proceeds bottom-up and can stop partway. |
| `big-files` | Choose largest or smallest nonempty files and count (default 50). Core may choose any tied file at the cutoff. |
| `temporary` | Edit the comma-separated literal suffixes. Matching ignores ASCII case. A match does not establish that the file is unused. |
| `invalid-symlinks` | No extra criterion. The link text and failure are rechecked. Repaired or unverifiable links are skipped. Only the link entry is removed, never its target. |

## Inspection and corrections

- **`broken-files`:** enable at least one check: PDF, audio, image, archive, font, markup/data (JSON, XML, SVG, TOML, YAML), video probe or full video decode. Either video check requires `ffmpeg` and `ffprobe`. Workers check up to 16 files per batch with a 120-second deadline, 2 GiB address-space limit per worker and 4 MiB result cap. Large inputs can be skipped. A decoder error is not proof of damage; check **w** for unreadable files and incomplete checks.
- **`bad-names`:** choose lowercase extensions, emoji removal, trimming, non-ASCII/nonprinting character handling, allowed extra characters and repeated separator handling. Core may transliterate names.
- **`bad-extensions`:** compare signatures to extensions; optionally include extensionless files. Unknown signatures do not justify a rename.

For either correction mode, **Apply suggested names** (`:rename`) changes the name, not file contents. Review exact source and destination names. Existing or reserved destinations are skipped; late collisions cannot overwrite. See [Review filesystem findings](../how-to/review-filesystem-findings.md).

## Video input limits

Video scans (including broken-file checks), previews, optimization and verification allow only FFmpeg's `file` input protocol and a fixed list of video demuxers. Common containers such as MP4/MOV, Matroska/WebM, AVI and MPEG-TS are supported. Playlists, concat scripts and image sequences are refused even with a video extension. Unsupported inputs can be omitted or reported as broken; that is not evidence of corruption.

Use trusted host binaries in absolute `PATH` directories. Kijanka needs Linux `/proc` and a private temporary directory under `/tmp` to route Core's decoder calls through the same restrictions. There is no unrestricted retry. These options constrain FFmpeg inputs, not the decoder process itself: they are not an OS sandbox or protection against decoder vulnerabilities.

## Media comparison

**These groups can contain unique files.** All three modes require a survivor and **Y → U**, including for transfers. Before each action Kijanka checks the selected file and all retained members against scanned identities and metadata. Strict verification reads each file in full but does **not** require equal hashes. Core provides no pairwise video or music score.

| Mode | Settings and interpretation |
| --- | --- |
| `similar-images` | Choose perceptual algorithm, hash width, resize filter, maximum Hamming distance, mirroring/rotation and equal-size or equal-resolution exclusions. **Δ** is Core's recorded bit difference. Groups can merge transitively; the score need not be relative to the displayed keeper. |
| `similar-videos` | Visual comparison needs `ffmpeg` and `ffprobe`: set tolerance, opening skip, window duration/count, border detection, duration tolerance, matching windows and subclip coverage. Audio-only comparison needs neither program: set matched coverage, length ratio, minimum duration and maximum score. Setup also offers equal-size/resolution exclusions and preview frames/offset. |
| `same-music` | Match all selected tags (at least one of title, artist, year, length, genre, bitrate), optionally simplifying title and artist. Alternatively use fingerprints with minimum segment length, maximum difference and optional similar-title requirement. Details show track metadata, not proof of identical audio. |

## Media modification

Both modes default to **separate sibling outputs**. A saved setup can enable *Replace original*. Allow space beside the source for staging. Kijanka works on a private BLAKE3-verified copy and rechecks the source and staged output before publication. New files cannot overwrite conflicts. Replacement requires a single-link original, filesystem exchange support and, for video, an MP4 source. **No automatic backup remains after successful replacement.** Ordinary permission bits are copied, not ownership, ACLs or extended attributes.

### `exif-removal`

*Keep EXIF tags* accepts comma-separated, case-sensitive names such as `Orientation,Make`. Empty proposes removing every eligible tag. Removing Orientation can change display. This is not a guarantee of XMP, IPTC or other private-data removal. Example output: `photo.czkawka_cleaned_exif.jpg`.

Publication requires removed tags to be absent, retained values unchanged and decoded dimensions and pixels identical. Only independently decodable single-image JPEG, PNG, WebP, TIFF or JPEG XL qualifies (128 MiB input, 16,384 pixels per side, 256 MiB decoder budget). Other findings can be listed but skipped. JPEG XL needs one complete frame, at most one optional alpha channel, one EXIF box and explicit 32-bit box lengths. Embedded previews and animations are rejected; every non-EXIF container byte is checked. No external decoder is needed.

### `video-optimizer`

Requires `ffmpeg`, `ffprobe` and an available encoder; hardware encoding needs working drivers. Failures do not silently select another encoder. Example output: `movie.czkawka_optimized.mp4`.

- **Transcode:** set source-codec exclusions; same-codec conversion is possible. Software mode offers an editable *FFmpeg template* for typed settings, including generated scale and HQDN3D filters and x264/x265 presets. No arbitrary commands, paths or unrestricted arguments.
- **Crop black bars or static content:** set threshold, line coverage, sample count and minimum crop. Review left/top/right/bottom coordinates. Automatic crop encoding uses FFmpeg's MP4 default instead of explicit codec, encoder and quality.
- **Output:** explicit encoding offers H.264, H.265, AV1 or VP9, software or supported hardware and quality. Optional denoising strength and dimension limits apply across modes. *Require smaller* defaults on; the report shows actual byte change.
- **Verification:** one video stream, audio copied without re-encoding, no other stream types. Check explicit video codec, audio codecs, packet counts per stream and duration difference under 0.25 seconds. Dimensions must match the source or crop unless resizing, when neither dimension may exceed its source/crop or configured limit. Each probe has 30 minutes; encoding and full output decode each have six hours. Success does not guarantee visual quality or retention of every tag.

After interruption or an uncertain exchange, preserve both the target and reported `.kijanka-*` directory. `input` or `verified.mp4` may hold the displaced original. [Inspect recovery files](../how-to/recover-interrupted-operations.md) before retrying. Rescan to discover new paths.

## Preview limits

**p** toggles the pane, visible by default at 100 columns or wider; **P** expands it. **None** in the index means these controls are unavailable. **i** still shows details. A preview is not an action-time check.

- **Still:** signature-based JPEG, PNG, GIF, WebP, BMP or TIFF only. Input limit 32 MiB; graphical thumbnails are limited to 24 megapixels, with decoder limits of 16,384 pixels per side and 128 MiB allocation. Other files can still show metadata. Only `similar-images` offers expanded side-by-side comparison with the keeper or another distinct member when the keeper is selected.
- **Video:** `ffprobe` reads a pinned local file; `ffmpeg` renders a contact sheet. The shared deadline is eight seconds, with bounded output and a 24-megapixel source-frame limit. Unknown duration gives metadata only. `similar-videos` allows 1–4 frames; one uses the chosen percentage. `video-optimizer` requests four. Video checks in `broken-files` do not enable video previews.
- **Text is not a no-read mode.** `--protocol text` skips graphics but can still read an entire supported image or run `ffprobe`, even for audio-only video matching. Close the visible pane before scanning to avoid preview reads during metadata searches. See the [terminal compatibility matrix](../compatibility.md) for tested clients and multiplexer limits.
