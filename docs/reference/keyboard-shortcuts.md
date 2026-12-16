# Keyboard shortcuts

[Home (README)](../../README.md) · [Configuration](configuration.md) · [Tools](tools.md)

Keys are case-sensitive. **`?` shows the current bindings** in the workspace, setup, profiles, selection and transfer. A panel takes precedence over the workspace: `d` reviews trash in results, removes a root in setup and requests profile deletion in Profiles. In a text field it types `d`.

## Workspace defaults

The **Binding** column gives the `[bindings]` name and the command you can search for with `:`. Help and the palette list only commands supported by the current tool.

| Key | Binding | Effect |
| --- | --- | --- |
| `c` | `settings` | Open directories and scan options. |
| `s` | `scan` | Review effective roots before scanning. |
| `x` | `cancel` | Request cancellation of active work, except a settings write. |
| `r` | `profiles` | Manage profiles. Clear marks first. |
| `b` | `sidebar` | Show or hide the tool list. |
| `/` | `filter` | Edit the live full-path filter. |
| Space | `mark` | Toggle the highlighted path, or fold/unfold a group header. References cannot be marked. |
| `a` | `select` | Preview a selection rule or open Custom. |
| `K` | `keeper` | Make an unmarked member its group's keeper. |
| `o` | `actions` | List supported operations on **all marked paths**, including hidden marks. |
| `d` | `trash` | Review trash for all marks, not permanent deletion. |
| `p` | `preview` | Toggle the preview pane. |
| `P` | `image` | Toggle fullscreen preview. |
| `f` | `full` | Toggle fullscreen results. |
| `i` | `details` | Show file details and the full path. |
| `g` | `groups` | Cycle group ordering. |
| `t` | `files` | Cycle file ordering. |
| `u` | `aliases` | Show or hide hardlink aliases. |
| `[` | `previous` | Jump to the previous group. |
| `]` | `next` | Jump to the next group. |
| `w` | `report` | Open warnings and the last report. |
| `?` | `help` | Open the runnable command list, or local shortcuts in supported panels. |
| `:` | `palette` | Search commands, selection rules, operations and tools. |
| `q` | `quit` | Quit, subject to active work (see below). |

Group controls (`K`, `g`, `u`, `[`, `]`, folding and selection scope) apply to Hash, Sampled, Name, Size, Similar Images, Similar Videos and Same Music. Empty Folders, Invalid Symlinks and Same Music have no `p` or `P` command.

## Fixed navigation and editing

| Context | Keys | Effect |
| --- | --- | --- |
| Results, tools and panel lists | ↑ / `k`, ↓ / `j` | Move up or down one row. With preview focused, move through results. |
| Lists and reports | Home / End, Page Up / Page Down | First / last row, or one page up / down. |
| Workspace | Tab / Shift-Tab | Leave fullscreen and cycle forward / backward through results, preview and tools, skipping disabled panes. |
| Results | Enter, ← / `h`, → / `l` | Toggle, collapse or expand the current group, respectively. |
| Tools | Enter | Open the highlighted tool's setup. Changing tools clears results and requires clearing marks first. |
| Preview | Enter | Toggle fullscreen preview. |
| Workspace | Esc | Leave fullscreen first. Otherwise focus results and, when idle, clear the filter. |
| Panels, including details, review and reports | ← / `h`, → / `l` | Scroll horizontally in steps of 16 columns. |
| Panels | Esc | Go back one level. Closing setup does not undo submitted edits. |
| Text fields | ← / →, Home / End | Move one character or go to the start / end. Letters, including `hjkl`, are text. |
| Text fields | Backspace / Delete | Remove the character before / under the cursor. |
| Text fields | Enter / Esc | Submit / abandon the edit. Esc restores the previous live filter. |
| Root, preferred directory or destination field | Tab | Complete the common directory prefix; a single match adds `/`. |

## Help and command palette

In workspace help (`?`) or the palette (`:`), use ↑ / ↓ to choose and **Enter to run**. Esc closes the list. Only the palette accepts a search: type to narrow by name or displayed label, Backspace to shorten. Exact names come first. Letters including `hjkl` and Space are search text, not navigation or activation.

| Entries | Search terms | Enter opens or runs |
| --- | --- | --- |
| Workspace | Any available workspace binding name above, e.g. `report` | The corresponding command. |
| Tools | A [tool ID](tools.md) or label, e.g. `big-files` | Tool setup, not an immediate scan. |
| Selection | `select all`, `deselect all`, `invert selection`, `custom` | A preview or the custom editor, not immediate changes to marks. |
| Grouped selection | `keep longest path`, `keep shortest path`, `keep biggest`, `keep smallest`, `keep newest`, `keep oldest`, `keep preferred directory` | The highlighted rule's preview. |
| Operations | `trash`, `delete`, `move`, `copy`, `hardlink`, `symlink`, `rename`, `clean-exif`, `optimize` | Review or transfer setup, only where supported. `delete` means **permanent deletion**. |

