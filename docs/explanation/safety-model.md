# What cleanup protects

A scan explains **why a path appeared**. A mark selects a path, not a promise that another copy exists. Kijanka checks the reviewed operation again before acting, but it cannot decide whether you need the file or undo a batch. If a job stopped unexpectedly, [inspect the interrupted operation](../how-to/recover-interrupted-operations.md) before starting another.

## What the scan proves

| Finding | What happens before cleanup |
| --- | --- |
| Full hash | Kijanka checks selected files and retained originals against the group hash. Core's cached timestamps have whole-second resolution, so each involved inode gets at least one fresh read per group. CRC32 and XXH3 matches also need BLAKE3 agreement. |
| **SAMPLED** | Kijanka resamples selected and retained files without cache. The same recipe reads the same positions. Even repeated matches can miss a difference outside those blocks. Use a new full-hash scan if that matters. |
| **UNVERIFIED** name or size | Matching metadata says nothing about equal contents. Every member of a marked group must pass fresh full BLAKE3 comparison before the first change or the group is skipped. There is no sampled exception. |
| Similar images, similar videos or same music | Each action checks the selected file and all retained members against scanned identities and metadata. Similarity does not imply equality. Even strict reads do not compare these files for equality. |
| Individual findings, including filesystem searches, inspection and media modification | Checks depend on the finding, not on another copy. A diagnostic can be wrong and a file can be unique. For instance, a repaired or unverifiable invalid symlink is skipped; removal concerns the link entry, not its target. |

For full hashes, Kijanka can reuse a fresh check within the group while the file's metadata stays unchanged. On active storage, prefer `--strict` to repeat hashing for each item, including retained files. Strict mode is incompatible with sampling. Neither mode locks the tree: stop concurrent writers. Metadata alone cannot reveal every content change, and another process can change a path after a check.

## What a mark means

- **Hidden marks still count.** Filtering limits bulk selection, including matching paths in collapsed groups. Hidden hardlink aliases are skipped by bulk selection. Reveal aliases with **u** before selecting them. Filtering, folding or hiding aliases does not clear marks. Review the total and every hidden path.
- **A name is not a copy.** Linux device and inode together identify a file. Hardlink aliases share that identity. Marking one name does not select its other names. For space estimates, its bytes count at most once and only if all links would be removed, including links outside the scan. Selected bytes are not guaranteed savings: shared extents, compression and snapshots matter too. Trash and same-mount moves free no space immediately; copies need more space.
- **A keeper is an unmarked member**, not necessarily an independent backup. Use **K** on an unmarked member to change it. Check the actual keeper shown for each group. Keep-one considers the whole group, including hidden and reference paths. Only full-hash and sampled searches offer the temporary selection override (**!** in selection, then **Y**). It allows marking every copy, not executing an operation. Name, size and similarity groups require a survivor and do not support link replacement.
- **Reference paths stay protected.** Check the resolved roots at preflight: configured roots can follow symlinks. Exclusion takes precedence over reference, then inclusion. Kijanka checks for protected directory aliases too. No override allows removing a reference path or writing an output into a reference tree.

## What you authorize

**d** reviews trash; **o** lists operations. Review freezes the action, paths, scan evidence, retained members and applicable destinations or keeper mappings, not screen positions. Check conflicts and skips too. Use **Esc** to back out and make a new plan if anything is wrong. The following keys are uppercase, in order; read the prompt rather than typing ahead.

| Reviewed operation | Confirmation |
| --- | --- |
| Ordinary operation with no extra warning, including permanent deletion of an individual finding, EXIF removal or video optimization | **Y** confirms the plan. |
| Any sampled plan, even copy | **Y → R** accepts possible missed differences. |
| Cleanup or transfer of similar images, similar videos or same music | **Y → U** accepts that a selected file can be unique. |
| Hardlink or symlink to a reference keeper or known hardlink alias of one | **Y → L**; sampled **Y → R → L**. |
| Trash, permanent delete or move with every original marked in at least one duplicate group | **Y → A**; sampled **Y → R → A**. Copy retains sources and does not ask for **A**. Links always need a surviving keeper. |

At the reference-link warning, any key other than **L** cancels confirmation. A sampled plan needs **R** again. Consent applies only to this plan and only to creating links outside reference trees. A hardlink requires the same filesystem and increases the keeper's link count. Both names share contents and inode metadata. A symlink points to an absolute path and can break if the keeper moves. **Later writes through either kind of link can change a protected file.** Choose copy for independent files.

## Why a batch can finish only partly

Kijanka rechecks identities and paths near each change. An unsafe destination, substituted file or failed keeper check can block an item after others succeeded. New destinations never silently overwrite existing entries. Trash never falls back to permanent deletion. Permanent deletion has no built-in undo.

Transfers start in **move** mode; previous choices can carry over. Check *Copy instead of move*, folder preservation and conflict renaming each time. Preserving folders maps `/a/b/f` to `DEST/a/b/f`; flattening gives `DEST/f`. Conflicts are skipped or get a numbered name if requested. Copies and cross-mount moves verify staged bytes in full, even for sampled matches. This verifies the transfer, not equality with a keeper. A cross-mount move publishes and rechecks the destination before removing the source. Copies retain ordinary permission bits, not ownership, ACLs or extended attributes.

Link replacement and in-place media changes exchange two names before checking the result and removing the displaced original. A single exchange can be atomic without making verification, cleanup or the rest of the batch atomic. Successful replacement keeps no automatic backup. Check *Replace original* even in a saved setup and keep separate backups.

Read the per-item report. Successful marks clear; skipped or unstarted marks can remain in valid groups. Uncertain groups leave the view and need a rescan. A missing row is not evidence that a file was deleted. Rescan to discover new destinations.

[Back to the README](../../README.md)
