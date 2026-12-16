# Configuration reference

[README](../../README.md) · [Command-line reference](cli.md)

Kijanka reads one UTF-8 TOML file on the host running the TUI. **`[last]` is the working setup, not a pointer to a named profile.** Each `[profiles.NAME]` is an independent setup. Missing fields take the defaults below, not values from `[last]`.

## Files and recovery

| Purpose | Location | Fallback |
| --- | --- | --- |
| Settings | `$XDG_CONFIG_HOME/kijanka/config.toml` | `$HOME/.config/kijanka/config.toml` |
| Caches and thumbnails | `$XDG_CACHE_HOME/kijanka/` | `$HOME/.cache/kijanka/` |
| Home trash | `$XDG_DATA_HOME/Trash/` | `$HOME/.local/share/Trash/` |

Only absolute XDG bases count. Without one, the corresponding fallback needs `HOME`. Trash can instead be volume-local. Keep settings and cache directories outside reference trees; storage checks reject symlink components and `..`. Similar Videos and Video Optimizer need safe thumbnail storage even with caching disabled.

A missing file means defaults. A read, TOML, migration or validation error **anywhere**, even in an unused profile or tool table, causes either:

- **Interactive launch:** a warning and read-only settings using defaults. This protects the configuration file, not your scan targets.
- **`--scan` or `--profile NAME`:** startup fails. An unknown requested profile also fails.

Quit, back up the file, correct the reported problem and restart. Unknown fields, wrong types and unsupported versions are errors. To start fresh, move the file aside rather than deleting it. A successful save rewrites TOML, so comments and formatting may be lost. Kijanka writes a temporary file in the same directory and checks for external changes before replacing an existing configuration. It won't overwrite a newly appeared file on first save. If a save reports a conflict, preserve both sets of edits and restart with the reconciled file.

## Example

This is a complete file. Replace the paths with directories on the scan host. `kijanka` starts with `/srv/incoming`; `kijanka --profile photos` selects the independent photo setup. Neither command starts a scan.

```toml
version = 1
protocol = "auto"
strict = false

[bindings]
scan = "S"
setup_scan = "S"

[last]
include = ["/srv/incoming"]
tool = "hash"

[profiles.photos]
include = ["/srv/photos"]
reference = ["/srv/originals"]
extensions = ["jpg", "png"]
min = 1024
tool = "similar-images"

[profiles.photos.image]
difference = 3

[profiles.photos.custom]
remember = true
values = ["", "*.jpg", "", ">= 512", ""]
enabled = [false, true, false, true, false]
```

## Global settings and persistence

| Key | Default | Type and meaning |
| --- | --- | --- |
| `version` | `1` | Integer; only version 1 is supported. |
| `protocol` | `"auto"` | Preview string: `auto`, `kitty`, `sixel`, `iterm2`, `blocks` or `text`. Text disables graphics, not file reads. |
| `strict` | `false` | Boolean; repeat full hash verification for each operation, including retained files. Incompatible with sampled verification. |
| `bindings` | `{}` | Table of shortcut overrides; omitted commands use built-ins. |
| `last` | Default profile | Table used when no profile is requested. |
| `profiles` | `{}` | Table mapping names to profile tables. Names must be nonempty, with no surrounding whitespace, control characters or directional controls listed under Bindings. Quote names containing spaces or dots, e.g. `[profiles."Photos 2025"]`. |

- Startup copies `[last]` or the requested named profile. Positional paths, `--reference` and `--exclude` each replace only their own list. Omitted lists and filters carry over. Any supplied root list without a named profile or explicit tool selects `hash`. `--tool` or `--sampled` selects the tool explicitly.
- Supplying roots, `--tool` or `--sampled` makes the working setup temporary: quitting does **not** copy it to `[last]`. This does not disable global or explicit profile saves. Loading a profile or saving the current setup as a new or overwritten profile resumes normal persistence. `--profile` alone is not temporary. `--protocol` and `--strict` override global preferences for this run only.
- Normal exit saves the working setup to `[last]`, never automatically back to a named profile. Results, marks and pending operations are not saved. Profile changes save in the background, one at a time; quitting waits. A failed interactive save leaves the previous profiles in memory. An interrupted exit skips the final save.
- Legacy `sampled = true` or `false` in either setup becomes `tool = "sampled"` or `"hash"` on the next save. Providing both `sampled` and `tool` in one table is invalid. The separate `[last.sample]` or `[profiles.NAME.sample]` table sets parameters, not the mode.

