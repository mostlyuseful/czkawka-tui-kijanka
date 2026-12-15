---
id: kijanka.03-filesystem
title: Simple filesystem tools
status: active
priority: p2
domain: filesystem
slice: 03-filesystem
depends_on:
  - kijanka.02-multi-tool
tags: []
context_files:
  - docs/spec.md
  - README.md
---

# 3. Simple filesystem tools

## Goal
Add the five basic Krokiet filesystem tools in the shared TUI.

## Acceptance Criteria
- [ ] Requested: Empty folders: distinguish nested empty trees and inaccessible/nonempty directories; recheck emptiness before removal.
- [ ] Requested: Empty files: find zero-byte regular files, including changes before cleanup.
- [ ] Requested: Big files: support upstream size ordering, limits and result metadata.
- [ ] Requested: Temporary files: match Core rules and show why entries qualify.
- [ ] Requested: Invalid symbolic links: display paths and failure reasons; operate on the link, never its target.
- [ ] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Use the shared tool selector, pinned Core, tool-specific settings, review and applicable actions. Hash duplicate assumptions (e.g. minimum 1 byte) cannot be carried across.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Sequence dependency: kijanka.02-multi-tool. Start when the preceding phase is complete and execution is requested.
- Verification: For each tool compare real Core fixtures with kijanka results and settings, keyboard review, cancellation and confirmed applicable operations. Verify reference exclusions, stale inputs, permission errors and untouched neighbors.
