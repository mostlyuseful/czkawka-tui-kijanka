# Review filesystem findings and correct names

**Each row is an individual finding. You may be looking at the only copy.** There is no keeper or last-copy check. If you need evidence of another copy, [scan for duplicates](clean-duplicates.md) instead.

## Choose a search and check its scope

Start with `kijanka --tool big-files /srv`, substituting the tool ID and directory you need. Omit `--scan` so you can check preflight before scanning. In the workspace, use **Tab** to focus Tools, select with **↑/↓** and press **Enter**, or type a command such as **:empty-files** and press **Enter**. Switching tools requires clearing marks and discards results.

Open setup with **c** if needed. Check saved roots and filters even if you supplied a path. On a root row, **Enter** edits the path, **b** browses, **r** changes an existing root's role and **d** removes it from the list. All eight tools below **exclude and protect reference trees**. They do not search for matching originals there. Exclusions take precedence over references, then inclusions.

### Find files, folders or links

| Tool ID | What to check before marking |
| --- | --- |
| `empty-files` | Start with zero-byte files. Optional NUL-filled and non-graphic byte checks can include nonempty files, **even real non-ASCII text**. Check the size and reason. |
| `big-files` | Choose largest or smallest nonempty files and set the count (default 50). Core may choose any tied file at the cutoff. Size alone says nothing about whether a file is needed. |
| `temporary` | Edit the comma-separated suffixes, e.g. `.tmp,~,thumbs.db`. Matching is literal at the end of the name and ignores ASCII case. The reason shows the suffix, not whether the file is in use. Check with the owning application first. |
| `empty-folders` | The search is always recursive. Each row represents an empty tree, never the scan root. Check every nested directory in review. Permanent deletion removes empty directories bottom up; cancellation can leave part of the tree. |
| `invalid-symlinks` | Inspect the link text and resolution failure. Check whether a mount is temporarily missing. Repaired or unverifiable links are skipped. Removal affects only the link entry, not its target. |

### Inspect contents or names

- **`broken-files`** — Choose images, audio, archives, PDFs, fonts, markup/data or video checks. Video probe and full decode require `ffmpeg` and `ffprobe` on the host. A decoder error is not proof of damage. Check the file independently before removing it. Interruptible batches cover up to 16 files with 120 seconds per batch, 2 GiB of address space per worker process and a 4 MiB result cap. Large inputs can be skipped. Narrow the scan with byte limits, e.g. `10K` or `1.5G` ([size inputs](clean-duplicates.md#check-the-scan-scope)).
- **`bad-extensions`** — Compare format signatures with extensions. Enable extensionless files if needed. Unknown signatures do not justify a rename. A PNG named `image.jpg` might be proposed as `image.png`; renaming does not convert it.
- **`bad-names`** — Choose which rules to apply: lowercase uppercase extensions, remove emoji, trim surrounding spaces, remove non-ASCII characters, limit punctuation or collapse repeated separators. Enter allowed extra characters literally, including spaces, not as a comma-separated list. Core may transliterate names. Check international names carefully.

## Review and mark individual paths

1. Press **s**. Inspect resolved roots and overlaps because configured roots can follow symlinks. **Esc** goes back; **Enter** starts the scan. Use **x** to cancel. Rescan after changing scan inputs.
2. Press **w** for warnings. For *Broken files*, distinguish unreadable paths and incomplete checks from reported failures. Highlight a result and press **i** for file details and the diagnostic. **Esc** returns to the table.
3. Press **t** to sort and **/** to filter by a substring of the full path. **Space** toggles one mark. **a** opens filtered rules: select all, deselect all, invert or open *Custom Select / Unselect*. In Custom, **Enter** edits, **Space** toggles a field and **a** applies the preview. [Custom criteria](clean-duplicates.md#mark-paths-and-choose-keepers) work without group or keeper controls here.
4. Check the marked and hidden counts. **Filtering does not clear marks. Operations include hidden paths.** Clear the filter with **Esc** in the workspace to review the full list. Unmark anything uncertain.

## Choose the action explicitly

Press **o** and read the operation label before pressing **Enter**. For the two correction tools, the first action is a rename, not trash. None of these eight tools offers hardlink or symlink replacement.

- **Correct names:** For `bad-names` or `bad-extensions`, choose *Apply suggested names* or type **:rename** and press **Enter**. In *Rename in place*, check every old and new name, including case and punctuation. Existing destinations and names already reserved by this plan are skipped. A late collision cannot overwrite a file. The original bytes are not rewritten. If a suggestion conflicts, back out or leave it skipped; transfer conflict renaming does not apply here.
- **Keep a separate copy or relocate files:** Regular files from all six file tools support [move or copy](clean-duplicates.md#move-or-copy-files). **Move is the default.** To retain sources, use **:copy** and press **Enter**. Check the destination, *Copy instead of move*, *Preserve folder structure* and *Rename on conflict* every time, then choose *Review transfer*. Previous choices can carry over. Do not write into a reference tree.
- **Remove findings:** **d** reviews trash for all eight tools. Permanent deletion is a separate choice under **o** and has no built-in undo. These are the only two actions for empty folders and invalid symlinks. Trash never falls back to permanent deletion.

## Confirm and reconcile

Read the hidden paths, reasons, proposed changes and conflicts. Scroll with the arrows, including **←/→** for long names. **Esc** backs out. **Uppercase Y executes the plan**, even permanent deletion of a unique file. Stop concurrent writers first.

Read each outcome before pressing **Esc** to continue. Earlier successes are not rolled back if a later item fails. Successful marks clear; check remaining marks before another operation. If identity or metadata changed, rescan rather than relying on the old finding. Rescan to see renamed files and transfer destinations. After interruption, [check the original and destination before retrying](recover-interrupted-operations.md).

[What cleanup checks](../explanation/safety-model.md) · [Back to Kijanka](../../README.md)