## Profile fields

Use these keys directly in `[last]` or `[profiles.NAME]`. For each nested section below, append its name, e.g. `[last.video]` or `[profiles.photos.video]`. Put profile-level keys **before** nested headers. Defaults show TOML types: quoted strings, booleans, integers and arrays. Empty lists below are arrays of strings. Ranges are inclusive. Sizes in TOML are integer **bytes**, not strings like `"1M"`. The maximum integer here is `9223372036854775807`.

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `include` | `[]` | Search roots. At least one is required to scan. |
| `reference` | `[]` | Protected originals. Grouped searches require both reference and ordinary members when references are set; other searches exclude these trees. |
| `exclude` | `[]` | Skip subtrees. Exclusion takes precedence over reference, then inclusion. |
| `preferred` | Omitted | Optional directory string for the preferred-keeper selection rule. Omit to unset. |
| `recursive` | `true` | Descend into subdirectories. `empty-folders` always recurses. |
| `one_fs` | `false` | Skip other filesystems. |
| `min`, `max` | `1`, `9223372036854775807` | File-size bounds where applicable; `1 ≤ min ≤ max`. Do not set `min` to zero for `empty-files`. |
| `extensions` | `[]` | Allowed extensions, e.g. `["jpg", "png"]`; empty allows all. |
| `exclude_extensions` | `[]` | Extensions to skip. Neither extension list filters `temporary` or `empty-folders`. |
| `exclude_patterns` | `[]` | Path exclusion patterns, e.g. `["*/build/*"]`. |
| `tool` | `"hash"` | One of the exact IDs below. |
| `algorithm` | `"Blake3"` | Full digest: `Blake3`, `Xxh3` or `Crc32` (case-sensitive). Sampling always uses BLAKE3. |
| `case_sensitive_names` | `false` | Match filename case in `name` mode. |
| `match_size_with_name` | `false` | Also require equal byte length in `name` mode. |
| `aliases` | `false` | Initially show hardlink aliases in results. |
| `cache` | `true` | Reuse hashes, sample digests or Core media data where supported. Sample digests use a separate `sample-v1.blake3` cache. |
| `prehash` | `true` | Cache preliminary hashes in full scans when caching is enabled. |
| `cache_min`, `prehash_min` | `262144` each | Minimum bytes for hash/sample and preliminary hash caching, respectively; zero through the maximum integer. |
| `ignored_tags` | `[]` | Exact case-sensitive EXIF names to **keep**, e.g. `["Orientation"]`. Empty proposes removing all eligible tags. |
| `excluded_codecs` | `["hevc", "h265", "av1", "vp9"]` | Source codec names to skip in transcode mode; `[]` allows all. |

All stored roots and `preferred` must be absolute UTF-8 paths, not `~` or shell variables. Preflight resolves root symlinks and checks directories. It rejects blank patterns and extensions empty after trimming whitespace and leading dots. Core filter warnings can also stop a scan.

**Tool IDs:** `hash`, `sampled`, `name`, `size`, `empty-files`, `empty-folders`, `big-files`, `temporary`, `invalid-symlinks`, `broken-files`, `bad-names`, `bad-extensions`, `similar-images`, `similar-videos`, `same-music`, `exif-removal`, `video-optimizer`.

### `sample` — probabilistic duplicates

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `blocks` | `16` | Interior blocks, 1–4096. |
| `block_bytes` | `1048576` | Bytes per block, 1–67108864. |

The first and last blocks are additional. Files up to `(blocks + 2) × block_bytes` are read in full. Larger files can differ outside the samples. A sampled setup with saved strict mode can be opened interactively to change it, but cannot scan under strict mode. Explicit `--strict` with a sampled tool fails at launch.

### `filesystem` — size, temporary and empty-file searches

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `limit` | `50` | Positive integer result count for `big-files`, up to the maximum integer representable on the host within TOML limits. |
| `smallest` | `false` | Return smallest instead of largest nonempty files. |
| `suffixes` | Core list below | Nonempty string array; no blank entries or uppercase ASCII. Literal filename endings, ASCII case-insensitive. |
| `nulls` | `false` | Include nonempty files containing only NUL bytes. |
| `non_graphic` | `false` | Include files without graphic ASCII bytes. This can include real non-ASCII text. |

