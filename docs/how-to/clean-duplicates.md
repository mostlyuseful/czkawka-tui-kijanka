# Clean duplicate files

Start with **full hashing** unless you have a reason to use weaker evidence. Stop concurrent writers and keep a separate backup. To practice just the review, follow [your first duplicate scan](../tutorials/first-duplicate-scan.md).

## Choose what counts as a match

Launch `kijanka --tool hash /mnt/downloads --reference /mnt/archive` to find copies of archived files. Adjust the paths first. For duplicates within a single tree, use just the included path and clear any saved references in setup. **Omitted root lists and filters carry over.** Leave off `--scan` to pause at preflight.

| Tool ID | When to use it |
| --- | --- |
| `hash` | Compare complete contents. BLAKE3 is the default. For extra checks on active storage, `--strict` repeats hashing for each action, including retained files. |
| `sampled` | Compare large files faster **only if you accept missed differences**. Check for **SAMPLED** in the header. Incompatible with strict validation. |
| `name` | Find matching basenames including extensions. Case is ignored by default; optionally require matching case or equal byte length too. Ambiguous non-UTF-8 names are skipped with a warning. |
| `size` | Group by byte length alone. No content is sampled. |

**UNVERIFIED** name and size searches use metadata, not content or hash caches. Previews can still read signatures and entire supported images, even with `--protocol text`. At 100 columns or wider the preview opens by default. To avoid those reads, close the visible pane with **p** in the workspace before scanning.

To switch tools, press **Tab** to focus Tools, select with **↑/↓** and press **Enter**, or type a command such as **:hash** and press **Enter**. Clear marks first. Switching discards results, not files. **b** toggles the sidebar in the workspace.

### If you choose sampling

In hash setup (**c**), enable *Probabilistic search* and set *Interior blocks N* (1–4096) and *Bytes per block M* (1 byte–64 MiB). Press **Esc**, then **r** to save a dedicated profile. Check the header even on later launches: a saved setup can already have sampling enabled. For a session override, use `--sampled`, not `--tool sampled`, with the block options:

```sh
kijanka --sampled --sample-blocks 16 --sample-bytes 1M /mnt/video
```

For equal-sized candidates, Kijanka reads both ends and one block in each of N interior sections. The defaults read at most 18 MiB per file, reading smaller files in full. A matching BLAKE3 sample digest is only a probable match. Repeating the scan or checking again during cleanup uses the same positions. Switch to `hash` and rescan if an unseen difference would matter.

## Check the scan scope

1. Open setup with **c** if needed. On an include, reference or exclude row, press **Enter** to type a path (**Tab** completes) or **b** to browse. In the browser, **Enter** enters a directory and **Space** chooses it. On an existing root, **r** changes its role and **d** removes it from the list.
2. Check extensions and path exclusions, e.g. `jpg,png` and `*/build/*,*/.git/*`. Check minimum and maximum sizes. Setup and `--sample-bytes` accept plain bytes or case-insensitive `B`, `K`, `M`, `G`, `T`, `P` in steps of 1024. `10K`, `10KB` and `10KiB` all mean 10,240 bytes. Fractions must give whole bytes (`1.5G` works; `0.1B` does not). Profiles store integer bytes. Turn off *Use hash cache* to recompute matches.
3. Press **s** and scroll through resolved roots and overlaps. Configured roots can follow symlinks. Exclusion wins over reference, then inclusion. With references, groups must contain both a reference and an ordinary candidate. Never remove a reference to bypass an access error.
4. **Esc** returns to setup; **Enter** starts the scan. **x** cancels. Press **w** for effective roots, warnings and timings (`~` marks estimates). Rescan after changing scan inputs.

## Mark paths and choose keepers

