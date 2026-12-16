---
id: kijanka.01-finish-mvp
title: Finish MVP
status: done
priority: p1
domain: duplicates
slice: 01-finish-mvp
depends_on: []
tags: []
context_files:
- docs/spec.md
- README.md
---

# 1. Finish MVP

## Goal
Close the remaining gaps in the Linux hash and opt-in sampled duplicate workflow before adding tools.

## Acceptance Criteria
- [x] Requested: Reconcile each batch: retain unaffected results, marks, view state and keeper choices. Clear completed marks, invalidate uncertain groups and report when to rescan. Cover partial failures, cancellation, aliases and copies without bypassing fresh verification.
- [x] Requested: Show effective normalized include/reference/exclude roots, precedence, ignored paths and Core limitations before traversal, including CLI overrides. Preserve protected destinations, safe cancellation and valid --scan auto-start.
- [x] Requested: Support conflict-checked contextual bindings, help that reflects them and direct palette access to selection presets and file operations. Never bypass previews, explicit confirmations, sampling risk or keep-one.
- [x] Requested: Break equal group sort keys deterministically by path, independent of input order, view and marked identities.
- [x] Requested: Exercise post-staging and exchange failure recovery and interrupt a real mutation job using only disposable files. Check original, published and recovery paths, cancellation and no further actions.
- [x] Requested: Exercise setup, profiles, custom selection, rebinding, contextual help, palette, fullscreen, resizing and confirmed cleanup over isolated OpenSSH. Check terminal restoration.
- [x] Requested: Record upstream revision provenance and a preview compatibility matrix, distinguishing observed terminal display from encoder tests and untested combinations.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- src/{app,scan,table,actions,config,ui}.rs and tests/ssh.sh. At 1850d76 execution clears the table, root overlap warnings arrive after traversal and the palette lists only top-level commands. Spec §§ Launch, Workspace, Review, File operation contract, Implementation boundaries and MVP acceptance.
- Required for MVP completion. User requested starting this phase now.

## Out of Scope
New scan modes, tool architecture changes and platform ports.

## Notes
- Completed on the working tree following 1850d76. No dependencies.
- Follow-up to the documentation review at 3b00402: the user chose per-plan opt-in for reference links and background profile persistence. Updated docs/spec.md and README.md. tests/reference-links.sh drove the compiled TUI through Y → L and Y → R → L for both link types, including cancelled confirmation, unchanged source and reference, and verified targets. The execution layer also refuses an unapproved plan and checks known reference aliases.
- Profile writes use the exclusive background job slot and publish a new configuration only after success. tests/profile-writes.sh stalled the real configuration check with a disposable FIFO, exercised help during the write, confirmed external-change refusal, and verified that quitting drains a successful save without publishing the rejected profile. mise run check (75 passed, one manual benchmark ignored), mise run test-ssh and ShellCheck passed.
- Production route: target/debug/kijanka → src/main.rs → App::prepare_scan/begin_scan → scan::prepare/run_reviewed → Core. The interactive path reviews normalized roots and rechecks native root identities. CLI --scan auto-starts after drawing the review. Profile, key and palette actions go through the normal guarded handlers and preview/plan path.
- Cleanup route: App::execute → actions::execute_with_updates → real filesystem → Table::reconcile. Retains verified survivors and unaffected groups, drops uncertain groups with a rescan explanation. New destination discovery needs a scan. src/app/tests.rs covers filtering, folds, marks, copy conflicts, hardlinks, stale roots, failed actions and ties.
- Verification: mise run check passed (30 library, 18 app, 6 Core integration); the 16,000-file benchmark passed separately. ShellCheck and git diff --check passed.
- mise run test-ssh passed at 80×24 and 135×35. tests/ssh.sh exercises the compiled binary, real Core, two confirmed trash batches without rescanning between them, preserved reference files, resize, signal restoration and a lost OpenSSH client. The first abrupt disconnect exposed a spinning reader; moving event reads off the owner loop and letting fullscreen draw handle resize fixed it. Test checks process exit. tests/interruption.sh observed an in-progress staging file, sent TERM, verified no publication/next copy and compared originals and terminal flags. No remote host or private dataset.
- Failure injection is test-only: hardlink and symlink errors after staging, missing staged path at the real exchange syscall, failure after real exchange. Tests check original identity or reported recovery path. No mocked production actions.
- docs/compatibility.md records the pinned upstream baseline, inspected move behavior and terminal matrix. Rechecked Kitty auto/forced display over OpenSSH in Xvfb; older Sixel, iTerm2 and tmux results are identified separately. Untested combinations are not claimed.
- Verification: Run mise run check and mise run test-ssh. Trace target/debug/kijanka → App → real Core and file operations. Use disposable isolated roots and document any injected failures.
