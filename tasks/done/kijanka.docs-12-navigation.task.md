---
id: kijanka.docs-12-navigation
title: Finish README navigation and verify documentation coverage
status: done
priority: p2
domain: documentation
slice: docs-12-navigation
depends_on:
- kijanka.docs-11-contribute
tags:
- diataxis
- navigation
context_files:
- README.md
- docs/compatibility.md
- docs/adr/0001-tool-evidence.md
- docs/adr/0002-media-publication.md
- tests/packages.sh
---

# Finish README navigation and verify documentation coverage

## Goal
Users and contributors can find their next action or lookup page from a compact README.

## Acceptance Criteria
- [x] Requested: Group links by reader goal and audience. Retain the banner, concise introduction, install and first-scan entry points, safety links and access to the compatibility matrix, specification and ADRs.
- [x] Requested: Remove duplicated detail only after checking that its replacement is complete. Check every approved page is reachable and each page addresses a distinct reader need.
- [x] Necessary: Compare coverage against the pre-migration README. Check local links, images and heading anchors in the checkout and extracted package layouts, and reconcile any missing coverage before closing.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 12 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: README.md and only necessary navigation links in the migrated pages.
- This closes the migration after the contributor, operator, reference, explanation and packaging slices land.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Checked pre-migration README by topic and inline examples; preserved timing details in tools.md, linked all 19 new pages and 4 existing documents directly. 118 local links/images/anchors passed in each of checkout, Arch, Debian and source layouts after mise run package -- v0.1.0 (.tmp/docs-final.Z9lgSd). tests/packages.sh passed. No remote publication.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
