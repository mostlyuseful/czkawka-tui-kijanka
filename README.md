# Kijanka

<img src="docs/kijanka.png" width="816" alt="Smiling ASCII tadpole beside the Kijanka — Czkawka TUI wordmark">

A Linux terminal frontend for [Czkawka Core](https://github.com/qarmin/czkawka). Scan for duplicates, inspect files, compare media and review cleanup or conversion over an ordinary SSH session. Full-content hashing remains the default. See [the product specification](docs/spec.md).

## Build and run

Use a current Linux host with `/proc`, a C toolchain, Git and [mise](https://mise.jdx.dev/). File actions require `openat2`, mount IDs from `statx` (Linux 5.8+) and filesystem support for the requested operations. Run as the user who owns the files. Review and trust `mise.toml` before first use.

```sh
mise install
mise run setup           # cargo fetch --locked and install local prek hooks
mise run build
mise run dev -- --help
./target/debug/kijanka
./target/debug/kijanka --scan /mnt/downloads --reference /mnt/archive --exclude /mnt/downloads/tmp
```

For larger trees use `cargo build --release --locked` and run `target/release/kijanka` on the machine that stores the files. For example, with the binary on that host's PATH:

```sh
ssh -t my-server 'kijanka --profile photos --scan'
```

Kijanka runs in the foreground. Start it inside `tmux` or `screen` on the host if you want to reconnect. It doesn't persist result sets, marks or pending operations. No graphical desktop, network service or client-side installer is needed. A UTF-8 terminal of at least 80×24 is recommended.

## Choosing a tool

Use **Tab** to focus Tools (even at 80 columns), then **↑/↓** and **Enter** to open setup. **b** toggles the sidebar. You can also type **:hash** or **:sampled** and press Enter, or start with `--tool hash` or `--tool sampled`. Switching tools requires clearing marks and discards results, not files. The new tool never starts automatically unless you pass `--scan` on launch. Profiles save the tool and options; older `sampled = true/false` settings are migrated on save.

## Filesystem searches

Choose a tool in the sidebar, enter its ID in the palette, or pass it to `--tool`. For example: `kijanka --tool big-files --scan /srv`. These searches **exclude** reference trees rather than requiring a matching original. **Space** marks an individual item, **a** opens filtered selection rules, **t** sorts, and **i** shows details. There may be **no other copy**. Review all marked paths, including hidden ones, before pressing **Y**.

| Tool ID | Search and cleanup |
| --- | --- |
| `empty-files` | Zero bytes by default. Optional NUL-filled or non-graphic byte checks can include nonempty files, **including real non-ASCII text**. |
| `big-files` | Largest or smallest nonempty files; set the count in setup (default 50). Core may choose any tied file at the cutoff. |
| `temporary` | Edit Core's comma-separated suffixes; the reason shows the literal suffix that matched, not whether the file is in use. |
| `empty-folders` | Always recursive. One row per empty tree, never the scan root. Review includes nested directories. Permanent deletion uses bottom-up empty-directory removal; cancellation can leave part of the tree. |
| `invalid-symlinks` | Inspect the link text and resolution failure. Unverifiable or repaired links are skipped. Only the directory entry of the link can be removed. |

Trash and permanent deletion are available for these five tools. Regular files can also be moved or copied. Changes to reviewed identity or metadata require a new scan. No automatic cleanup or permanent fallback.

## Name and size candidates

`--tool name` compares basenames including extensions. Toggle case sensitivity and optionally require equal byte length too. `--tool size` uses length **only**, not sampled content. These searches do not read file contents or consult hash caches. Ambiguous non-UTF-8 names are skipped in name mode with a warning.

**UNVERIFIED** groups are candidates, not duplicates. Retain at least one original. Before trash, deletion, move or copy, Kijanka reads **every member** of the marked group and requires full BLAKE3 agreement. A difference skips the group before the first change. No link replacement or sampled exception is available here. Estimates describe selected bytes, not confirmed savings.

## Inspection and corrections

- `--tool broken-files`: choose images, audio, archives, PDFs, fonts, markup/data, or video probe and full decode (video requires FFmpeg and ffprobe). **i** shows Core's diagnostic, **w** lists unreadable paths and incomplete checks separately. A decoder error is not proof of damage. The parent runs checks in interruptible batches of up to 16 files, with 120 seconds per batch, 2 GiB of address space per worker process and a 4 MiB result cap. Large inputs may be skipped. Use the byte limits to narrow a scan.
- `--tool bad-extensions`: compare format signatures to extensions. Optionally include extensionless files. Unknown signatures are not a basis for a rename.
- `--tool bad-names`: choose uppercase extensions, emoji, surrounding spaces, non-ASCII characters, the allowed punctuation set and repeated separators. Core may transliterate names; review each suggestion.

For either correction tool, mark files and choose **o → Apply suggested names** or **:rename**. Check exact old and new names before **Y**. Existing or reserved destinations are skipped, late collisions cannot overwrite, and the original bytes aren't rewritten.

## Media comparison

- **Similar images** (`similar-images`): choose perceptual algorithm, hash width, filter, Hamming threshold and rotation/mirroring. **Δ** is Core's recorded bit difference. Groups can merge transitively; the score is not necessarily relative to the displayed keeper. **P** compares the current file and keeper side by side, or another member if the keeper is highlighted. **K** changes the keeper.
- **Similar videos** (`similar-videos`): compare visual windows (tolerance, skip, duration, count, crop detection, length and overlap thresholds) or compare the audio track instead. **p** / **P** loads a contact sheet of up to four frames or one frame at the chosen percentage. FFmpeg and ffprobe must be available on the host. Previewing a video uses a pinned local file, an eight-second deadline and bounded output; **text** mode only probes metadata.
- **Same music** (`same-music`): match all selected tags, optionally simplifying artist/title, or use audio fingerprints with segment length, score and title filtering. The header shows the match criterion; **i** shows metadata. Core does not provide pairwise video or music scores.

**Similar files can be unique.** Marks require a survivor. Review includes each member, size and path. **Y** followed by **U** accepts that a selected file can differ from its keeper. This is individual file management, not deduplication: identity and metadata must still match, transferred bytes are verified, and replacing files with links is unavailable. References stay protected. Press **w** for diagnostics. Disable Core media cache to recompute matches; cached results are not action-time proof.

## Media modification

Start with `kijanka --tool exif-removal --scan ~/Pictures` or `kijanka --tool video-optimizer --scan ~/Videos`. Adjust the profile in **c** before scanning. Reference trees are excluded. Use **i** for details, **p** / **P** for a preview, **Space** to mark, then **o** and Enter for the tool's first action. Read all marked paths, including hidden ones, and the proposed changes. Scroll horizontally with **←/→**. **Esc** backs out; only uppercase **Y** executes. Ordinary move/copy, trash and delete are separate actions.

**EXIF removal** lists each proposed tag by name, group and code. To preserve tags, enter their exact case-sensitive names in *Keep EXIF tags*, e.g. `Orientation,Make`. Empty removes every eligible tag. Removing Orientation can change how a photo is displayed. The tool does not promise to erase XMP, IPTC or every other source of private information. The default destination for `photo.jpg` is `photo.czkawka_cleaned_exif.jpg`. Kijanka checks that the requested tags disappeared, retained tag values survived, and the decoded pixels and dimensions match. It only publishes independently decodable, single-image JPEG, PNG, WebP, TIFF or JPEG XL files (128 MiB input, 16,384 pixels per side, 256 MiB decoder budget). Other formats can be listed but are skipped for modification.

For **JPEG XL** (`.jxl`), Kijanka verifies the full decoded image and every non-EXIF byte in the container. It requires one complete frame, at most one optional alpha channel, one EXIF box and explicit 32-bit box lengths. Animations, embedded preview frames, unsupported channels and incomplete images are rejected before publication. No external decoder is needed to run Kijanka.

**Video optimizer** needs host `ffmpeg` and `ffprobe`. Install an encoder for the selected codec or choose one listed by `ffmpeg -encoders`. Use transcode mode with optional source-codec exclusions, or detect black bars or static borders. Check the proposed left/top/right/bottom coordinates: cropping and encoding can permanently discard content. Automatic crop encoding uses FFmpeg's MP4 default. Otherwise choose H.264, H.265, AV1 or VP9, software or a supported device, quality, optional HQDN3D and dimension limits. Hardware requires drivers; failures never silently select another encoder.

- In software transcode mode, **Enter** on *FFmpeg template* generates an editable command, e.g. `ffmpeg -i {PATH} -nostdin -c:v libx264 -crf 23 -preset fast -c:a copy`. Edits update the typed settings. Kijanka supports the generated scale and denoise filters and x264/x265 speed presets. Arbitrary programs, extra paths, shell commands and unrestricted FFmpeg arguments are rejected.
- Output is a sibling MP4, e.g. `movie.czkawka_optimized.mp4`. Unlike a duplicate check, re-encoding the same codec can still reduce size. *Require smaller* is on by default. Kijanka requires one video stream, copies audio without re-encoding, refuses extra stream types and checks codec, geometry, duration, stream packet counts and a full decode. This checks playability, not visual quality or retention of every container tag. The report shows the measured byte change.

**Leave Replace original off unless you have backups.** Existing and late destination conflicts never overwrite a file. Replacement needs a single-link original (MP4 for video) and exchanges it with the verified output. There is no automatic backup after success. Ordinary permission bits are copied, not ownership, ACLs or extended attributes. Allow space beside the source for a private copy and video output. **x** cancels between safe steps and stops a running encoder; scans and image codecs can take time to stop. Review per-file outcomes with **w**. After a crash or uncertain exchange, inspect both the target and the reported `.kijanka-*` directory before retrying: `input` or `verified.mp4` can hold the displaced original. Preserve recovery files and rescan.

## A first duplicate scan

1. In setup (`c`), highlight an include, reference or exclude row. Press **Enter** to type a path (Tab completes) or **b** to browse. In the browser, Enter enters a directory and Space chooses it. On an existing root use **r** to change its role or **d** to remove it from the list. Exclusion wins over reference, which wins over inclusion. When references are set, only groups with both a reference and an ordinary candidate appear. Never remove a reference to work around an access error.
2. Review scan options. Sizes accept bytes or binary units such as `10K` and `1.5G`; extensions and path exclusion patterns are comma-separated, e.g. `jpg,png` and `*/build/*,*/.git/*`. Press **s** to review resolved roots and overlaps. Use the arrows to scroll, **Enter** to start, or **Esc** to go back. **x** cancels a scan and **w** shows effective roots, timings and warnings. Changing scan inputs requires rescanning before cleanup. `--scan` starts automatically after preflight; it never starts a cleanup.
3. Navigate with arrows or **hjkl**, **Tab** / **Shift-Tab** between panes, **Enter** to fold, **[** / **]** between groups. **g** cycles group ordering, **t** sorts members. **i** shows details, **u** reveals aliases, **f** expands the table. Use left/right to scroll wide reports and paths. **?** lists bindings; **:** searches commands; **Esc** backs out; **q** quits.
4. **Space** marks an individual path. **a** opens selection presets; **g** in the menu switches between all matching groups and the current group. In Custom, Enter edits, Space toggles a field, and **a** applies the preview. Text wildcards match the entire field, regexes can match substrings. Size uses 1 KB = 1024 bytes; dates use the host's local time. Keep-one is on by default. `!` requests a temporary override, never for reference paths.
5. **/** filters full paths. Filtering preserves marks. Bulk edits affect matching paths even in collapsed groups. **Operations include hidden marks.** Inspect the count and hidden path list. **K** on an unmarked member changes its group's keeper.
6. **d** reviews trash; **o** lists all operations, including permanent delete, move/copy and link replacement. Set the destination, toggle options and choose Review for a transfer. Nothing runs until uppercase **Y** on the plan. Removing all originals needs a second, distinct **A** confirmation. Esc cancels. Review per-file outcomes and press **Esc** to continue with the remaining groups. Successful items are unmarked; skipped or unstarted marks stay in valid groups. Groups with uncertain results are removed from the view and flagged for rescan. Rescan to discover new paths, including transfer destinations.

**Size inputs:** In scan setup and `--sample-bytes`, use plain bytes or a case-insensitive suffix: `B`, `K`, `M`, `G`, `T` or `P`. Each step is 1024×, so `10K`, `10KB` and `10KiB` all mean 10,240 bytes. Fractions must resolve to whole bytes (`1.5G` works, `0.1B` does not). Profiles still store integer bytes.

After a scan, press **w** for timings: Core, metadata validation, group ordering, optional sampling, table construction and total elapsed time. Individual Core stage times marked with ~ are estimates based on progress notifications. Metadata checks use at most four workers and show a count and ETA. Like file operations, these checks require Linux `openat2` and reject symlinks in any path component.

## Optional probabilistic search

For large files **only where a missed difference is acceptable**, use a dedicated profile. In setup (`c`), enable **Probabilistic search** and set **Interior blocks N** and **Bytes per block M**. Save via Profiles (`r`). Or use a session override:

```sh
kijanka --scan --sampled /mnt/video
kijanka --scan --sampled --sample-blocks 16 --sample-bytes 1M /mnt/video
```

Full hashing is the default. Older profiles keep it. New CLI directory lists without a named profile start in full mode unless you explicitly choose another tool. As with other options, a saved profile or a restored working setup can already have sampling enabled. Check the **SAMPLED** header. Strict validation requires a full-hash scan; it cannot be combined with sampled verification.

Core finds equal-sized candidates. Kijanka reads the first and last M bytes and one M-byte block in each of N evenly spaced interior sections. A deterministic BLAKE3 random stream seeded by file size and a fixed constant picks the positions. The defaults read at most 18 MiB per file; files at or below that size are read in full. N ranges from 1 to 4096 and M from 1 byte to 64 MiB. Matching size and BLAKE3 sample digest count as a probable duplicate, **not proof of identical files**. Repeating a scan or action check uses exactly the same positions and cannot catch edits outside those blocks.

Every sampled plan requires **Y**, then **R** to accept this risk. The separate **A** safeguard for removing every original still applies. Selected and retained files are resampled without cache; copied data is independently verified in full against the actual source stream. Use a fresh full-hash scan when in doubt.

The existing cache toggle and minimum file size apply. `sample-v1.blake3` is separate from Core caches: each record contains a 32-byte validity key and a 32-byte BLAKE3 digest. The key covers native path, identity, size, link count, nanosecond mtime/ctime, algorithm, seed, version, N and M. No sample bytes are stored. The cache rolls over at one million entries and includes a 32-byte checksum.

## Previews and settings

See the [terminal compatibility matrix and upstream baseline](docs/compatibility.md) for tested combinations and limitations.

**p** toggles the preview pane and **P** expands it. Kijanka scales images on the host before sending inline data. Automatic detection is bounded; use `--protocol kitty`, `sixel`, `iterm2`, `blocks` or `text` to bypass probing. Use `text` on very slow links. Multiplexers can block graphics passthrough; Kijanka does not modify their settings. The thumbnail worker handles JPEG, PNG, GIF, WebP, BMP and TIFF, subject to resource limits (32 MiB input, 24 megapixels and decoder limits). Unsupported files still show metadata.

**r** opens profiles. Use **n** to save as, Enter to load, **s** to overwrite, **r** to rename and **d** to delete. Normal exit restores your working setup on next launch, not marked files. CLI path lists replace just the supplied roles and don't overwrite saved paths unless explicitly saved. Paths are relative to the invocation directory; persisted roots require UTF-8. To fix invalid TOML, edit `$XDG_CONFIG_HOME/kijanka/config.toml` (default `~/.config/kijanka/config.toml`) and restart. Without `--scan` or a requested profile, invalid settings open read-only recovery with defaults.

The generated TOML includes global `protocol`, `strict`, `[last]`, `[profiles.NAME]` and `[bindings]`. To rebind, edit the existing `[bindings]` table, e.g. `scan = "S"` and `mark = "m"`. Panel shortcuts use the same table: for example, `setup_scan = "S"`, `profile_new = "N"`, `selection_apply = "A"` and `transfer_browse = "B"`. Keys can be reused across panels. Conflicting bindings in one panel and reserved `hjkl` navigation keys are rejected. Enter, Escape, panel navigation and confirmation keys stay fixed. See `COMMANDS` and `PANEL_KEYS` in `src/config.rs`.

Press **?** in setup, profiles, selection or transfer to list local shortcuts. From the workspace, **:** can open a rule preview (e.g. `keep newest`, `select all`, `custom`) or operation (e.g. `copy`, `hardlink`, `delete`) directly. Review and confirmation still apply.

Core's hash and prehash caches live under `$XDG_CACHE_HOME/kijanka` (default `~/.cache/kijanka`); unsafe cache paths disable caching. Turn off the cache and rescan if the displayed groups look outdated.

## Cleanup safety and recovery

- In full-hash mode Kijanka validates the originals and selected files. Core's cached timestamps have whole-second resolution, so cleanup freshly verifies each involved inode at least once per group. Within the batch, unchanged checked stamps can be reused. `--strict` repeats hashing for every item, including retained files. CRC32 and XXH3 matches also need BLAKE3 agreement. This costs additional I/O; cache hits alone never authorize removal.
- Trash uses Freedesktop `Trash/files` and `Trash/info` or volume-local `.Trash/<uid>` / `.Trash-<uid>` with a same-mount, no-overwrite rename. It **does not** fall back to permanent deletion. Restore via a compatible trash tool. Trash and same-mount moves don't immediately free disk space. Savings estimates account for known link counts, not shared extents, compression or snapshots.
- Preserving folders maps `/a/b/f` to `DEST/a/b/f`; flattening produces `DEST/f`. Conflicts are skipped or numbered, never overwritten. Cross-mount moves verify a staged copy before removing the source. Copies retain ordinary permission bits, not a backup of ownership, ACLs or extended attributes.
- Hardlinks share subsequent content and metadata changes **even when the keeper is a reference**. Symlinks use absolute targets and can break if the keeper moves. No silent substitution. Changes are not a transaction across the entire batch. Avoid concurrent writers; metadata checks cannot close every race with another process.
- After interruption, check both source and destination before retrying. Do not blindly remove `.kijanka-link-*` files: a staged exchange can leave the original there. Inspect `.kijanka-copy-*` and any reported trash paths as well. Preserve uncertain copies, then rescan. `SIGKILL` or a lost terminal cannot guarantee cleanup.

## Verification

```sh
mise run check           # formatting, Clippy, unit and integration tests
bash tests/media.sh      # FFmpeg, ffprobe and tmux; disposable generated media
bash tests/modify.sh     # after build, non-root, same tools plus ExifTool for independent checks
bash tests/exif-jxl.sh   # after build: tmux, ImageMagick, cjxl, djxl, jxlinfo and ExifTool
KIJANKA_MEDIA_SSH=1 bash tests/ssh.sh # OpenSSH graphics and resize
bash tests/inspection.sh # after build, non-root, with tmux and FFmpeg
bash tests/duplicate-modes.sh # unverified name/size matches and guarded cleanup
bash tests/filesystem.sh # after build: disposable 80×24 tmux sessions for all five filesystem tools
mise run test-ssh        # optional: unprivileged Linux, OpenSSH client/server, tmux and inotify-tools
```

The SSH smoke test runs the compiled binary over an isolated OpenSSH PTY using disposable keys and a pipe, with no listening port. It checks preflight, profiles, shortcuts, custom selection, two consecutive cleanup batches, resizing, protected files, an interrupted scan and a lost SSH client. A separate local PTY test interrupts a staged copy and checks that no file was published and no next copy started. It expects a checkout path without spaces. The Rust suite includes real Core and filesystem fixtures, rendering tests, injected disk-full failure and a synthetic 30,000-row workspace. Native graphics rendering depends on the client and multiplexer; encoder tests alone don't verify a specific terminal.
