---
id: kijanka.sample-cli-validation
title: Reject ignored sampling parameters at launch
status: parked
priority: p2
domain: workspace
slice: workspace
depends_on: []
tags: []
context_files:
  - src/config.rs
  - docs/reference/cli.md
---

# Sampling override diagnostics

## Goal
Avoid silently ignoring a requested sampling budget.

## Acceptance Criteria
- [ ] With fresh isolated settings, verify both parameter switches without --sampled fail clearly, including with --tool sampled. Verify --sampled --sample-blocks 1 changes the displayed count to 1. Update CLI documentation for the chosen behavior.

## Context
Parent: kijanka.docs-08-cli-config. Observed on 0.1.0 at 80×24: --tool sampled --sample-blocks 1 opened setup with 16 interior blocks. Config::open applies parameters only under args.sampled. An ignored larger request could reduce coverage relative to expectations. Other combinations have not been exhaustively checked.

## Notes
Optional P2 product change: the working invocation and limitation are documented; the documentation roadmap excludes application changes. Reactivate only if the user chooses to pursue validation.

## Out of Scope
Changing defaults, sampling or action verification.