1. Navigate with arrows or **hjkl**, **Tab** / **Shift-Tab** between panes, **[** / **]** between groups and **Enter** to fold or unfold. **g** cycles group order, **t** sorts members, **f** expands the table and **i** shows details. Use **←/→** for wide paths and reports. **?** lists bindings; **:** searches commands.
2. Press **u** to reveal hardlink aliases before filtering or selecting by alias. Each name is a separate path, not an independent copy. Press **/** to filter by a case-insensitive substring of the full path. **Space** toggles one file. Reference paths cannot be marked.
3. For bulk changes press **a**. In the menu, **g** switches between all matching groups and the current group. Try *Keep newest* to mark other matching candidates, or choose *Select all*, *Deselect all* or *Invert selection*. Check the preview and press **Enter** to apply a preset. Matching paths in folded groups count; hidden aliases do not.
4. For a narrower rule, open *Custom Select / Unselect*. **Enter** edits a value; **Space** toggles a field. All enabled criteria must match. Wildcards match the entire path, filename or parent field (`*.jpg`); regexes can match substrings. Check case sensitivity. Size takes whole KB (1024 bytes each), e.g. `>=1024` for at least 1 MiB. Modification dates use host local time, e.g. `<2025-01-01`. Enable *Unselect instead of select* to remove matches from the marks. Press **a** to apply the preview.
5. Check the actual keeper after applying rules. Keep-one considers the entire group, including hidden and reference paths. Unmark the desired member, then press **K** on it to change the keeper. To allow marking every copy in `hash` or `sampled` only, press **!** in selection, then **Y** and apply the rule. This temporary override does not authorize cleanup or override reference protection.

**Hiding paths never clears marks.** Check the marked and hidden counts. To start over, clear the filter with **Esc** in the workspace, reveal aliases, then use *Deselect all* across all groups. Selected bytes are not guaranteed savings: a hardlinked file counts toward savings only once and only if every link would be removed, including links outside the scan.

## Choose an operation

Press **d** to review trash, or **o** to choose an operation. Trash never falls back to permanent deletion. Permanent deletion has no built-in undo. Trash and same-mount moves do not immediately free space.

### Move or copy files

1. **Transfers default to move.** To keep the source, type **:copy** and press **Enter**, or choose *Move / copy…* and enable *Copy instead of move*. Previous choices can carry over. Check all three switches every time.
2. Press **Enter** on *Destination* to type a directory or **b** to browse. Choose a destination outside reference trees.
3. *Preserve folder structure* is on by default: `/a/b/f` becomes `DEST/a/b/f`. Turn it off for `DEST/f`.
4. Conflicts are skipped by default. Enable *Rename on conflict* for numbered names instead of skips. Nothing is overwritten. Choose *Review transfer* and inspect each mapping.

Allow space for copies. Copies and cross-mount moves verify staged bytes in full against the source, not the keeper. A cross-mount move checks the published destination before removing the source. Copies retain ordinary permission bits, not ownership, ACLs or extended attributes.

### Replace marked paths with links

Only `hash` and `sampled` offer this. Check the unmarked keeper in every mapping. Hardlinks require the same filesystem and share contents and inode metadata. Symlinks use absolute paths and can break if the keeper moves. **Writes through either link can change a protected keeper.** Use copy for independent files.

## Confirm and check the outcome

Read the hidden path list, selected paths, keepers, destinations and skips. **Esc** backs out to edit. For **UNVERIFIED** groups, keep at least one original. After confirmation, every member of each marked group must pass fresh full BLAKE3 comparison, even for copy. One difference skips that group before its first change. Use a full-hash scan to find equal subsets.

Press uppercase **Y** only for the reviewed plan. Follow the prompts in order:

- **SAMPLED:** press **R** next, even for copy. Selected and retained files are resampled without cache.
- **Link to a reference keeper or known hardlink alias of one:** press **L** for this plan only (**Y → R → L** if sampled). Any other key at this warning cancels confirmation.
- **Trash, permanent delete or move with every original marked in any group:** press **A** last (**Y → R → A** if sampled). Copy keeps sources and does not require **A**.

Read each outcome, then press **Esc** to continue or **q** from the workspace to quit. Successful marks clear. Skipped or unstarted marks can remain in valid groups. Uncertain groups leave the view; rescan to check them and discover new destinations. A batch can succeed only partly. After interruption, [inspect both sides before retrying](recover-interrupted-operations.md).

[What cleanup checks](../explanation/safety-model.md) · [Back to Kijanka](../../README.md)
