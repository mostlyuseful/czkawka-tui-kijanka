---
id: kijanka.07-media-modification
title: Media modification
status: done
priority: p2
domain: media
slice: 07-media-modification
depends_on:
- kijanka.06-media-comparison
tags: []
context_files:
- docs/spec.md
- README.md
---

# 7. Media modification

## Goal
Add reviewed EXIF removal and video optimization, preserving originals on failure.

## Acceptance Criteria
- [x] Requested: EXIF removal: match upstream metadata controls, explain what will be removed and verify the resulting image and metadata.
- [x] Requested: Video optimization: expose supported options, prerequisites, progress and cancellation; verify output and report actual size changes.
- [x] Requested: For each workflow show the exact affected files, destinations and conflicts, require confirmation and validate identity, protected paths and staged output before replacement. Report recoverable partial results.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Use shared frozen plans and host services. Modification needs tool-specific output validation, not duplicate matching.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Production path: target/debug/kijanka --scan --tool exif-removal / video-optimizer → App → scan::Scan::modify → Core ExifRemover / VideoOptimizer → reviewed native paths and frozen tag codes, crop geometry and encoding options → actions::execute_with_updates → private staged copy, Core EXIF editor or local FFmpeg, validation and NOREPLACE/EXCHANGE → Table::reconcile. No automatic mutation. See README.md, docs/compatibility.md and docs/adr/0002-media-publication.md for Krokiet references, safe template subset, supported formats and recovery.
- tests/modify.sh drove actual tmux sessions on generated data: independent ExifTool checks of removed Artist and preserved Make, ffprobe AAC and resize/black-bar checks, actual byte deltas, sibling and replacement modes, refused larger output, existing and late destination collisions, protected copies, missing tools via isolated PATH, failed staging via chmod, substituted inode with a second successful item, ordinary trash review, and x cancellation during encoding with private stage cleanup. No mocked services. A test-only fault after the real exchange proves the displaced original's identity and bytes survive at the reported recovery path. Hardware encoders and exhaustive format coverage were not tested.
- Verified mise run check (71 passed, one manual benchmark ignored), mise run test-ssh (including disconnect and interrupted copy), KIJANKA_MEDIA_SSH=1 bash tests/ssh.sh, all five terminal fixture suites (filesystem, duplicate-modes, inspection, media, modify), ShellCheck -x, git diff --check and task validate. The SSH fixture now waits for the full-width review before sending Y after resize; a prior run remained on the review screen. The batch summary persists when dismissing a report. Used installed tools and the existing offline Cargo graph only; little_exif and tiff were already locked.

- Optional follow-ups, only on user request: kijanka.extended-media-validation (additional still formats currently refused) and kijanka.report-export (separate non-resumable Save feature, not part of transformation or execution reports).
- Sequence dependency: kijanka.06-media-comparison. Start when the preceding phase is complete and execution is requested.
- Verification: Run real kijanka on disposable inputs, inspect output with an independent reader, exercise cancellation, unavailable tools and write failure; verify original preservation and no-clobber.
