---
id: kijanka.05-file-inspection
title: File inspection
status: done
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
- [x] Requested: Broken files: offer upstream supported checks, report reasons separately from unreadable inputs and keep inspection bounded/cancellable.
- [x] Requested: Bad extensions: compare detected formats to names, explain findings and preview applicable corrections.
- [x] Requested: Bad names: expose upstream matching options and review proposed names, collisions and skips without silent overwrites.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Build on the common adapter, file detail pane and immutable action plans. Compare options and actions against the recorded upstream baseline.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Production route: target/debug/kijanka --tool broken-files, bad-extensions, bad-names → Scan::inspect → pinned Core 12.0.2 with checks/options from tools/{broken_files,bad_names,bad_extensions}. BrokenFiles runs as a bounded subprocess of the same executable; access and worker failures go to diagnostics, not the cleanup table. A second check binds results to the original input. Name and extension proposals become frozen same-directory Rename targets, not upstream direct overwrites.
- Verified tests/inspection.sh using non-root PTYs, malformed and valid JSON, permission denial, protected files, a generated PNG, an extensionless control and real confirmed trash/rename. tests/inspection.rs proves early and late conflicts, identity rejection, extensionless opt-in, ambiguous input and cancellation. Child tests kill real timed-out, noisy and cancelled process groups. No mocks. mise run check passed (66 regular tests, manual benchmark ignored), mise run test-ssh including interruption, ShellCheck -x, git diff --check and task validate passed. Added an already locked local serde_json dependency offline; no downloads.
- Bound: 16 paths per worker, two Core threads, 2 GiB address space per process, 4 MiB result, 120 seconds per batch. A failed batch is reported incomplete. Decoder errors can be false positives; never automatically removed.

- Sequence dependency: kijanka.04-duplicate-modes. Start when the preceding phase is complete and execution is requested.
- Verification: Use kijanka on isolated valid, malformed, ambiguous and renamed fixtures. Verify per-tool selection, false positives, cancellation, conflict handling and protected files.
