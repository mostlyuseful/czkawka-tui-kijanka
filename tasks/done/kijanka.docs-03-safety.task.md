---
id: kijanka.docs-03-safety
title: Explain cleanup safeguards and recover interrupted operations
status: done
priority: p1
domain: documentation
slice: docs-03-safety
depends_on:
- kijanka.docs-01-first-scan
tags:
- diataxis
- explanation
- how-to
context_files:
- README.md
- src/actions.rs
- src/actions/modify.rs
- src/app.rs
- tests/reference-links.sh
- tests/interruption.sh
- docs/adr/0002-media-publication.md
---

# Explain cleanup safeguards and recover interrupted operations

## Goal
Operators understand what Kijanka protects and can inspect a partial operation without making recovery harder.

## Acceptance Criteria
- [x] Requested: Explain evidence, frozen plans, verification, hidden marks, keepers, last-copy protection, alias identity and why batches are not atomic. Distinguish Y, R, U, L and A by applicable operation and order.
- [x] Requested: Give separate recovery paths for trash, interrupted transfers, link exchanges and media replacement. Identify possible displaced originals, when to preserve staging files and when to rescan. Do not prescribe blind removal or retries.
- [x] Necessary: Check prompts against src/app.rs and tests/reference-links.sh. Trace recovery names through the link and media failure tests and tests/interruption.sh; verify examples only on disposable fixtures.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 3 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/explanation/safety-model.md and docs/how-to/recover-interrupted-operations.md.
- The README scatters safety advice across several sections. The reference opt-in permits shared writes through links, not deletion of reference paths.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Verified src/actions.rs and modify.rs recovery paths, both cargo test --locked --lib failure tests, tests/reference-links.sh and tests/interruption.sh (13,107,200 bytes staged before TERM, originals intact). 26 links passed.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
