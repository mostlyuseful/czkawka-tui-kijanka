# Kijanka — terminal frontend for Czkawka

## Product and scope

Kijanka is a keyboard-driven Rust application for people reviewing and cleaning files on Linux servers, NAS systems and desktops. Run `kijanka` on the machine that owns the files, locally or inside an ordinary SSH session. All filesystem access, scanning, caching and thumbnail generation happen there. The terminal receives text and, when supported, scaled image data. No graphical desktop, X forwarding, client installation, network service or telemetry is required.

**Product goal:** functional parity with [Krokiet](https://github.com/qarmin/czkawka/tree/master/krokiet), not a pixel reproduction. Cover its scan modes, options, result inspection and applicable actions across all 14 tools: duplicates (including name, size and hash modes), empty folders, big files, empty files, temporary files, similar images, similar videos, same music, invalid symbolic links, broken files, bad extensions, EXIF removal, video optimization and bad names. Extend the shared workspace with tool-specific controls and results. Later media workflows include side-by-side image comparison and video contact sheets.

**MVP:** a complete hash-based duplicate workflow, from directory configuration through interactive review and confirmed cleanup. Everything below applies to the MVP unless explicitly marked otherwise. Image previews, profiles, bulk selection, move/copy, trash, permanent deletion and both link types are included. Other scan modes and tools are outside the MVP; don't advertise unavailable commands. Linux is the supported target. Isolate platform-specific behavior to allow later macOS and Windows support.

Kijanka is a foreground application, not an SSH client or daemon. Use `tmux` or `screen` when the process must survive a disconnect. There is no native detach, scan resumption or persisted result/selection session. A hash cache speeds up a new scan; it is not a saved scan.

## Launch and configuration

```sh
kijanka
kijanka /mnt/photos /mnt/backup --reference /mnt/archive --exclude /mnt/backup/tmp
kijanka --profile photos
kijanka --profile backups --scan
```

- Open the workspace with the last configuration restored. On first run open directory setup. `--profile NAME` loads a named profile; an unknown name must produce an actionable error. Positional paths are included roots. `--reference` and `--exclude` are repeatable. Resolve relative paths against the invocation directory.
- Apply CLI paths after loading settings, replacing only the corresponding supplied lists. Show the effective roots and their roles before review. CLI overrides are session-local unless explicitly saved. `--scan` starts a valid scan immediately; it never initiates a file operation. Reject invalid arguments and unsafe or empty scan configurations rather than silently scanning a different location.
- Provide an integrated filesystem browser and editable paths with Tab completion. Add, remove and change roles without leaving the TUI. Show inaccessible directories and errors in context. Normalize redundant roots; exclusions win and reference protection wins over inclusion. Explain overlaps and any core limitations before scanning. Never silently change a protected path into a writable candidate.
- Included roots supply ordinary candidates. Excluded subtrees are omitted. Use Core's reference scan semantics when reference roots are set: match candidates against protected originals. Reference entries participate in comparison and may be keepers, never cleanup candidates. Prevent writes into reference trees, including via directory aliases.
- Expose the pinned Core version's applicable hash scan controls, including recursion, extension and path exclusions, size bounds, hash algorithm, filesystem traversal limits where supported, existing hardlink handling and cache settings. Use Krokiet-compatible defaults where not specified. Default to full content hashes. The explicit sampled-mode exception below is the only alternative; never group by size or prehash alone.
- Store human-readable, versioned TOML under `$XDG_CONFIG_HOME/kijanka/` (fallback `~/.config/kijanka/`). Global settings include keybindings, preview protocol and safety defaults. Named profiles contain roots, exclusions, scan settings and selection preferences. Support create, save, switch, rename and delete with confirmation for overwrites/deletion. Restore the last working setup without silently overwriting named profiles. Never restore marked files or replay actions.
- Preserve invalid configuration for repair, identify the bad field and allow safe interactive recovery. Write settings atomically. Use Core's hash and prehash caches, enabled by default, with configurable thresholds and a cache bypass. Surface cache failures; allow fresh computation instead of treating unreadable cache data as results. Don't assume cache compatibility across Core revisions or promise interrupted writes survive.

### Optional probabilistic duplicate search

- Enable per profile, never by automatic size threshold. Only compare equal-sized files. Use BLAKE3 over the first and last M bytes and one M-byte block drawn from each of N equal strata of the intervening bytes. Read in ascending order, without overlap. A fixed seed and file size determine a repeatable random stream, independent of path, time and scan order. N defaults to 16, M to 1 MiB; both are configurable. Read the entire file once when its length is at most (N+2) × M.
- Label sampled matches and plans as probabilistic. Differences outside the blocks can be missed, even on repeated verification. Require distinct explicit risk acceptance for each sampled batch, in addition to normal confirmation and any last-copy warning.
- Use a separate persistent sample cache with the existing cache switch and minimum size. Store one 32-byte digest per entry plus validity metadata, never file contents. Bind entries to file identity, size, high-resolution modification/change times, algorithm, N, M, seed and format version.

## Workspace and scan lifecycle

Use Ratatui with a terminal backend such as Crossterm. The layout has a collapsible tool sidebar, scan configuration area, central results table, optional preview pane and contextual footer. Prioritize results on narrow terminals: collapse secondary panes, make them reachable on demand and expose full paths in details. Support fullscreen results and fullscreen preview. Resizing must preserve focus, selections and scroll position where possible. At 80×24 the entire workflow must remain accessible without simultaneous panes.

- Support arrows and `hjkl`, Tab/Shift-Tab for pane focus, Space to toggle a file, Enter to activate or expand, Esc to back out, `/` for live filtering, `p` for preview, `f` for fullscreen, `?` for contextual help and `:` for a searchable command palette. Provide next/previous group commands. Text fields take ordinary typing; Tab completes paths in path editors. Make bindings configurable, detect conflicts and expose all actions via help/palette. No essential action requires mouse, graphics, function keys or fragile modifier combinations.
- Allow one active scan at a time. Snapshot and lock its settings, including profile changes that would alter them. Keep navigation, help, pane controls and cancellation available. Show stage, elapsed time, entries processed, byte progress when available and a progress bar; use indeterminate progress for unknown totals. Keep compact status visible away from the scan pane.
- Send cancellation to Core and show stopping state until the worker finishes. Distinguish success, no matches, cancellation, failure and results with warnings. List unreadable paths and skipped work. Never offer cleanup on partial, cancelled or superseded results. Warn before discarding pending selections for a new scan. Do not overlap scan and file mutation jobs.
- On normal exit, cancellation or recoverable failure restore terminal mode, cursor and graphics state. Confirm quitting during work. On interruption do not start further actions or assume an incomplete operation succeeded. A disconnected foreground process cannot guarantee recovery; explain multiplexer use in help.

## Review and selection

Present collapsible groups with stable identities independent of sorting, filtering and row positions. Show size, copy count and estimated recoverable bytes per group, and filename, directory, size, modification time, selection, protection and keeper status per file. Show the full path on demand. Identify linked paths and warnings without relying on color. Sort groups by recoverable bytes, file size or duplicate count; sort members independently by name, path or modification date. Use stable path tie-breaks. Virtualize rows and avoid rendering or decoding the entire result set on each keypress.

On Linux, use device and inode together as file identity. Collapse existing hardlinks by default; allow revealing all linked paths. Paths remain individually identifiable. Selecting a representative must not silently schedule unlisted aliases. An alias of the same inode is not an independent duplicate. Count a file's size at most once and only as potentially recoverable when all its links would be removed, considering the filesystem link count even for links outside the scan. Show selected logical bytes separately. Trash, copying and same-filesystem moves are not immediate space savings. Label estimates, not guaranteed free space (e.g. compression or shared blocks).

### Selection menu

- Offer manual toggles, select all, deselect all, invert selection, invert within current group, and select all except the longest path, shortest path, biggest, smallest, newest or oldest file per group. Include preferred-directory retention. Support group and whole-result scopes. Equal sizes are expected for hash duplicates: retain a deterministic eligible keeper on ties and show which one. Never rely on table order alone.
- Custom Select/Unselect has independently enabled fields for full path, filename, containing directory, size in KB and modification date. Combine enabled criteria with AND. Offer wildcard and regex matching on text, a case-sensitive toggle, numeric comparisons (`=`, `<`, `<=`, `>`, `>=`) and date/time comparisons. Accept `YYYY-MM-DD` and `DD-MM-YYYY` with optional `HH:MM[:SS]`, and time-only comparisons in host local time. Show examples and units. Invalid expressions disable application and explain why.
- Show a live preview of affected files, groups and estimated savings. Select adds marks and Unselect removes marks without changing unrelated entries. Provide “Select all items except one in each group” (on by default) and “Save and restore filter data” (opt-in). Remember expressions, not execution or marks.
- The live results filter limits bulk edits to matching files, including those in collapsed groups. Filtering never clears existing marks. Persistently show total and hidden selected counts. File actions apply to **all marked files**, including hidden ones; enumerate them in confirmation and allow review or cancellation. Collapsing changes presentation only.
- Apply keep-one protection against the entire group, including hidden and reference members. By default leave at least one original unmarked. Any all-copy selection requires an explicit override; warn again before removing all originals. Never override reference protection. Link replacement always requires a surviving keeper.

### Image previews

Use [ratatui-image](https://docs.rs/ratatui-image/latest/ratatui_image/) or an equivalent Ratatui integration. Detect capabilities with a bounded query and support explicit `auto`, Kitty, Sixel, iTerm2, Unicode half-block and text-only modes. Prefer a supported graphics protocol, degrade to half-blocks or text and allow disabling probing. Do not rely solely on `$TERM` or assume multiplexer passthrough. Use inline transmission over SSH, not local image paths or shared memory on the client.

Decode image files asynchronously on the host. Scale to the viewport before transmission, cache thumbnails within a bounded memory budget keyed by file identity, version and dimensions, and discard stale responses after navigation or resize. Limit decode resources and avoid flooding slow links during rapid navigation. Clear obsolete graphics when changing panes. Show image dimensions, format, size and modification time where available. Non-images, unsupported formats, corrupt images or missing graphics support must leave metadata and all controls usable. Rich PDF, video and source previews are not MVP requirements.

## File operation contract

Every action follows **plan → review → validate → execute → report**. Freeze the reviewed action set, not just row indices. Show action type, source paths, hidden marks, affected groups, destinations or keeper mappings, conflicts, skipped items and relevant space estimates. Require explicit confirmation with cancel as the safe default. Changing the plan invalidates confirmation. No background cleanup, implicit overwrite or silent operation substitution.

### Validation and safety

- Record scan evidence per file: native path, file type, device, inode, size, high-resolution modification time and group hash/algorithm. Capture identity as close to hashing as supported; if evidence is missing or inconsistent, require fresh verification. Keep native paths separate from escaped display strings. Never act on ambiguous lossy path conversions. Escape control characters in filenames, diagnostics and terminal output.
- Immediately before acting, check selected files and retained originals, including link targets. Default: rehash changed regular files against the expected group hash, bypassing cache. Strict mode: freshly hash all involved files even when metadata matches. For explicitly sampled results, verify selected and retained files with the same fresh, uncached sample recipe instead of full hashes. Do not combine this exception with strict mode. Verification of a transfer against the actual bytes copied remains complete. Detect changes during reads. Skip missing, unstable, mismatched, unreadable or unsafe paths. If a replacement changes the reviewed identity or action consequences, require renewed review even if content matches. Block dependent actions when a keeper fails validation or the last-copy guarantee no longer holds.
- Use safe filesystem primitives, recheck identities near mutation, avoid following substituted symlinks, and refuse unexpected destination entries including dangling links. Do not claim metadata verification detects content changes with unchanged metadata or that a batch is atomic against concurrent writers. Recommend strict mode for active storage. Never invoke a shell with file paths.
- Execute per item with progress and cancellation between safe steps. Preserve originals on failed preparation. Use no-clobber creation and safe staging for replacement; don't unlink an original first and hope replacement succeeds. Report failures and any recovery paths. On partial success reconcile affected groups and marks, invalidate stale evidence and require rescan where state is uncertain. Never retry an uncertain mutation automatically.

### Supported operations

| Action | Required behavior |
| --- | --- |
| Trash | Default deletion. Use the host's supported trash mechanism. If unavailable, explain and leave the file intact. Never fall back to permanent deletion. |
| Permanent delete | Separate explicit action with unmistakable irreversible confirmation. Additional warning for removing every copy. |
| Move / copy | Choose a destination with the path editor or browser. Mirror Krokiet's independent copy-instead-of-move, preserve-folder-structure and rename-on-conflict checkboxes. Preview mappings and conflicts. |
| Hardlink | Replace each selected copy with a link to the group's keeper. Require the same filesystem; flag conflicts without switching to symlinks. Explain shared inode, metadata and future writes. |
| Symlink | Replace selected copies with symbolic links to the reviewed surviving keeper. Show actual targets and warn that moving or deleting a target can break links. Reject cycles and self-targets. |

For move/copy, preserving structure appends the source's absolute directory components below the destination (`/a/b/f` → `/dest/a/b/f`); flattening yields `/dest/f`. Skip conflicts unless renaming is enabled. Reserve destinations across the batch and choose the first free `file(1).ext`, `file(2).ext`, etc. Never overwrite a new conflict appearing after review. Copy leaves the source intact. Cross-filesystem moves must finish and verify the destination before removing the source; report a remaining duplicate if removal fails.

For links, suggest one keeper per group, preferring a protected reference, then an unselected file favored by the selection rule, with deterministic tie-breaking. Show the proposed keeper and allow explicit changes among valid unselected members before confirmation. Do not silently retarget. Skip already equivalent hardlinks. Protect keepers from conflicting planned actions.

## Implementation boundaries

Build a native Rust binary around a pinned, tested `czkawka_core` revision, not a parser for CLI output or a dependency on Krokiet's graphical runtime. Keep the following boundaries within the application:

1. **Core adapter:** translate immutable scan requests into Core parameters; forward stage/progress, cancellation, diagnostics and grouped hash results, including reference relationships. Delegate traversal, full hashing and full scan caching to Core. For opt-in sampling only, use Core's size groups and implement sampled hashing and the separate sample cache in Kijanka. Verify the pinned API and cache behavior with real scans.
2. **Application state:** one event loop owns workspace, focus, profiles, filters, selections, keepers and job lifecycle. Workers send typed events with job IDs. Coalesce progress and ignore stale events. Keep expensive filtering, image work and filesystem I/O off the input/render path.
3. **Review model:** stable group/member IDs, native paths and scan evidence; derive sorted and filtered views, aliases, estimates and immutable action plans. Keep selection rules and safety checks testable without a terminal.
4. **Host services:** isolate trash, filesystem identity, no-clobber operations, link replacement, thumbnail rendering, terminal capabilities and TOML persistence. Return per-item outcomes and diagnostics to the event loop.

Upstream behavior references: [duplicate scanner](https://github.com/qarmin/czkawka/blob/master/czkawka_core/src/tools/duplicate/core.rs), [progress data](https://github.com/qarmin/czkawka/blob/master/czkawka_core/src/common/progress_data.rs), [move dialog](https://github.com/qarmin/czkawka/blob/master/krokiet/ui/popups/popup_move_folders.slint) and [move implementation](https://github.com/qarmin/czkawka/blob/master/krokiet/src/file_actions/connect_move.rs). These are moving references; record the chosen revision during implementation. Follow Krokiet for unspecified interaction details where compatible with this contract.

## MVP acceptance

Use disposable fixture trees and isolated configuration, cache and trash locations. Never exercise destructive tests against personal data. Verify the actual binary and Core integration, not only mocked UI state.

1. **Launch and persistence:** configure roots with the browser and completion, save two profiles, restart, switch profiles and launch with CLI overrides and `--scan`. Verify precedence, invalid configuration recovery and no automatic actions.
2. **Real scans:** distinguish byte-identical copies from same-size different content. Exercise exclusions, reference protection, overlapping roots, inaccessible paths and hardlinks inside and outside the scan. Verify repeat-scan cache reuse with instrumentation or Core diagnostics, then modify a file and verify fresh results. Cancel a scan without exposing partial cleanup.
   For sampled scans, test repeatable offsets, both endpoints, small files, inside/outside-sample edits, distinct risk confirmation, cache validity and separation, cancellation and fresh action checks.
3. **Terminal workflow:** complete setup, scan, review and confirmation by keyboard over SSH at 80×24 and a wider size. Test resizing, contextual help, rebinding, palette, fullscreen and terminal restoration. Verify progress and cancellation remain responsive on a large tree. Exercise a large synthetic result set and confirm rendering scales with visible rows.
4. **Selection:** test every preset, ties, custom expressions, invalid input, additive select/unselect, filter persistence, group collapse, hidden marks and keep-one overrides. Sorting must not change marked identities. Check confirmation totals against actual planned paths.
5. **Preview:** exercise automatic detection, overrides and fallback with graphics-capable and text-only terminals, directly over SSH and through tmux. Verify actual image display for each claimed protocol on a compatible terminal. Test corrupt images, rapid navigation, resize and stale thumbnail invalidation. Record untested terminal combinations explicitly.
6. **Actions:** verify real trash success and unavailable-trash failure, explicit permanent deletion, both directory layouts, move versus copy, existing and intra-batch conflicts, cross-filesystem behavior and both link types. Verify keeper changes, inode equality for hardlinks, resolved symlink targets and unchanged protected originals. Check estimates with surviving aliases.
7. **Failure safety:** change selected files and keepers after scanning, preserve metadata while changing content in strict mode, substitute symlinks, introduce late destination conflicts and inject permission, disk-space and replacement failures. Confirm skips, no unapproved overwrite or deletion, accurate partial outcomes and safe cancellation. Test process interruption with disposable files and document any recovery steps.
