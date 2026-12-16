---
id: kijanka.docs-11-contribute
title: Guide contributors through a first local check and package release
status: done
priority: p2
domain: documentation
slice: docs-11-contribute
depends_on:
- kijanka.docs-02-package-docs
- kijanka.docs-10-detection
tags:
- diataxis
- tutorial
- how-to
context_files:
- README.md
- mise.toml
- .github/workflows/release.yml
- scripts/package.sh
- tests/packages.sh
---

# Guide contributors through a first local check and package release

## Goal
Contributors can complete a first local verification; maintainers can prepare a release without accidentally publishing.

## Acceptance Criteria
- [x] Requested: Provide a bounded first checkout, tool setup, build and focused test with expected results. Explain hook effects before installation and keep publishing out of the tutorial.
- [x] Requested: Document release prerequisites, source and binary outputs, version/tag gate, dependency notices, checksums, smoke tests, failures, permissions and the difference between local validation and a publishing tag push.
- [x] Necessary: Check mise tasks validate, the documented test and a mismatched tag rejection. Verify release asset names against the workflow and package tests; distinguish local checks from unverified remote execution.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 11 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/tutorials/first-contribution.md and docs/how-to/build-and-release.md.
- The release job publishes on matching tags; no remote publication is required to verify these instructions.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Verified mise tasks validate (9), mise run build, 0.1.0 version, exact disjoint_strata_and_small_files (1 passed), scripts/package.sh v0.1.0-invalid rejection. Compared release.yml, package script and tests. Remote workflow not run.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
