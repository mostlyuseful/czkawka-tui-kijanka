---
id: kijanka.extended-media-validation
title: Extend verified EXIF output to additional still-image formats
status: parked
priority: p2
domain: media
slice: 07-media-modification
depends_on: []
tags: []
context_files:
  - src/actions/modify.rs
  - docs/adr/0002-media-publication.md
---

# Additional still-image validation

## Goal
Consider independent pixel validation for more of Core's EXIF formats.

## Acceptance Criteria
- [ ] Proposed: choose a requested additional format, use a generated still fixture through the real TUI and independently compare pixels and requested/retained metadata. Reject unsupported multi-image or undecodable input without replacing the original.

## Context
- Discovered from: kijanka.07-media-modification. Core 12.0.2 common/consts.rs includes AVIF, HEIC/HEIF and JXL in EXIF_FILES_EXTENSIONS. The current image decoder and src/actions/modify.rs validate single JPEG, PNG, WebP and TIFF images. Discovery alone doesn't prove safe round trips on other formats.
- Optional extension, p2: phase 07 requires metadata controls, reviewed changes and verified output, not adding codecs that cannot currently be independently verified. An unsupported format is skipped, never published unchecked.

## Notes
- Parked until the user chooses to pursue further format support. No execution or dependency approval implied. No outstanding task dependencies.

## Out of Scope
Weakening output checks or changing the default to replacement.
