# Build packages and release Kijanka

## Build locally

Run `mise run package` from the checkout, or `bash scripts/package.sh` without mise. Install Cargo Audit with `cargo install cargo-audit --version 0.22.0 --locked`. Each build runs `cargo audit` before Docker, even if the dependency hook didn't run. A failed advisory refresh or vulnerability finding stops the build. Run `mise run audit` to diagnose; resolve advisories in the locked dependency graph before retrying.

Use a local Docker Engine with Buildx and an amd64 builder. Allow several GiB for image layers, vendored crates and two release builds. The first build downloads digest-pinned official Rust/Debian and Arch images and the dependencies in `Cargo.lock`. Compilation then runs without network access.

The script uses [PKGBUILD](../../packaging/arch/PKGBUILD) with non-root `makepkg` and [dpkg-deb](../../packaging/debian/build.sh) on Debian 13. It installs, smoke-tests and removes each package inside its build container, not on the host. Find both packages, a source archive and `SHA256SUMS` in `dist/`. Repeat builds replace outputs of the same version. Verify all three with `(cd dist && sha256sum --check SHA256SUMS)`. Run `bash tests/packages.sh` for additional metadata and tag checks (requires `bsdtar` and `dpkg-deb`).

Use the local default builder. Check free space first. Build from a clean Git checkout: staged, unstaged or untracked changes stop the build. The lockfile and allowlisted build inputs come from the same commit, never ignored files. Review tracked files before tagging. For a source archive without Git metadata use the rebuild procedure below.

For version 0.1.0, expect these assets:

- `kijanka-0.1.0-1-x86_64.pkg.tar.zst`
- `kijanka_0.1.0-1_amd64.deb`
- `kijanka-0.1.0-source.tar.gz`
- `SHA256SUMS`

The package checks include installed documentation and source inputs. If a build stops, don't assume existing artifacts came from that run. Fix the reported stage, rebuild and verify the checksums and version before [installation](install.md).

## Rebuild or relink

Kijanka is [MIT licensed](../../LICENSE). Dependencies retain their own licenses. The packages include third-party notices, including LGPL-2.1 rawler and MPL-2.0 Symphonia. The matching `kijanka-VERSION-source.tar.gz` release asset includes the Rust sources, vendored dependencies and Cargo configuration. Keep `patches/` alongside `vendor/`: it contains the pinned Core and little_exif libraries with three dependency requirements updated for RustSec. Their source checksums and changes are recorded in `patches/README.md`. Extract it and run `cargo build --frozen --release` in its top-level directory with the Rust version in `mise.toml` and a C toolchain. To relink with a modified library, copy its directory outside `vendor/`, use a Cargo path override and rebuild offline.

For standalone Arch packaging use an ordinary user with the Arch build tools and Cargo. From a release source directory skip straight to the last line. From a **fresh** checkout, first prepare the dependencies and notices. The redirects create or overwrite local files; don't run over existing Cargo settings or vendored sources.

```sh
mkdir -p .cargo
cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml
bash packaging/notices.sh > THIRD-PARTY.txt
(cd packaging/arch && makepkg)
```

## Publish only an approved release

The [release workflow](../../.github/workflows/release.yml) runs the same task on pushed `v*` tags. Only a stable tag matching `Cargo.toml` exactly (e.g. `v0.1.0`) can publish. Run `mise run package -- v0.1.0` to test that gate locally without publishing. GitHub Actions needs permission to write release assets. No AUR or APT repository is configured.

1. Check the version and lockfile in the reviewed revision. A negative check, `bash scripts/package.sh v0.1.0-invalid`, should fail with *Expected release tag* before Docker starts.
2. Run the matching local build and checks above. This creates no tag. Inspect all four outputs before authorizing publication.
3. Only when ready to publish, have an authorized maintainer push the exact matching version tag to the intended GitHub repository. The build job has read-only repository access. A separate `contents: write` job downloads that run's artifact by ID without checking out or running project code. It verifies the manifest digest and exact three file checksums before using `gh release create --verify-tag --generate-notes` with the four assets.
4. Check the release, tag revision, asset names and downloaded checksums. On failure inspect the workflow log and any existing release before retrying. Don't retarget a published tag. The workflow describes intended remote behavior; local Docker tests do not verify GitHub publication.

Dependabot checks action commits and Docker images weekly. Review changes to the full action SHAs and image digests. Keep the Rust tag in `packaging/Dockerfile` aligned with `mise.toml` and update its digest together with the tag.

## Verification

Run the shell fixtures as an unprivileged user from the repository root. They use `tmux`, the debug binary and disposable files.

```sh
mise run check                # formatting, Clippy and Rust tests; needs ffmpeg and ffprobe
mise run build
bash tests/filesystem.sh      # all five filesystem tools at 80×24
bash tests/duplicate-modes.sh # unverified name/size matches and guarded cleanup
bash tests/reference-links.sh # full and sampled reference-link confirmations
bash tests/profile-writes.sh  # responsiveness, save failure and exit during a write
bash tests/inspection.sh      # FFmpeg, zip and zstd
bash tests/media.sh           # ffmpeg and ffprobe
bash tests/modify.sh          # ffmpeg, ffprobe and ExifTool
bash tests/exif-jxl.sh        # ImageMagick (magick), cjxl, djxl, jxlinfo and ExifTool
mise run test-ssh             # OpenSSH client/server and inotify-tools
KIJANKA_MEDIA_SSH=1 bash tests/ssh.sh # OpenSSH and FFmpeg; Unicode blocks and resize
```

The SSH smoke test runs the compiled binary over an isolated OpenSSH PTY using disposable keys and a pipe, with no listening port. It checks preflight, profiles, shortcuts, custom selection, two consecutive cleanup batches, resizing, protected files, an interrupted scan and a lost SSH client. A separate local PTY test interrupts a staged copy and checks that no file was published and no next copy started. It expects a checkout path without spaces. The Rust suite includes real Core and filesystem fixtures, rendering tests, injected disk-full failure and a synthetic 30,000-row workspace. Native graphics rendering depends on the client and multiplexer; encoder tests alone don't verify a specific terminal.


[First build](../tutorials/first-contribution.md) · [Home](../../README.md)
