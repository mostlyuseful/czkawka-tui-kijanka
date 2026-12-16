# Terminal preview compatibility

These Linux observations used a real OpenSSH PTY over local pipes, not a remote network. The fixture was a 320×240 orange-to-magenta PNG. The table records what was visible, not just the protocol named in the preview pane.

| Client → host | `--protocol` | Observed preview | Local capture |
| --- | --- | --- | --- |
| kitty 0.50.0 → SSH | `auto` | Gradient displayed via Kitty; another run selected half-blocks and also displayed the gradient. | `auto2-late.png`, `auto1.png` |
| kitty 0.50.0 → SSH | `kitty` | Gradient displayed. | `kitty1-late.png` |
| xterm (VT340, Sixel scrolling enabled) → SSH | `sixel` | Gradient displayed. | `sixel-small.png` |
| Konsole → SSH | `iterm2` | Gradient displayed using the iTerm2 protocol. | `iterm-small.png` |
| kitty → SSH → tmux (empty config) | `auto` | Gradient displayed as Unicode half-blocks, not native graphics passthrough. | `tmux-small.png` |

The first kitty capture showed only metadata. In repeat tests under Xvfb, both auto-detected and forced Kitty were blank at 2.4 seconds after terminal launch and visible by 5.4 seconds without further input. Allow time for the first image; use `--protocol blocks` for a lower-bandwidth fallback. Local evidence (not distributed): `.tmp/preview-check.HZtYJkvJ/` and `.tmp/preview-check.ksiDCN49/` for the kitty retests; `.tmp/ssh.hQ6MMGUi/` for the earlier xterm, Konsole and tmux checks.

Use `--protocol text` to skip terminal graphics probing and display metadata. This does not disable file reads: the preview worker can read an entire image or run `ffprobe` for video metadata. The [SSH smoke test](../tests/ssh.sh) runs the SSH client inside tmux and checks the text workflow by default. The captures do not verify a text-only terminal, native iTerm2 on macOS, automatic Sixel or iTerm2 selection, forced graphics through tmux, `screen`, or other unlisted combinations.

## Upstream behavior baseline

For [Implementation boundaries](spec.md#implementation-boundaries), use `qarmin/czkawka` commit `f9be31f586f9473a91b9fe3785b7ba76ddaecf44`. This is `git.sha1` in the installed `czkawka_core-12.0.2/.cargo_vcs_info.json` (`path_in_vcs`: `czkawka_core`), matching the crate version in `Cargo.lock`.

- Core: [duplicate scanner](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/czkawka_core/src/tools/duplicate/core.rs) and [progress data](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/czkawka_core/src/common/progress_data.rs).
- Krokiet: [move dialog](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/krokiet/ui/popups/popup_move_folders.slint) and [move implementation](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/krokiet/src/file_actions/connect_move.rs).

The installed crate contains the Core sources. The pinned Krokiet dialog and implementation were checked directly: they expose independent copy, preserve-structure and rename-on-conflict options and pass them to the item processor. Kijanka's no-clobber and verification rules take precedence. This baseline does not establish which revision earlier work consulted.

### Media comparison

`KIJANKA_MEDIA_SSH=1 bash tests/ssh.sh` opens side-by-side image preview in an isolated OpenSSH PTY. It checks for a Unicode half-block at 80×24 and again at 128×35, then counts two preview headings after the resize. It does not check for pixels in each pane separately. `tests/media.sh` checks both image dimensions in text mode and text-only video metadata. The preview unit test decodes real video sheets with FFmpeg. These tests do not establish simultaneous native Kitty, Sixel or iTerm2 rendering.

### Media modification

Checked against the same pinned Krokiet revision:
[tool settings](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/krokiet/ui/screens/tool_settings.slint),
[EXIF cleanup](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/krokiet/src/file_actions/connect_clean_exif.rs),
[video actions](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/krokiet/src/file_actions/connect_optimize_video.rs)
and [common actions](https://github.com/qarmin/czkawka/blob/f9be31f586f9473a91b9fe3785b7ba76ddaecf44/krokiet/ui/screens/action_buttons.slint).
The ignored EXIF names, group/code removal, overwrite choice, crop modes, quality, limits, denoising, encoder and template controls are adapted for keyboard review. Kijanka accepts only a validated template subset, supports same-codec transcoding and always uses MP4 for video output. See [the publication decision](adr/0002-media-publication.md) and [operating limits](../README.md#media-modification).

`tests/modify.sh` exercises the installed software H.264 encoder, AAC copy, a generated black border and a JPEG. ExifTool independently reads the tags; ffprobe inspects geometry and streams. This is not a hardware-encoder certification or a test of every codec, static-border heuristic or image format.

`tests/exif-jxl.sh` exercises the real EXIF workflow on generated JPEG XL files. Kijanka uses the already-locked `jxl-oxide` decoder, while the test uses libjxl's `djxl` to compare 16-bit pixel output and ExifTool to check tag removal and retention. It verifies both separate output and explicit replacement, and checks that a damaged codestream and a two-frame animation keep their original bytes and inodes.
