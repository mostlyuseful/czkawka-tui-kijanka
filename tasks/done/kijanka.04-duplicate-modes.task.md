---
id: kijanka.04-duplicate-modes
title: Additional duplicate modes
status: done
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
- [x] Requested: Name: match upstream options and grouping on identical names with different contents and sizes.
- [x] Requested: Size: expose size-only search and correctly distinguish it from the candidate phase of sampling.
- [x] Requested: Label evidence in profiles, results and review. Establish safe action semantics before enabling any cleanup; do not extend the sampling exception or relax hash verification implicitly.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Before this phase, src/scan.rs used size candidates only for sampled hashing. docs/spec.md restricts MVP grouping and validation. Resolve any conflict with the user before changing those requirements.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Production route: kijanka --tool name/size → scan::run_reviewed → Core Name, SizeName or Size → native result groups labelled UNVERIFIED. Case-sensitive and joint size toggles live in setup and profiles. Ambiguous lossy names are skipped. The non-MVP tool extension does not alter docs/spec.md or hash/sample verification.
- Safety: no linking or keep-one override. Planning requires a retained original but does not establish content equality. After confirmation, the worker requires fresh, full BLAKE3 agreement across the entire group before its first mutation. A mismatching last member blocks even the first write. Metadata changes reject stale inputs.
- Verified tests/duplicate-modes.sh against the real binary on disposable 80×24 tmux sessions: each mode rejected same-length different contents, retained both originals, then trashed only an equivalent ordinary copy after rescan and explicit confirmation. tests/duplicate_modes.rs covers case, differing sizes, combined mode, aliases, references, cancellation, unsupported actions and group prevalidation. No doubles. mise run check (63 regular tests, manual benchmark ignored), mise run test-ssh, tests/filesystem.sh, ShellCheck -x, git diff --check passed.

- Sequence dependency: kijanka.03-filesystem. Start when the preceding phase is complete and execution is requested.
- Verification: Through kijanka test both modes on equal and unequal content, aliases, references, mode changes, cancellation and unsupported actions. Regress hash and sampling.
