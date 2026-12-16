---
id: kijanka.docs-04-cleanup
title: Review and clean duplicates and filesystem findings
status: done
priority: p2
domain: documentation
slice: docs-04-cleanup
depends_on:
- kijanka.docs-03-safety
tags:
- diataxis
- how-to
context_files:
- README.md
- src/model.rs
- src/table.rs
- src/review.rs
- tests/duplicate-modes.sh
- tests/filesystem.sh
- tests/inspection.sh
---

# Review and clean duplicates and filesystem findings

## Goal
Operators can select the right evidence, review hidden selections and choose a safe operation.

## Acceptance Criteria
- [x] Requested: Cover hash, sampled and unverified name/size workflows. Walk through filtering, aliases, selection rules, keeper changes, confirmation, copy versus default move, conflict choices and reconciliation.
- [x] Requested: Cover the five filesystem searches and three inspection tools, including individual-file risks, protected roots, unavailable actions and no-clobber name corrections. Link safety and recovery rather than repeating their rationale.
- [x] Necessary: Replay representative successful and rejected plans on disposable files. Check the procedures against tests/duplicate-modes.sh, tests/filesystem.sh and tests/inspection.sh.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 4 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/how-to/clean-duplicates.md and docs/how-to/review-filesystem-findings.md.
- Grouped and flat results have different capabilities; metadata matching is not proof of equality.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Reviewed against sources and ran real TUI fixtures in tests/: duplicate-modes.sh, filesystem.sh, inspection.sh: blocked mismatches, protected fixtures and verified renames. All passed; 59 local links checked.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
