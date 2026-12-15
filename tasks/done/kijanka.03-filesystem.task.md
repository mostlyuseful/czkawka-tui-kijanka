---
id: kijanka.03-filesystem
title: Simple filesystem tools
status: done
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
- [x] Requested: Empty folders: distinguish nested empty trees and inaccessible/nonempty directories; recheck emptiness before removal.
- [x] Requested: Empty files: find zero-byte regular files, including changes before cleanup.
- [x] Requested: Big files: support upstream size ordering, limits and result metadata.
- [x] Requested: Temporary files: match Core rules and show why entries qualify.
- [x] Requested: Invalid symbolic links: display paths and failure reasons; operate on the link, never its target.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Use the shared tool selector, pinned Core, tool-specific settings, review and applicable actions. Hash duplicate assumptions (e.g. minimum 1 byte) cannot be carried across.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Production path: target/debug/kijanka --tool … --scan → App → scan::Scan::filesystem → five pinned Core finders → flat table and operation catalog → frozen plan → regular-file or no-follow link/tree worker. File limit and direction, temporary suffixes and optional empty-content criteria are profile settings. Reference directories are excluded before ranking and remain protected. Trash and delete are supported for all five; only regular files support verified transfers.
- Verified with cargo build --locked and timeout 55 bash tests/filesystem.sh: five real 80×24 tmux sessions checked reason, details, applicable menu, mark, review and confirmed trash, retained references and reconciled items. No fake service. tests/filesystem.rs covers stale and repaired inputs, cycles, nested trees, permissions (non-root UID 1000), custom suffix, order/limit, cancellation, copy bytes, non-ASCII and NUL content. App tests edit count/direction and bulk select. mise run check passed (61 regular tests, manual benchmark ignored); mise run test-ssh including interruption passed. ShellCheck -x, git diff --check passed.
- Root protection intentionally splits a wholly empty root into its children. The review lists all affected directories. Permanent deletion uses only bottom-up rmdir; partial completion is reported. Core's maximum-link-depth classification is verified against actual resolution, not used as authority to unlink a working link.

- Sequence dependency: kijanka.02-multi-tool. Start when the preceding phase is complete and execution is requested.
- Verification: For each tool compare real Core fixtures with kijanka results and settings, keyboard review, cancellation and confirmed applicable operations. Verify reference exclusions, stale inputs, permission errors and untouched neighbors.
