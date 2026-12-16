# Use Kijanka over SSH

[Install Kijanka](install.md) on the machine that stores the files. Use the account that owns them and a UTF-8 terminal of at least 80×24. Replace `my-server` with your SSH destination. These examples assume `kijanka` is on the remote account's PATH.

## Start a foreground session

From your local terminal, request a pseudo-terminal with `-t`:

```sh
ssh -t my-server 'kijanka --tool hash /srv/photos'
```

Use a directory on **the remote host**. Its saved reference roots, exclusions and filters can still apply. Press **c** if setup isn't open, check the options, then press **s** to review resolved roots. **Enter** starts the scan. Omit `--scan` until you're ready to skip confirmation.

A direct SSH session can end when the connection drops. If you need to reconnect, start inside tmux instead.

## Leave a scan running and reconnect

1. From your local terminal, create a named tmux session **on the host**:

   ```sh
   ssh -t my-server 'tmux new-session -s kijanka'
   ```

2. In the remote tmux shell, run `kijanka --tool hash /srv/photos`, or `kijanka --profile photos` if you've already [saved that profile](manage-profiles.md) under this account. Review and start the scan as above.
3. Detach with the default tmux prefix **Ctrl+b**, then **d**. Don't press **q** in Kijanka: that quits the application.
4. After detaching or losing the connection, reconnect from your local terminal:

   ```sh
   ssh -t my-server 'tmux attach-session -t kijanka'
   ```

Reattaching shows the **same running process**, including any progress while you were away. Check its status before issuing another command. If the session isn't found, list sessions with `ssh my-server 'tmux list-sessions'` and check the host and account.

If Kijanka exited, starting it again won't restore results, marks or pending operations. If a file operation may have been interrupted, [inspect the affected files](recover-interrupted-operations.md) before rescanning or retrying.

## Fall back when previews are blank or slow

Allow a few seconds for the first image. If automatic detection doesn't work through your terminal or tmux, choose a fallback at the next launch. Run one of these in the remote shell:

```sh
kijanka --protocol blocks --tool hash /srv/photos
kijanka --protocol text --tool hash /srv/photos
```

`blocks` renders images with Unicode half-blocks. Use `text` for metadata on a slow link. Both bypass graphics probing for this run. Kijanka doesn't change tmux passthrough settings. See [tested terminal and SSH combinations](../compatibility.md) before forcing a native graphics protocol.

**Text mode still reads files.** Previews can check signatures, read a whole image or run `ffprobe` for video metadata. To avoid preview reads:

1. Launch without `--scan`. Return to the workspace with **Esc**.
2. For tools with previews, widen the terminal to at least 100 columns so the default pane is visible. Press **p** to close it. A narrow window can hide an enabled pane; pressing **p** there can open it instead.
3. Return to setup with **c** and scan. Leave the pane closed and avoid **P** (expanded preview). The scan itself still reads whatever the selected tool requires.

[Manage profiles](manage-profiles.md) · [Home](../../README.md)
