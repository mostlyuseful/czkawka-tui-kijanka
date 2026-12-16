# Local Cargo dependency patches

Kijanka uses the following crates.io library sources via [patch.crates-io].
Only the normalized Cargo.toml dependency requirements differ. No library
code was changed. Verify the SHA-256 of each original .crate before extracting.

| Original crate | SHA-256 | Dependency changes |
| --- | --- | --- |
| czkawka_core-12.0.2 | 3db1c6b81ebd57b394eec1d75b0fe4ccd1ac9d3b07c10f5b95bbd3b8428bbcdf | zip 8.1 → 9.0.5; ruzstd 0.8 → 0.9.1 |
| little_exif-0.6.23 | 21eeb58b22d31be8dc5c625004fcd4b9b385cd3c05df575f523bcca382c51122 | quick-xml 0.37.5 → 0.41.0 |

From each archive retain src/, Cargo.toml, README.md, .cargo_vcs_info.json
and LICENSE*; for Core also retain build.rs, benches/, i18n/ and i18n.toml.
The upstream assets, standalone lockfiles and tooling outside that list
are not needed to build these libraries. Upstream license terms remain in
each directory. Kijanka's Cargo.lock pins the actual resolved versions.

Cargo vendor does not copy path dependencies. Include this tree unchanged
in local, Docker and offline builds. When upstream constraints permit,
remove the corresponding patch and rerun the audit and compatibility tests.
