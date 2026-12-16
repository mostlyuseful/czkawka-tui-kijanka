# Install or upgrade Kijanka

Use a current Linux host with `/proc`, `openat2` and mount IDs from `statx` (Linux 5.8+). Install on the machine that stores the files.

## From a package

If release assets are available, download the package for your system and `SHA256SUMS` from the same GitHub Release into an empty directory. Check the filename and version before installing. For example, for version 0.1.0:

**Arch Linux (x86_64)**

```sh
grep -F '  kijanka-0.1.0-1-x86_64.pkg.tar.zst' SHA256SUMS | sha256sum --check - &&
  sudo pacman -U ./kijanka-0.1.0-1-x86_64.pkg.tar.zst
```

**Debian 13 (amd64)**

```sh
grep -F '  kijanka_0.1.0-1_amd64.deb' SHA256SUMS | sha256sum --check - &&
  sudo apt install ./kijanka_0.1.0-1_amd64.deb
```

Check that the package you intend to install reports **OK**. Checksums detect corruption, not a compromised release. Run `kijanka --version` and start `kijanka` as your ordinary user. Install newer versions the same way. Remove with `sudo pacman -R kijanka` or `sudo apt remove kijanka`; user profiles and caches remain.

The host's `ffmpeg` package supplies FFmpeg and ffprobe for video features. It is optional on Arch and recommended on Debian. For a minimal Debian installation use `sudo apt install --no-install-recommends ./kijanka_0.1.0-1_amd64.deb`. Neither Rust nor Docker is needed to run an installed package.

If the checksum fails, stop and obtain the matching pair of downloads again. For local builds use the files in `dist/`.

## From a checkout

If no release is available, use a checkout with Git, a C toolchain and [mise](https://mise.jdx.dev/). Review and trust `mise.toml`, then run from the project root:

```sh
mise install
mise exec -- cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
kijanka --version
```

This changes PATH only in the current shell. You can also invoke `./target/release/kijanka` directly.

[Try a safe first scan](../tutorials/first-duplicate-scan.md) · [Home](../../README.md)
