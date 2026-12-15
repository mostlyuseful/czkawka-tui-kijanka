---
id: kijanka.02-multi-tool
title: Multi-tool foundation
status: done
priority: p1
domain: workspace
slice: 02-multi-tool
depends_on:
- kijanka.01-finish-mvp
tags: []
context_files:
- docs/spec.md
- README.md
---

# 2. Multi-tool foundation

## Goal
Make the shared workspace usable by tools beyond duplicate hashing without changing existing review guarantees.

## Acceptance Criteria
- [x] Requested: Route the real tool selector through per-tool options, Core adapter, result models, keyboard review, progress, cancellation and diagnostics. Advertise only working tools.
- [x] Requested: Keep existing profiles and CLI compatible. Snapshot settings, invalidate stale results across switches and isolate tool-specific state, caches and evidence.
- [x] Requested: Expose only applicable actions. Keep reference protection, selection identity, preview, confirmation, validation, interruption and reconciliation independent of duplicate-only assumptions. Record the chosen upstream baseline and consequential architecture decisions.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- src/{main,app,config,scan,model,table,review,actions,ui}.rs. Results, plans and scan settings currently assume duplicate groups.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Production path: kijanka → Config::open (including v1 boolean migration) → App::switch_tool via sidebar/palette or CLI --tool → profile snapshot → scan::prepare/search → Core hash or size plus sampled BLAKE3. Typed Evidence selects the verifier; the operation catalog controls the palette, menu and planner. Tool changes refuse outstanding marks and invalidate previous jobs/results. Decision and baseline: docs/adr/0001-tool-evidence.md.
- Verified offline: mise run check (30 library, 20 app, 6 integration, manual benchmark ignored); ShellCheck; mise run test-ssh. Real OpenSSH PTY switched hash → sampled → hash at 80 columns, rediscovered protected originals, and performed confirmed trash. tests/interruption.sh verified TERM during sampled copy. No mocked services. App/config tests check stale view jobs, marks, confirmation differences, unsupported tool and strict/sampled rejection; both workflows retain the five supported operations.

- Sequence dependency: kijanka.01-finish-mvp. Start when the preceding phase is complete and execution is requested.
- Verification: Exercise both hash and sampled modes through kijanka and test dispatch, unsupported actions and switching on disposable data; rerun the Rust and SSH suites.
