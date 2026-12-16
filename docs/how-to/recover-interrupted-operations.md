# Recover after an interrupted operation

**Do not retry the batch or delete hidden files.** A `FAILED` item may already have changed the filesystem. A temporary name can hold the only remaining original.

1. On the host that ran Kijanka, check whether the job is still running. Reattach to `tmux` or `screen` if used. If you need to stop it, press **x** in Kijanka and wait for cancellation. Stop other writers and sync jobs before inspecting the files. A lost terminal or `SIGKILL` can prevent cleanup.
2. Save the per-file report if available (**w** from the workspace). Record the operation, source, destination or keeper, and any recovery path for each affected item. Check even the entries without a final status. Kijanka does not replay pending work on restart.
3. Show hidden entries. Inspect file types **without following symlinks** first. On Linux, `stat` without `-L` shows the entry's type, device, inode, link count and size; `readlink` shows a symlink's stored target. Record these before changing anything. Use exact paths, not a wildcard matching unrelated jobs.
4. Preserve uncertain files and staging directories in place. If possible, also make independent copies in a private location outside the scan roots, preserving symlinks as links and avoiding overwrites. Do not edit a possible hardlink in place. Compare regular files byte for byte with `cmp` or check full hashes against trusted originals or backups. Equal size or a sampled match is insufficient.

## Trash

- Check the original path and the reported `files` and `info` paths. Home trash is `$XDG_DATA_HOME/Trash` (normally `~/.local/share/Trash`). On another mount, look at its top level under `.Trash/<uid>` or `.Trash-<uid>` for the account that ran Kijanka.
- Pair `files/NAME` with `info/NAME.trashinfo`. Check the encoded `Path` and `DeletionDate`; volume-local paths are relative to the mount root. The trash name may be numbered or shortened. Kijanka writes the record **before** the same-mount, no-overwrite rename. A record alone does not prove that the file moved.
- If the pair matches and the original path is free, restore with a Freedesktop-compatible trash tool. If the path is occupied, the pair is incomplete or the identities disagree, keep both sides and resolve the conflict without overwriting either.

Trash never switches to permanent deletion. If you explicitly chose **permanent delete**, there is no trash record to restore from. Check backups or snapshots. For an empty tree, inspect each level: bottom-up removal can stop partway through.

## Move or copy

1. Check the source and the exact reviewed destination, including preserved directories or a numbered conflict name. A same-mount move uses a no-overwrite rename. For a copy or cross-mount move, also check the destination directory for `.kijanka-copy-*`.
2. If only a stage exists at the destination, treat it as potentially partial. A clean cancellation can leave no stage at all. Verify the source before deciding what remains to transfer. If the source is missing, preserve even an incomplete stage and check backups.
3. If the final destination exists, verify it independently. A copy should leave the source. A cross-mount move can publish the destination and stop before removing the source. If both remain, compare them and keep both until you know which operation completed. A destination may also be an unrelated conflict.

## Hardlink or symlink exchange

Inspect the selected path, the reviewed keeper and the reported `.kijanka-link-*` entry **beside the selected path**. Before exchange the hidden entry is the new link. After exchange it holds the displaced original until cleanup.

- For a hardlink, compare device **and** inode with the keeper. For a symlink, compare the stored absolute target with the reviewed keeper path. Check which of the two names, if either, is the intended link.
- If the selected path is now the link, preserve the hidden original separately. If the hidden entry is the link, verify the original at the selected path. Equal contents alone cannot distinguish the two versions.
- If you need the original back, first recover it to a new, unused name and verify it. Never write the original over a link: that can change the keeper, including a protected reference.

## EXIF or video replacement

Check whether the plan requested a separate output or *Replace original*. Inspect the source, any sibling output and the entire reported private `.kijanka-*` directory beside the source. For a separate output, verify the unchanged source and the new file independently. For replacement, compare both sides of the exchange:

| Operation | Before exchange | After exchange, before cleanup |
| --- | --- | --- |
| EXIF removal | `input` is the working image copy. | `input` can be the original with its private tags intact. |
| Video optimization | `input` is a source copy; `verified.mp4` is the encoder output and may be incomplete. | `verified.mp4` can be the displaced original, not the optimized video. |

Keep the directory private. Check the original against a trusted backup or recorded identity. Inspect tags and decoded images, or play and check the video and audio, before accepting the transformed version. A successful replacement normally removes the displaced file; if it is gone, use your backup to recover the original.

## Before another operation

Resolve each path separately. If you cannot identify a complete original, keep all candidates and seek recovery help before writing to the affected storage. Once the files are accounted for, keep recovery material outside the next scan or explicitly exclude it. Rescan the relevant sources and destinations, using full hashing for duplicate checks. Review a new plan for only the work still needed. Do not rely on old marks or the absence of a group.

[How cleanup safeguards work](../explanation/safety-model.md) · [Back to the README](../../README.md)
