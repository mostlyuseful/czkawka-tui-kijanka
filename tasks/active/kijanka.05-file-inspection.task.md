---
id: kijanka.05-file-inspection
title: File inspection
status: active
priority: p2
domain: inspection
slice: 05-file-inspection
depends_on:
  - kijanka.04-duplicate-modes
tags: []
context_files:
  - docs/spec.md
  - README.md
---

# 5. File inspection

## Goal
Add the three Krokiet inspection workflows.

## Acceptance Criteria
- [ ] Requested: Broken files: offer upstream supported checks, report reasons separately from unreadable inputs and keep inspection bounded/cancellable.
- [ ] Requested: Bad extensions: compare detected formats to names, explain findings and preview applicable corrections.
- [ ] Requested: Bad names: expose upstream matching options and review proposed names, collisions and skips without silent overwrites.
- [ ] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Build on the common adapter, file detail pane and immutable action plans. Compare options and actions against the recorded upstream baseline.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Sequence dependency: kijanka.04-duplicate-modes. Start when the preceding phase is complete and execution is requested.
- Verification: Use kijanka on isolated valid, malformed, ambiguous and renamed fixtures. Verify per-tool selection, false positives, cancellation, conflict handling and protected files.