Default `suffixes` (Core 12.0.2): `["#", "thumbs.db", ".bak", "~", ".tmp", ".temp", ".ds_store", ".crdownload", ".part", ".cache", ".dmp", ".download", ".partial"]`.

### `inspection` — format checks and suggested names

| Keys | Default | Meaning |
| --- | --- | --- |
| `pdf`, `audio`, `image`, `archive`, `font`, `markup` | `true` each | Enable corresponding broken-file checks. Markup includes JSON, XML, SVG, TOML and YAML. |
| `video_probe`, `video_decode` | `false` each | Video probe and full decode, respectively; require FFmpeg and ffprobe. |
| `no_extension` | `false` | Include extensionless files in `bad-extensions`. |
| `lower_extension`, `emoji`, `trim` | `true` each | Lowercase extensions, remove emoji and trim surrounding spaces, respectively. |
| `ascii`, `restrict`, `repeated` | `true` each | Remove non-ASCII/nonprinting characters, restrict extra characters and collapse repeated separators, respectively. |
| `allowed` | `"_- ."` | Literal extra characters allowed with `restrict`, including the space. Not a comma-separated list. |

At scan time `broken-files` needs at least one format check and `bad-names` needs at least one name rule.

### `image` — similar images

For indexed options here and below, store an integer. The first choice is **0**, the second **1**, and so on.

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `algorithm` | `0` | 0–5: Gradient, Mean, Blockhash, VertGradient, DoubleGradient, Median. |
| `filter` | `0` | 0–4: Lanczos3, Nearest, Triangle, Gaussian, CatmullRom. |
| `size` | `0` | 0–3: 8, 16, 32, 64 bits per side. |
| `difference` | `5` | Maximum Hamming distance, 0–40. |
| `geometry` | `0` | 0–2: Off, MirrorFlip, MirrorFlipRotate90. |
| `exclude_size`, `exclude_resolution` | `false` each | Keep one representative per byte length or resolution within a group, respectively. |

### `video` — similar videos and previews

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `audio` | `false` | Compare audio fingerprints instead of visual windows. |
| `tolerance` | `5` | Visual tolerance, 0–20; higher permits more differences. |
| `skip` | `15` | Opening seconds skipped, 0–300. |
| `seconds` | `10` | Seconds per window, 2–60. |
| `windows` | `5` | Window count, 1–20. |
| `crop` | `true` | Ignore borders in visual comparison. |
| `duration_pct`, `window_pct`, `subclip_pct` | `20`, `60`, `50` | Duration tolerance, minimum matching windows and subclip coverage, respectively; each 0–100%. |
| `exclude_size`, `exclude_resolution` | `false` each | Ignore equal byte lengths or dimensions within a group, respectively. |
| `coverage`, `ratio` | `80`, `10` | Minimum matched share of shorter audio and minimum shorter/longer length ratio, respectively; each 0–100%. |
| `minimum` | `10` | Minimum audio duration in seconds, 1–86400. |
| `difference` | `300` | Maximum audio score × 100, 1–100000; `300` means 3.00. |
| `tiles` | `4` | Preview frames, 1–4. One selects single-frame mode. |
| `percent` | `10` | Single-frame seek offset, 0–100%. |

### `music` — same music

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `audio` | `false` | Use fingerprints instead of tags. Tag mode requires at least one enabled tag at scan time; all selected tags must match. |
| `title`, `artist` | `true` each | Compare title and artist tags. |
| `year`, `length`, `genre`, `bitrate` | `false` each | Compare year, whole-second duration, genre and bitrate. |
| `approximate` | `false` | Simplify titles and artists for tag comparison. |
| `similar_titles` | `false` | Require present, similar titles for fingerprint comparison. |
| `segment` | `1000` | Fingerprint segment must exceed this duration in hundredths of a second, 0–8640000. |
| `difference` | `300` | Fingerprint score must be below this value divided by 100, 1–100000. |

### `exif` and `optimize` — media modification

`exif.replace` is a boolean, default `false`: write a separate cleaned file. The tag list is **profile-level** `ignored_tags`. Likewise, `excluded_codecs` belongs to the profile, not `optimize`. Both replacement switches persist. **Check them before every modification.** Replacement requires a single-link original and does not leave an automatic backup.

All rows below belong to `optimize`:

