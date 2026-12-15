---
id: kijanka.07-media-modification
title: Media modification
status: active
priority: p2
domain: media
slice: 07-media-modification
depends_on:
  - kijanka.06-media-comparison
tags: []
context_files:
  - docs/spec.md
  - README.md
---

# 7. Media modification

## Goal
Add reviewed EXIF removal and video optimization, preserving originals on failure.

## Acceptance Criteria
- [ ] Requested: EXIF removal: match upstream metadata controls, explain what will be removed and verify the resulting image and metadata.
- [ ] Requested: Video optimization: expose supported options, prerequisites, progress and cancellation; verify output and report actual size changes.
- [ ] Requested: For each workflow show the exact affected files, destinations and conflicts, require confirmation and validate identity, protected paths and staged output before replacement. Report recoverable partial results.
- [ ] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Use shared frozen plans and host services. Modification needs tool-specific output validation, not duplicate matching.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Sequence dependency: kijanka.06-media-comparison. Start when the preceding phase is complete and execution is requested.
- Verification: Run real kijanka on disposable inputs, inspect output with an independent reader, exercise cancellation, unavailable tools and write failure; verify original preservation and no-clobber.
