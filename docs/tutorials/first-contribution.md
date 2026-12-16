# Build Kijanka and check one sampling rule

By the end you'll have a local debug binary and a passing test for the boundary between full and partial reads. No personal files or cleanup operations are needed.

## Start with a checkout

Use a current Linux host with Git, a C toolchain and [mise](https://mise.jdx.dev/). Start at the root of a trusted Kijanka Git checkout. If you have an existing local repository, you can make a separate working copy of its **committed** version in a new directory:

```sh
git clone /path/to/your/kijanka kijanka-practice
cd kijanka-practice
```

Read `mise.toml` and the hook configuration before trusting the project. The following installs the pinned development tools and builds locked dependencies; the first run needs network access. Accept mise's trust prompt only after review.

```sh
mise install
mise tasks validate
mise run build
./target/debug/kijanka --version
```

Expect a successful task validation and `kijanka` followed by the version in `Cargo.toml`. To inspect the available switches, run `mise run dev -- --help`.

## Check a boundary

Open `src/sampling.rs` and find `disjoint_strata_and_small_files`. The test uses five interior blocks of three bytes, plus the first and last blocks. Predict what happens at 21 and 22 bytes, then run just that test:

```sh
mise exec -- cargo test --locked --lib sampling::tests::disjoint_strata_and_small_files -- --exact
```

Look for **1 passed** (not zero tests). At 21 bytes the test expects one complete range. At 22 it checks seven disjoint blocks. You now have a small check to rerun after editing that logic.

For ongoing development, `mise run setup` fetches locked dependencies and installs local **prek Git hooks**, changing what runs on commit. It's optional for this exercise. Before changing dependencies, install Cargo Audit (`cargo install cargo-audit --version 0.22.0 --locked`). Commits touching `Cargo.toml` or `Cargo.lock` run `mise run audit`, which needs network access to refresh RustSec before checking the lockfile. Read [how detection works](../explanation/duplicate-detection.md) or [run the wider checks](../how-to/build-and-release.md#verification).

[Home](../../README.md)
