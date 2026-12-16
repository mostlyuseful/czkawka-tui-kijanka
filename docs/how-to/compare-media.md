# Compare similar media and choose what to keep

**Similar files can be unique.** A resized photo, a different edit of a video or another recording of the same song can match. If you only want byte-identical copies, use a [full-hash scan](../tutorials/first-duplicate-scan.md) instead.

## Choose what counts as a match

Start with `kijanka --tool similar-images ~/Pictures`, or substitute a tool and directory below. Open setup with **c** if needed. Check saved roots and filters. Use a reference directory for files you want to protect: with references set, results must include both a reference and an ordinary candidate.

### Find resized, rotated or mirrored images

In **Similar images** (`similar-images`), choose the perceptual hash algorithm, hash width and resize filter. Set *Maximum distance* to the number of differing hash bits you'll accept. Use *Geometry* to include mirrored, flipped or rotated versions. Leave *Skip equal sizes* and *Skip equal resolutions* off if you want to compare versions with the same byte length or dimensions.

**Δ** is the bit difference recorded by Core. Even zero does not prove equal bytes. Groups can merge through intermediate matches: A may match B and B may match C without A matching C directly. Don't read Δ as a distance from the displayed keeper.

### Match video scenes or soundtracks

For **Similar videos** (`kijanka --tool similar-videos ~/Videos`), choose one comparison:

- **Visual:** Install `ffmpeg` and `ffprobe` on the host running Kijanka. Set how much of the opening to skip, how many windows to compare and how many seconds each covers. Higher visual tolerance accepts more differences. Use border detection to ignore borders, duration tolerance for full-length matches, and the matching-window and subclip coverage percentages to control required overlap.
- **Audio only:** Enable *Match by audio*. Matching needs a decodable audio track but neither FFmpeg tool. Set minimum audio length, the shorter-to-longer duration ratio, coverage of the shorter track and the maximum fingerprint difference (*Audio score × 100*: 300 means 3.00). The same soundtrack can accompany unrelated pictures.

### Match music by tags or recording

For **Same music** (`kijanka --tool same-music ~/Music`), select at least one of title, artist, year, length in whole seconds, genre and bitrate. **All selected fields** must match. *Approximate tags* simplifies titles and artists. For example, title plus artist can group a live recording with a studio version.

To compare recordings instead, enable *Match by content*. A matching fingerprint segment must exceed the minimum length and score below the maximum difference. Enter duration in hundredths of a second and score in hundredths; a lower maximum score is stricter. Enable *Filter by title* to require similar, present titles, or leave it off to find differently titled copies.

## Inspect the matches side by side

1. Press **s**, check resolved roots and options, then **Enter** to scan. To recompute matches, disable *Core media cache* before scanning. It's on by default and shares the profile's *Use hash cache* switch. Similar Videos still needs safe thumbnail storage. Cached matches aren't proof for cleanup.
2. Read the group header for the match criterion. Press **i** for file details and **w** for diagnostics. Core doesn't provide pairwise video or music scores.
3. Highlight a member. **p** toggles the preview pane. **P** opens a side-by-side comparison with the keeper, or another member if you highlighted the keeper. Check paths, dimensions and content. For videos, inspect the full clips separately if a few frames aren't enough to decide.
4. Highlight the unmarked file you want to keep and press **K**. Use **Space** to mark only files you want to act on. Leave at least one survivor in every group. Reference paths remain protected.

Video previews use `ffprobe` for metadata even with audio-only matching. Unless you use `--protocol text`, `ffmpeg` also extracts a contact sheet of two to four frames, or one frame at *Single-frame offset %* when *Contact sheet frames* is 1. Each preview uses a pinned local file, bounded output and an eight-second deadline shared by probing and frame extraction.

## Review the survivors before confirming

Press **d** to review trash or **o** for operations including permanent deletion and move/copy. Transfers default to move; check *Copy instead of move* if the source must stay. Link replacement isn't available. Check every member's size and path, including hidden marks. Press **Esc** if unsure.

**Y**, then **U**, accepts that a selected file can differ from its keeper. This does **not** request a duplicate check. Before each action Kijanka checks the selected file and all retained members against their scanned identities and metadata. Transfers verify copied bytes against the source, not against the keeper.

Avoid concurrent writers. A later failure doesn't undo earlier actions. Check **w** for per-file outcomes and rescan after changes. If interrupted, [check the affected paths before retrying](recover-interrupted-operations.md).

[What cleanup checks](../explanation/safety-model.md) · [Back to the README](../../README.md)
