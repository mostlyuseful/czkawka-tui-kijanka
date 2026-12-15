---
id: kijanka.06-media-comparison
title: Media comparison
status: active
priority: p2
domain: media
slice: 06-media-comparison
depends_on:
  - kijanka.05-file-inspection
tags: []
context_files:
  - docs/spec.md
  - README.md
---

# 6. Media comparison

## Goal
Support similarity-based review with Krokiet-compatible controls and evidence.

## Acceptance Criteria
- [ ] Requested: Similar images: expose algorithm and similarity options, scores and side-by-side comparison.
- [ ] Requested: Similar videos: expose upstream options, grouping and video contact sheets.
- [ ] Requested: Same music: expose supported comparison methods and metadata, show the reason for matches.
- [ ] Requested: Bound remote preview costs, cancel stale decoding, provide text-only fallbacks and explain missing local codecs/tools. Never treat similarity as a verified content hash.
- [ ] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- src/preview.rs currently handles single still images. Use real Core tools, shared settings, caches and applicable reviewed operations.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Sequence dependency: kijanka.05-file-inspection. Start when the preceding phase is complete and execution is requested.
- Verification: Exercise each production route on disposable similar and dissimilar media. Check grouping, settings, review, protected originals, cancellation, resizing, SSH graphics and text fallback.
