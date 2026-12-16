# Command-line reference

```text
kijanka [OPTIONS] [DIRECTORIES]...
```

Kijanka reviews files on the host where it runs. The TUI needs a terminal on both standard input and standard output, even with `--scan`. Use `ssh -t` for a remote command and run inside `tmux` to keep the session alive after disconnecting.

## Arguments and options

| Argument | Effect |
| --- | --- |
| `[DIRECTORIES]...` | Zero or more positional directory paths. If supplied, replace the included roots. |
| `--reference <REFERENCE>` | Protect an original directory. Repeat once per reference root. |
| `--exclude <EXCLUDE>` | Omit a subtree. Repeat once per excluded root. |
| `--profile <PROFILE>` | Start from an existing named profile instead of the last working setup. |
| `--scan` | Display preflight and **start scanning without waiting for confirmation**. Never start cleanup. Omit to review settings before scanning. |
| `--protocol <PROTOCOL>` | Override the saved preview protocol for this session. `auto` (fresh default) probes the terminal; `kitty`, `sixel`, `iterm2`, `blocks` and `text` bypass detection. |
| `--tool <TOOL>` | Select one [tool ID](#tool-ids). Conflicts with `--sampled`. |
| `--sampled` | Select probabilistic BLAKE3 sampling. Conflicts with `--tool` and `--strict`. |
| `--sample-blocks <SAMPLE_BLOCKS>` | Interior blocks per file, integer 1–4096 inclusive. Requires `--sampled`. Fresh default: 16. |
| `--sample-bytes <SAMPLE_BYTES>` | [Size](#byte-units) of each block, 1–67,108,864 bytes (64 MiB) inclusive. Requires `--sampled`. Fresh default: 1 MiB. |
| `--strict` | Force strict verification for this session. In full-hash cleanup, rehash retained files for each item rather than reusing earlier checks. Off by default. Cannot be switched off in the TUI when forced. |
| `-h`, `--help` | Print help and exit. |
| `-V`, `--version` | Print the version and exit. |

## Override order and persistence

1. Start with `--profile NAME` or, if omitted, the last working setup. A fresh setup uses `hash` and has no included roots.
2. Replace each supplied root list independently. Repeated flags form **one replacement list**, not additions to the saved list. Omitted lists and scan filters carry over. Relative paths start at the invocation directory. For overlaps, exclusion takes precedence over reference, then inclusion.
3. An explicit `--tool ID` or `--sampled` wins. Otherwise keep the saved tool **unless** you supplied any root list without `--profile`. In that case even `--exclude` alone selects `hash`.

```sh
kijanka /data/a /data/b --reference /archive --reference /backup --exclude /data/a/tmp
kijanka --profile photos --exclude /photos/cache --exclude /photos/tmp
```

The first command selects `hash`. The second keeps the `photos` profile’s tool, included roots and references, replacing only its exclusions.

Normally, quitting saves the working setup as the last setup, not marks or results. It does not overwrite a named profile. Any root argument, `--tool` or `--sampled` makes the working setup temporary (**CLI overrides**). Save a profile in the TUI to keep it. Saving or loading a profile resumes normal persistence. `--profile` and `--scan` alone do not make a setup temporary. `--protocol` and `--strict` override global preferences without saving those overrides.

## Tool IDs

| ID | Search or proposed action |
| --- | --- |
| `hash` | Full-content duplicate hashes |
| `sampled` | Probable duplicates by sampled content |
| `name` | Basename candidates, optionally also matching size |
| `size` | Equal byte lengths only |
| `empty-files` | Empty files, with optional content checks |
| `empty-folders` | Empty directory trees |
| `big-files` | Largest or smallest nonempty files |
| `temporary` | Temporary-file suffixes |
| `invalid-symlinks` | Invalid symbolic links |
| `broken-files` | File validation diagnostics |
| `bad-names` | Filename corrections |
| `bad-extensions` | Extension corrections based on file signatures |
| `similar-images` | Perceptually similar images |
| `similar-videos` | Similar video content or audio tracks |
| `same-music` | Matching tags or audio fingerprints |
| `exif-removal` | Proposed EXIF tag removal |
| `video-optimizer` | Proposed video transcoding or cropping |

## Sampling and strict verification

`--tool sampled` uses the saved sampling parameters. To override either parameter, use **`--sampled` instead**, even if the saved tool is already `sampled`. An omitted parameter keeps its saved value. Don't rely on a launch error: in 0.1.0, `--tool sampled --sample-blocks 1` can start but ignore the override (observed: 16 on a fresh setup). Both parameter overrides are applied only in the `--sampled` branch.

```sh
kijanka --sampled --sample-blocks 16 --sample-bytes 1M /mnt/video
```

The first and last blocks are additional to the interior count. The defaults read at most 18 MiB per file. Differences outside the sampled blocks can go undetected; matches do not prove identical contents.

`--strict` rejects any effective `sampled` tool at launch, including one inherited from settings or selected with `--tool sampled`. If strict mode comes from saved settings instead, `--scan` also rejects sampling at launch. Without `--scan` you can open the TUI, but must change the tool or disable saved strict mode before scanning.

## Byte units

`--sample-bytes` and setup sizes accept plain bytes or a case-insensitive suffix. All multipliers are binary, including `KB` and `MB`.

| Suffix | Bytes per unit |
| --- | ---: |
| None or `B` | 1 |
| `K`, `KB`, `KiB` | 1,024 |
| `M`, `MB`, `MiB` | 1,048,576 |
| `G`, `GB`, `GiB` | 1,073,741,824 |
| `T`, `TB`, `TiB` | 1,099,511,627,776 |
| `P`, `PB`, `PiB` | 1,125,899,906,842,624 |

Fractions must resolve exactly to whole bytes: `1.5M` is 1,572,864 bytes; `0.1B` is invalid. Quote spaces, for example `--sample-bytes '2 MiB'`. The general size parser accepts up to 9,223,372,036,854,775,807 bytes; the 64 MiB sample limit still applies.

## Launch errors

- Unknown options, invalid values, missing required flags and conflicting arguments are rejected. Use the exact tool and protocol spellings above.
- `--scan` requires at least one included directory after overrides. Saved includes count; references and exclusions do not.
- Directory arguments must be nonempty and resolve to UTF-8 absolute paths. Filesystem checks still run during preflight.
- `--profile` must match an existing name. Create it in Profiles first.
- Set an absolute `XDG_CONFIG_HOME` or provide `HOME`. A missing configuration file uses defaults. Unreadable or invalid settings stop launch with `--profile` or `--scan`; without either, Kijanka opens with defaults and settings read-only until repaired.
- If either input or output is not a terminal, interactive launch fails. `--protocol text` changes previews, not the terminal requirement.

See [Configuration](configuration.md) for saved fields and recovery, or return to the [README](../../README.md).
