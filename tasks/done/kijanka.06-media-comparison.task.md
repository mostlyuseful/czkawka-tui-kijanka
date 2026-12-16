---
id: kijanka.06-media-comparison
title: Media comparison
status: done
priority: p2
domain: media
slice: 06-media-comparison
depends_on:
- kijanka.05-file-inspection
tags: []
context_files:
- docs/spec.md
- README.md
---

# 6. Media comparison

## Goal
Support similarity-based review with Krokiet-compatible controls and evidence.

## Acceptance Criteria
- [x] Requested: Similar images: expose algorithm and similarity options, scores and side-by-side comparison.
- [x] Requested: Similar videos: expose upstream options, grouping and video contact sheets.
- [x] Requested: Same music: expose supported comparison methods and metadata, show the reason for matches.
- [x] Requested: Bound remote preview costs, cancel stale decoding, provide text-only fallbacks and explain missing local codecs/tools. Never treat similarity as a verified content hash.
  - Cancellation limit: video subprocesses are interruptible; an in-progress still-image decode can finish, but its stale result is discarded.
- [x] Necessary: verify the implemented behavior through the production entrypoint, not just isolated helpers.

## Context
- Source: user-approved implementation order following the gap review of 1850d76; docs/spec.md (Product and scope).
- Before this phase, src/preview.rs handled single still images. Use real Core tools, shared settings, caches and applicable reviewed operations.
- Required for Krokiet parity. Scheduled after the preceding phase by request; this task records scope, not authorization to execute it.

## Out of Scope
Other phases, platform ports, automatic cleanup and any changes to the canonical specification without user approval.

## Notes
- Production route: target/debug/kijanka → Scan::compare → pinned Core SimilarImages / SimilarVideos / SameMusic with validated, profile-specific settings and guarded Core cache paths → grouped review, metadata, keeper and media-only risk confirmation. Similarity never authorizes linking. Every operation requires a survivor and Y then U. Before each item, the worker checks the selected source and all retained members, not every other selected source. A later failure can leave earlier actions completed. Score labels describe the Core criterion, not invented pairwise distances. See README.md and docs/compatibility.md.
- Verified mise run check (68 regular tests, manual benchmark ignored), tests/media.sh (generated resized and different images, visual match and dissimilar video, music tags and content, real confirmed trash, protected reference), KIJANKA_MEDIA_SSH=1 bash tests/ssh.sh (real OpenSSH PTY: a block glyph at 80×24 and 128×35, two preview headings after resize; no per-pane pixel assertion), ShellCheck -x, git diff --check. Real FFmpeg/ffprobe test verifies grid and single-frame previews, text metadata, stale cancellation and cache identity. No mocked services. Native multi-image Kitty/Sixel/iTerm2 presentation not inferred from blocks.
- Required SSH regression: mise run test-ssh exposed a PTY abort (PID 1068375, vfs_coredump, SIGABRT; Ratatui Terminal::drop → eprintln → panic hook → eprintln on closed stderr). Guarded final show_cursor and fallible stderr avoid double panic. The suite passed after repair, including hangup, interruption and terminal restoration. Added early core-dump failure detection.
- The independent src/preview component was integrated from a detached checkout based on a367263 before full tests. Cache validation checks existing thumbnail entries because Core refreshes their mtimes even with generation disabled. No remote resources or dependency downloads.

- Sequence dependency: kijanka.05-file-inspection. Start when the preceding phase is complete and execution is requested.
- Verification: Exercise each production route on disposable similar and dissimilar media. Check grouping, settings, review, protected originals, cancellation, resizing, SSH graphics and text fallback.
