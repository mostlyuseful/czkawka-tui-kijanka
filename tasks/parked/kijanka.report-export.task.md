---
id: kijanka.report-export
title: Consider one-way export of review results
status: parked
priority: p2
domain: workspace
slice: workspace
depends_on: []
tags: []
context_files:
  - docs/spec.md
  - src/app.rs
---

# One-way report export

## Goal
Consider an explicitly saved, non-resumable report usable outside the TUI.

## Acceptance Criteria
- [ ] Proposed: agree a report format and scope, then exercise a reviewed export from the real TUI on disposable results. Confirm correct paths, no overwrite and no replay of selections or actions.

## Context
- Discovered from: kijanka.07-media-modification while comparing common actions. At f9be31f586f9473a91b9fe3785b7ba76ddaecf44 Krokiet ui/screens/action_buttons.slint exposes a Save popup. Kijanka displays reports in memory. Upstream format and desired filtering/privacy rules have not been investigated.
- Optional, p2: a separate persistent export is not a requested phase 07 file transformation or an acceptance gate in the seven tasks. It is distinct from restoring results, which docs/spec.md excludes.

## Notes
- Parked until the user chooses to pursue export. No execution authority or new dependencies. No outstanding task dependencies.

## Out of Scope
Session persistence, scanning on a client, uploads and automatic export.