For example, type `:copy` and press Enter to open transfer in copy mode. The palette does not bypass mark requirements, review or confirmations.

## Panel defaults

These names also go in `[bindings]`. The selection shortcuts apply to both the rule list and Custom. Use `?` for local help and Esc to close it.

| Panel | Key | Binding | Effect |
| --- | --- | --- | --- |
| Setup | `b` | `setup_browse` | Browse for a root or preferred directory. |
| Setup | `r` | `setup_role` | Cycle an existing root through include → reference → exclude → include. |
| Setup | `d` | `setup_remove` | Remove the root from setup, not from disk. Fixed Delete also works. |
| Setup | `s` | `setup_scan` | Open scan preflight. |
| Profiles | `n` | `profile_new` | Save the current setup under a name. |
| Profiles | `s` | `profile_overwrite` | Request replacement of the highlighted profile. |
| Profiles | `r` | `profile_rename` | Edit the highlighted profile's name. |
| Profiles | `d` | `profile_delete` | Request deletion of the highlighted profile. |
| Selection | `g` | `selection_scope` | Switch between filtered results and the current group in grouped tools. |
| Selection | `!` | `selection_override` | Hash and Sampled only: request a temporary keep-one override, or restore protection. |
| Selection | `a` | `selection_apply` | Apply the ready preview to marks. |
| Transfer | `b` | `transfer_browse` | Browse for the destination. |

### Fixed keys in panels

- **Setup:** Enter or Space on an add row creates a path entry; on an existing root it edits the path. On an option it toggles, cycles or opens an editor. The Start scan row opens preflight.
- **Directory browser:** Enter descends into a directory, goes up on the parent row or accepts the current directory on **Use**. Space chooses the highlighted directory directly.
- **Scan preflight:** Scroll through resolved roots and overlaps. Enter starts the scan or asks to discard existing marks. Esc goes back.
- **Profiles:** Enter on the first row starts Save as; on a named profile it loads that setup and clears results. Saving under an existing name requires confirmation.
- **Selection:** Highlight a preset to preview it. Enter applies it or opens Custom on the Custom row. Filtered scope includes matching paths in folded groups but skips hidden aliases. Hiding a path does not clear its mark.
- **Custom:** Enter edits a criterion. Space enables or disables it. Enter or Space toggles regex, case sensitivity, remembering expressions or unselect mode. Enter on **Apply selection** applies the preview.
- **Operations:** Enter plans the highlighted action or opens Move / copy. Inspect hidden marks too.
- **Move / copy:** Enter edits the destination. Enter or Space toggles **Copy instead of move**, **Preserve folder structure** or **Rename on conflict**. Initially Kijanka moves, preserves folders and skips conflicts. Check all three switches each time; choices can persist. Enter on **Review transfer** builds the plan.

## Review and confirmations

**Scroll through the entire plan before pressing uppercase `Y`.** Esc backs out of review. `Y` can start work immediately if no further warning applies. In a separate confirmation dialog, only the displayed uppercase letter accepts; Esc or another ordinary key dismisses the prompt. These keys are fixed.

| Key | Prompt and consequence |
| --- | --- |
| `Y` | Accept the reviewed plan, or confirm the specific prompt: discard marks and rescan, overwrite/delete a profile, cancel work and quit, or allow marking every copy. The override does not remove reference protection. |
| `R` | Accept sampled verification: differences outside sampled blocks can be missed. |
| `U` | Accept unique-file risk for Similar Images, Similar Videos or Same Music. Similarity does not establish identical content. |
| `L` | Allow links to protected references for this plan only. Writes through links can change the reference. |
| `A` | Remove **every original** in at least one group. This is separate from the selection override. |

Warnings follow review. For example, a sampled link to a reference needs `Y` → `R` → `L`. Repeating `Y` does not accept a different warning.

## Cancellation and exit

- **Idle workspace:** `q` or Ctrl-C quits. In an idle panel or editor, use Esc to return; Ctrl-C does not quit there.
- **Active job:** Workspace `x` or Ctrl-C requests cancellation. Workspace `q` asks for `Y` to cancel and quit when safe. While a job blocks an editor, setup, transfer, browser or operations list, Esc requests cancellation instead of going back. Esc in the workspace does not stop a scan.
- **Settings write:** The write cannot be cancelled. Workspace `q` or Ctrl-C waits for it to finish before quitting.
- **After interruption:** Check the report (`w`) and affected paths. Cancellation does not roll back completed operations.

## Remapping

Edit the existing `[bindings]` table as described in [Configuration](configuration.md). The workspace and panel tables above list all remappable names (`COMMANDS` and `PANEL_KEYS` in `src/config.rs`). For example, `scan = "S"` changes only the workspace key; set `setup_scan = "S"` separately to match it.

Use one printable character per binding. Workspace keys must be unique. Panel keys must be unique within their panel, cannot be whitespace or the help key, and may otherwise reuse workspace or other panels' keys. Lowercase `h`, `j`, `k`, `l` are reserved. Remapping a command does not change fixed navigation, editing, panel activation or confirmation keys.
