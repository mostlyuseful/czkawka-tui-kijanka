---
id: kijanka.docs-10-detection
title: Explain duplicate evidence and caching trade-offs
status: done
priority: p2
domain: documentation
slice: docs-10-detection
depends_on:
- kijanka.docs-09-controls
tags:
- diataxis
- explanation
context_files:
- README.md
- src/sampling.rs
- src/scan.rs
- src/actions.rs
- tests/core.rs
- docs/adr/0001-tool-evidence.md
---

# Explain duplicate evidence and caching trade-offs

## Goal
Users understand why results, scan costs and action-time verification differ.

## Acceptance Criteria
- [x] Requested: Contrast full hashing, metadata candidates, deterministic sampled evidence and similarity. Explain why repeated sampling cannot rule out missed differences and why transfer integrity is separate.
- [x] Requested: Explain shared cache preferences, distinct formats, invalidation, timestamp limits, thumbnail storage and fresh verification. Link exact settings and safety rules instead of duplicating tables.
- [x] Necessary: Trace claims against src/sampling.rs, src/scan.rs, src/actions.rs and tests/core.rs. Check a small-file example and the default large-file sampling budget.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 10 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/explanation/duplicate-detection.md and docs/explanation/caching.md.
- Separate Core grouping and cached results from the evidence that permits an operation.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Traced ranges, key and fingerprint, scan cache eligibility and direct action digest. Three sampling tests (including 6 bytes, 18 << 20 budget, missed difference and complete copy) and six tests/core.rs checks passed.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
