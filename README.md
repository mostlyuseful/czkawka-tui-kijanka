# Kijanka

A Linux terminal frontend for [Czkawka Core](https://github.com/qarmin/czkawka). This MVP scans for **content-hash duplicates** and lets you review, select and clean up copies. The other Krokiet tools are outside this build. See [the product specification](docs/spec.md).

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

## A first scan

1. In setup (`c`), highlight an include, reference or exclude row. Press **Enter** to type a path (Tab completes) or **b** to browse. In the browser, Enter enters a directory and Space chooses it. On an existing root use **r** to change its role or **d** to remove it from the list. Exclusion wins over reference, which wins over inclusion. When references are set, only groups with both a reference and an ordinary candidate appear. Never remove a reference to work around an access error.
2. Review scan options. Sizes are bytes; extensions and path exclusion patterns are comma-separated, e.g. `jpg,png` and `*/build/*,*/.git/*`. Use **s** to scan, **x** to cancel and **w** to inspect warnings. Changing scan inputs requires rescanning before cleanup. `--scan` never starts a cleanup.
3. Navigate with arrows or **hjkl**, **Tab** / **Shift-Tab** between panes, **Enter** to fold, **[** / **]** between groups. **g** cycles group ordering, **t** sorts members. **i** shows details, **u** reveals aliases, **f** expands the table. Use left/right to scroll wide reports and paths. **?** lists bindings; **:** searches commands; **Esc** backs out; **q** quits.
4. **Space** marks an individual path. **a** opens selection presets; **g** in the menu switches between all matching groups and the current group. In Custom, Enter edits, Space toggles a field, and **a** applies the preview. Text wildcards match the entire field, regexes can match substrings. Size uses 1 KB = 1024 bytes; dates use the host's local time. Keep-one is on by default. `!` requests a temporary override, never for reference paths.
5. **/** filters full paths. Filtering preserves marks. Bulk edits affect matching paths even in collapsed groups. **Operations include hidden marks.** Inspect the count and hidden path list. **K** on an unmarked member changes its group's keeper.
6. **d** reviews trash; **o** lists all operations, including permanent delete, move/copy and link replacement. Set the destination, toggle options and choose Review for a transfer. Nothing runs until uppercase **Y** on the plan. Removing all originals needs a second, distinct **A** confirmation. Esc cancels. Review per-file outcomes and rescan after a batch.

## Previews and settings

**p** toggles the preview pane and **P** expands it. Kijanka scales images on the host before sending inline data. Automatic detection is bounded; use `--protocol kitty`, `sixel`, `iterm2`, `blocks` or `text` to bypass probing. Use `text` on very slow links. Multiplexers can block graphics passthrough; Kijanka does not modify their settings. The thumbnail worker handles JPEG, PNG, GIF, WebP, BMP and TIFF, subject to resource limits (32 MiB input, 24 megapixels and decoder limits). Unsupported files still show metadata.

**r** opens profiles. Use **n** to save as, Enter to load, **s** to overwrite, **r** to rename and **d** to delete. Normal exit restores your working setup on next launch, not marked files. CLI path lists replace just the supplied roles and don't overwrite saved paths unless explicitly saved. Paths are relative to the invocation directory; persisted roots require UTF-8. To fix invalid TOML, edit `$XDG_CONFIG_HOME/kijanka/config.toml` (default `~/.config/kijanka/config.toml`) and restart. Without `--scan` or a requested profile, invalid settings open read-only recovery with defaults.

The generated TOML includes global `protocol`, `strict`, `[last]`, `[profiles.NAME]` and `[bindings]`. To rebind, edit the existing `[bindings]` table, e.g. `scan = "S"` and `mark = "m"`. Keys are single characters; conflicts and reserved `hjkl` are rejected. The command IDs are listed in `src/config.rs`. Core's hash and prehash caches live under `$XDG_CACHE_HOME/kijanka` (default `~/.cache/kijanka`); unsafe cache paths disable caching. Turn off the cache and rescan if the displayed groups look outdated.

## Cleanup safety and recovery

- Kijanka validates the originals and selected files. Core's cached timestamps have whole-second resolution, so cleanup freshly verifies each involved inode at least once per group. Within the batch, unchanged checked stamps can be reused. `--strict` repeats hashing for every item, including retained files. CRC32 and XXH3 matches also need BLAKE3 agreement. This costs additional I/O; cache hits alone never authorize removal.
- Trash uses Freedesktop `Trash/files` and `Trash/info` or volume-local `.Trash/<uid>` / `.Trash-<uid>` with a same-mount, no-overwrite rename. It **does not** fall back to permanent deletion. Restore via a compatible trash tool. Trash and same-mount moves don't immediately free disk space. Savings estimates account for known link counts, not shared extents, compression or snapshots.
- Preserving folders maps `/a/b/f` to `DEST/a/b/f`; flattening produces `DEST/f`. Conflicts are skipped or numbered, never overwritten. Cross-mount moves verify a staged copy before removing the source. Copies retain ordinary permission bits, not a backup of ownership, ACLs or extended attributes.
- Hardlinks share subsequent content and metadata changes **even when the keeper is a reference**. Symlinks use absolute targets and can break if the keeper moves. No silent substitution. Changes are not a transaction across the entire batch. Avoid concurrent writers; metadata checks cannot close every race with another process.
- After interruption, check both source and destination before retrying. Do not blindly remove `.kijanka-link-*` files: a staged exchange can leave the original there. Inspect `.kijanka-copy-*` and any reported trash paths as well. Preserve uncertain copies, then rescan. `SIGKILL` or a lost terminal cannot guarantee cleanup.

## Verification

```sh
mise run check           # formatting, Clippy, unit and integration tests
mise run test-ssh        # optional: unprivileged Linux, OpenSSH client/server and tmux
```

The SSH smoke test runs the compiled binary over an isolated OpenSSH PTY using disposable keys and a pipe, with no listening port. It checks filtering, hidden marks, resizing, trash, protected files and a separate interrupted scan. It expects a checkout path without spaces. The Rust suite includes real Core and filesystem fixtures, rendering tests, injected disk-full failure and a synthetic 30,000-row workspace. Native graphics rendering depends on the client and multiplexer; encoder tests alone don't verify a specific terminal.
