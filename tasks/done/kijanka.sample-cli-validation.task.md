---
id: kijanka.sample-cli-validation
title: Reject ignored sampling parameters at launch
status: done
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
- [x] With fresh isolated settings, verify both parameter switches without --sampled fail clearly, including with --tool sampled. Verify --sampled --sample-blocks 1 changes the displayed count to 1. Update CLI documentation for the chosen behavior.

## Context
Parent: kijanka.docs-08-cli-config. Observed on 0.1.0 at 80×24: --tool sampled --sample-blocks 1 opened setup with 16 interior blocks. Config::open applies parameters only under args.sampled. An ignored larger request could reduce coverage relative to expectations. Other combinations have not been exhaustively checked.

## Notes
Approved follow-up. Config::open rejects overrides before reading settings when Clap waives the --sampled requirement due to conflicts. CLI help and reference updated. Verified all eight combinations of either parameter alone or with --tool sampled, --tool hash or --strict failed with a --sampled diagnostic and no configuration write. Fresh 80×24 tmux sessions showed 1 interior block with 1048576 bytes by default and 2097152 with --sample-bytes 2M. Named profile regression tests preserve omitted values. mise run check passed (76 tests, one manual benchmark ignored).

## Out of Scope
Changing defaults, sampling or action verification.
