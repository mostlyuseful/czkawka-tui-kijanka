# Manage scan profiles

A profile saves a tool, roots and scan options for the current user on the host running Kijanka. It doesn't save results or marks. Quitting normally updates the last working setup, **not** a named profile.

## Save a setup

1. Start without `--scan` so you can review the setup first. For example, if your photos are in `/srv/photos` on this host:

   ```sh
   kijanka --tool hash /srv/photos
   ```

2. Press **c** if setup isn't open. Check included, reference and excluded directories, size limits, extensions and exclusion patterns. Old settings can still apply. Use **d** on an unwanted root to remove it from the list. Saved paths must be UTF-8.
3. Press **s** in setup. Check the resolved paths and overlaps, especially where a root is a symlink. Press **Esc** instead of starting the scan, then return to the workspace with **Esc** if needed.
4. Press **r** for Profiles, then **n**. Type an unused name such as `photos`, press **Enter** and wait for **Profile saved**. If prompted to replace an existing profile, press **Esc** to choose another name.

## Reuse or change a profile

From the workspace, press **r** and highlight a named row with **↑/↓**. The first row saves a new profile. Press **?** for local shortcuts if your bindings differ.

| Goal | Default keys |
| --- | --- |
| Load | **Enter** replaces the working setup and clears results and marks. Review setup with **c**, then **s**. Press **Enter** at preflight to scan. |
| Update | After editing setup, return to Profiles, highlight the destination and press **s**, then uppercase **Y** to replace it with the working setup. |
| Rename | **r**, edit the name to an unused one, then **Enter**. Use the new name in future commands. |
| Delete | **d**, check the name, then uppercase **Y**. This removes the profile, not the scanned files. |

To start with the saved `photos` profile, run `kijanka --profile photos`. The name must already exist. Without a profile, Kijanka starts from the last working setup.

## Keep a command-line change deliberately

For a one-off scan of another directory using the saved options:

```sh
kijanka --profile photos /srv/incoming
```

Positional paths replace all included roots. Each of `--reference` and `--exclude` replaces only its own list; repeat the flag for multiple paths. **Omitted lists and filters carry over.** Relative paths start in the directory where you run Kijanka.

The profile's tool stays selected unless you specify `--tool ID` or `--sampled`. Without `--profile`, supplying any root list, even just `--exclude`, defaults to full hashing unless you choose a tool explicitly.

Paths, `--tool` or `--sampled` put the setup in **CLI overrides** mode. Quit to leave the last setup unchanged, or save the reviewed setup under a new name to keep it. Saving or loading a profile in the TUI resumes normal persistence. Loading replaces your overrides, so save first if you need them. `--protocol` and `--strict` apply only to this run.

## If a save fails

Profile writes run one at a time. While **Saving profile…** is visible, navigation and help work, but edits and new jobs wait. **q** waits for the write to finish.

Read the failure report before pressing **Esc**. The previous profiles stay in memory. Note your intended changes. If the report says the configuration changed externally, preserve the other writer's changes and restart to load them before reapplying yours. For a storage error, correct the reported problem and retry the save.

The file is `$XDG_CONFIG_HOME/kijanka/config.toml` (default `~/.config/kijanka/config.toml`). If invalid TOML prevents startup, launch without `--profile` or `--scan` for read-only defaults. Repair the file and restart before saving.

[Use over SSH](use-over-ssh.md) · [Home](../../README.md)