| Key | Default | Meaning and constraints |
| --- | --- | --- |
| `mode` | `0` | 0–2: transcode, crop black bars, crop static content. |
| `crop_auto` | `false` | In crop modes use FFmpeg's default MP4 encoder and quality. |
| `codec` | `0` | 0–3: H.264, H.265, AV1, VP9. |
| `encoder` | `0` | 0–5: Software, NVENC, VAAPI, QSV, VideoToolbox, AMF. Availability depends on host support. |
| `preset` | `0` | 0–9: unset, ultrafast, superfast, veryfast, faster, fast, medium, slow, slower, veryslow. Applies to software H.264/H.265 outside automatic crop encoding. |
| `quality` | `23` | CRF or device quality, 0–63 in TOML. Explicit H.264/H.265 encoding requires 0–51 at operation time. |
| `smaller` | `true` | Require a smaller output before publication. |
| `resize` | `false` | Downscale to fit; no upscaling. |
| `width`, `height` | `1920`, `1080` | Maximum pixels per dimension, each 2–16384. |
| `denoise` | `false` | Enable HQDN3D. |
| `strength` | `4` | Denoise strength, 1–10. |
| `threshold` | `20` | Black level or static difference threshold, 0–128. |
| `coverage` | `90` | Required border coverage per line, 50–100%. |
| `samples` | `60` | Maximum crop detection frames, 5–1000. |
| `minimum` | `20` | Minimum crop in pixels, 1–1000. |
| `replace` | `false` | Replace an MP4 original instead of writing a sibling MP4. |

The FFmpeg template editor updates these typed fields. There is no saved command-string field.

### `custom` — selection expressions

| Key | Default | Meaning |
| --- | --- | --- |
| `values` | `["", "", "", "", ""]` | Exactly five strings: full path, filename, parent directory, size in KB, modification date/time. |
| `enabled` | `[false, false, false, false, false]` | Exactly five booleans in the same order. All enabled criteria must match. |
| `regex` | `false` | Use regular expressions for the first three fields instead of wildcards. |
| `sensitive` | `false` | Make text matching case-sensitive. |
| `remember` | `false` | Save the custom settings with the setup. Otherwise a snapshot resets the entire `custom` table to defaults. |

Expressions are checked when used. Enable at least one criterion. Enabled text patterns must be nonempty. Wildcards match the entire field (`*` any sequence, `?` one character); regular expressions can match substrings. Text fields without a UTF-8 representation do not match.

Size and time accept `=`, `<`, `<=`, `>` or `>=`; omission means equality. Size is a nonnegative whole number of 1024-byte units without a suffix, e.g. `">= 512"`; the byte count must fit an unsigned 64-bit integer. Use host-local `YYYY-MM-DD` or `DD-MM-YYYY`, optionally followed by `HH:MM` or `HH:MM:SS`, or a time alone. Only supplied components and precision are compared.

## Bindings

Edit `[bindings]` once. Each value is a case-sensitive, single-character TOML string, not a key name or chord. The table shows **effective defaults**. Workspace `mark` uses one literal space (`" "`).

| Scope | Command → default character |
| --- | --- |
| Workspace: scanning | `scan` → `s`, `cancel` → `x`, `settings` → `c`, `profiles` → `r` |
| Workspace: selection | `filter` → `/`, `mark` → Space, `select` → `a`, `keeper` → `K`, `actions` → `o`, `trash` → `d` |
| Workspace: display | `preview` → `p`, `full` → `f`, `image` → `P`, `details` → `i`, `groups` → `g`, `files` → `t`, `aliases` → `u` |
| Workspace: navigation | `next` → `]`, `previous` → `[`, `sidebar` → `b`, `report` → `w`, `help` → `?`, `palette` → `:`, `quit` → `q` |
| Setup | `setup_browse` → `b`, `setup_role` → `r`, `setup_remove` → `d`, `setup_scan` → `s` |
| Profiles | `profile_new` → `n`, `profile_overwrite` → `s`, `profile_rename` → `r`, `profile_delete` → `d` |
| Selection | `selection_scope` → `g`, `selection_override` → `!`, `selection_apply` → `a` |
| Transfer | `transfer_browse` → `b` |

Only these command names are valid. Keys must be unique within the workspace or their own panel, including unchanged defaults. Panels can reuse other panels' and workspace keys **except** the effective `help` key. Panel keys cannot be whitespace. All scopes reject `h`, `j`, `k`, `l`, control characters and directional controls U+202A–U+202E and U+2066–U+2069. Navigation, editing, Enter, Escape and operation confirmation keys are fixed.
