---
id: kijanka.hardened-release
title: Resolve RustSec blockers and verify fresh release packages
status: active
priority: p1
domain: packaging
slice: release
depends_on: []
tags: [security]
context_files:
  - Cargo.toml
  - Cargo.lock
  - scripts/package.sh
  - tests/packages.sh
  - docs/adr/0003-video-input-policy.md
---

# Finish the hardened release

## Goal
Complete S1 and R1 from the pre-publication hardening decisions. This is required work, blocked pending a dependency baseline decision or compatible upstream fixes.

## Acceptance Criteria
- [ ] Requested (S1/S1a): refreshed `mise run audit` and `prek run --all-files` pass without suppressing advisories.
- [ ] Necessary: check dependency and API compatibility with `mise run check`, disposable archive and EXIF fixtures, media and SSH regressions. Preserve source provenance, notices and offline rebuild inputs if dependency sources change.
- [ ] Requested (S6/R1): commit verified changes, build from clean HEAD with `mise run package -- v0.1.0` (use the current Cargo version), verify both container installs, help/version and removal, run `bash tests/packages.sh` and check all three SHA-256 sums. Confirm source contents match HEAD.

## Context
At 825ea47 the clean local release command refreshed RustSec and stopped before Docker on 11 findings. Existing `dist/` outputs predate the sampling CLI correction; do not distribute them. Independent review and the public registry index confirmed that a lockfile-only upgrade cannot meet these requirements:

- Core 12.0.2 requires zip ^8.1 (locked 8.6.0; combined fix >=9.0.5; RUSTSEC-2026-0367, -0368, -0369, -0429, -0545 through -0548).
- Core requires ruzstd ^0.8 (locked 0.8.3; fix >=0.9.1; RUSTSEC-2026-0344).
- little_exif 0.6.23 requires quick-xml ^0.37.5 (fix >=0.41.0; RUSTSEC-2026-0194 and -0195). Core's separate quick-xml 0.41 dependency does not replace it.

## Notes
Resume only with approved scope for reproducible dependency patches to the pinned Core and EXIF sources, or compatible upstream releases. First test resolution, audit and compilation in isolation. If patched inputs are required, account for them in the tracked build context, Docker stages and source bundle. No authorization follows from this record.

## Out of Scope
Waiving checks, history rewriting, publishing, pushing and unrelated upgrades.
