---
id: kijanka.docs-06-media
title: Compare media and publish verified modifications
status: done
priority: p2
domain: documentation
slice: docs-06-media
depends_on:
- kijanka.docs-03-safety
tags:
- diataxis
- how-to
context_files:
- README.md
- src/scan/media.rs
- src/actions/modify.rs
- tests/media.sh
- tests/modify.sh
- tests/exif-jxl.sh
---

# Compare media and publish verified modifications

## Goal
Operators can review similar media and choose separate EXIF-cleaned or optimized outputs safely.

## Acceptance Criteria
- [x] Requested: Cover similar images, visual and audio-only video matching, music rules, paired previews and survivor selection. Distinguish similarity consent from duplicate verification.
- [x] Requested: Cover tag preservation, format limits, video settings, required tools, template restrictions, separate outputs, explicit replacement, verification limits and failure recovery.
- [x] Necessary: Check examples against tests/media.sh, tests/modify.sh and tests/exif-jxl.sh, including preserved originals, rejected input and output conflicts. Do not infer untested hardware support.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 6 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/how-to/compare-media.md and docs/how-to/modify-media.md.
- Discovery supports formats that cannot necessarily be published safely.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Reviewed against sources and ran real TUI fixtures in tests/: media.sh, modify.sh and exif-jxl.sh: comparisons, preservation, conflicts and rejected animation. All passed; 59 local links checked.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
