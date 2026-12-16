# Troubleshoot a scan or preview

Start with **w** in the workspace. Check the last report and the paths it names before changing options. If an operation already started, [check for partial results](recover-interrupted-operations.md) first.

## Invalid configuration or missing profile

If startup fails with `--scan` or `--profile`, launch without either flag. Invalid TOML opens a read-only report with defaults. Don't start cleanup using those defaults: your usual protected roots may be absent.

1. Copy the file named in the report to a safe location before editing. The default is `~/.config/kijanka/config.toml`, or `$XDG_CONFIG_HOME/kijanka/config.toml`.
2. Fix the reported field or binding. If another session changed the file, compare the versions rather than overwriting either.
3. Restart, check that the warning is gone, then open **r** and verify the profile name. [Load or create the profile](manage-profiles.md) on the host running Kijanka.

## Invalid included directory or missing results

- For *Invalid included directory*, check the path on the scan host with `ls -ld -- /path/to/root`. Check the mount and your access to each parent. Restore access or correct the path in **c**. Never drop a reference to bypass an access error.
- For skipped regular files, look for permission errors or unsupported system calls. Check `uname -r` and ask the host administrator whether the environment supports `openat2` and mount IDs from `statx`. Scanning as root is not a substitute.
- For *No duplicates found*, clear the results filter and check **c** for inherited references, exclusions, recursion, extensions and byte limits. With references, duplicate groups need both roles. Multiple names of one inode alone aren't a duplicate group.
- For stale matches, disable *Use hash cache* or *Core media cache* and rescan. If cache storage is unsafe, inspect the reported path and ownership. Similar Videos and Video Optimizer need safe thumbnail storage even with result caching off.

Press **s** and check the resolved roots before **Enter**. Look for fewer warnings in **w**; [try the isolated pair](../tutorials/first-duplicate-scan.md) to distinguish a setup issue from a dataset with no matches.

## Missing video tools or blank previews

Run `ffmpeg -version` and `ffprobe -version` as the same user on the scan host. If missing, use the [distribution package](install.md). Check `ffmpeg -encoders` for the requested encoder; a listed hardware encoder may still need a working device. Test with disposable media before retrying [optimization](modify-media.md).

Highlight a supported image rather than a group heading and press **P**. If the pane stays blank, restart with `--protocol blocks` and compare against [tested combinations](../compatibility.md). If metadata appears but graphics don't, try [SSH without the multiplexer](use-over-ssh.md). Text mode skips graphics, not file reads.

[Home](../../README.md)
