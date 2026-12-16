---
id: kijanka.docs-07-troubleshoot
title: Diagnose common scan and terminal failures
status: done
priority: p2
domain: documentation
slice: docs-07-troubleshoot
depends_on:
- kijanka.docs-05-remote
tags:
- diataxis
- how-to
context_files:
- README.md
- src/config.rs
- src/scan.rs
- src/preview.rs
- src/scan/media.rs
---

# Diagnose common scan and terminal failures

## Goal
Operators can move from a symptom to a safe diagnosis and a verified retry.

## Acceptance Criteria
- [x] Requested: Cover empty results, inherited restrictions, permission and kernel failures, invalid TOML, stale caches, missing media tools and absent previews. Use symptom, check, remedy and expected outcome.
- [x] Requested: Link remote and recovery procedures. Preserve protected paths and user settings; do not suggest bypassing safeguards, elevating the scanner or deleting unknown files.
- [x] Necessary: Match reported messages to code. Reproduce invalid settings and one scan failure using temporary directories and record the recovery result.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 7 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/how-to/troubleshoot.md.
- Diagnostics are distributed across the CLI, setup, scan reports and terminal fallback.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Real 80×24 tmux run with isolated invalid TOML opened read-only, s on a missing root reported Invalid included directory, and quit preserved the TOML bytes. Links and diagnostics checked against config.rs, app.rs and scan.rs.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
