---
id: kijanka.04-duplicate-modes
title: Additional duplicate modes
status: active
priority: p2
domain: duplicates
slice: 04-duplicate-modes
depends_on:
  - kijanka.03-filesystem
tags: []
context_files:
  - docs/spec.md
  - README.md
---

# 4. Additional duplicate modes

## Goal
Expose name and size duplicate grouping without treating them as proof of equal content.

## Acceptance Criteria
- [ ] Requested: Name: match upstream options and grouping on identical names with different contents and sizes.
- [ ] Requested: Size: expose size-only search and correctly distinguish it from the candidate phase of sampling.
- [ ] Requested: Label evidence in profiles, results and review. Establish safe action semantics before enabling any cleanup; do not extend the sampling exception or relax hash verification implicitly.
- [ ] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- src/scan.rs uses size candidates only for sampled hashing. docs/spec.md restricts MVP grouping and validation. Resolve any conflict with the user before changing those requirements.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Sequence dependency: kijanka.03-filesystem. Start when the preceding phase is complete and execution is requested.
- Verification: Through kijanka test both modes on equal and unequal content, aliases, references, mode changes, cancellation and unsupported actions. Regress hash and sampling.
