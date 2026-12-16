---
id: kijanka.extended-media-validation
title: Extend verified EXIF output to additional still-image formats
status: done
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
Extend the reviewed EXIF action to a further Core image format: single-frame JPEG XL (.jxl).

## Acceptance Criteria
- [x] Requested via execute-slice: choose an additional format, use a generated still fixture through the real TUI and independently compare pixels and requested/retained metadata. Reject unsupported multi-image or undecodable input without replacing the original.

## Context
- Discovered from: kijanka.07-media-modification. Core 12.0.2 common/consts.rs includes AVIF, HEIC/HEIF and JXL in EXIF_FILES_EXTENSIONS. At 782321b the validator accepted only single JPEG, PNG, WebP and TIFF images. Discovery alone doesn't prove safe round trips on other formats.
- Optional extension, p2: phase 07 requires metadata controls, reviewed changes and verified output, not adding codecs that cannot currently be independently verified. An unsupported format is skipped, never published unchecked.

## Notes
- Activated by the user's execute-slice request. Chose JPEG XL because jxl-oxide 0.12.6 is already in the locked Core graph, can check animation and completion, and independent libjxl tools are installed. Added a direct dependency offline without changing resolved versions. AVIF and HEIC/HEIF remain outside this single-format change.
- Real route: target/debug/kijanka --scan --tool exif-removal → Core scan → marked-file review and Y → actions::modify::publish → clean_tags → inspect_image → jxl::pixels on the private input and edited output. The renderer streams full-precision samples, including alpha, into the digest and binds all non-EXIF boxes. Require one complete frame and bounded boxes: little_exif 0.6.23 clear_metadata advances by the raw box size and cannot safely rewrite zero-length boxes. Unchanged no-clobber and exchange policies from docs/adr/0002-media-publication.md.
- Verified tests/exif-jxl.sh against the compiled TUI in tmux, no doubles. Generated JPEG XL still: djxl 16-bit pixel output byte-identical for a new sibling (Make kept, Artist removed) and explicit replacement (both removed); ExifTool checked metadata. Corrupt codestream and two-frame animation reached validation and failed, preserving original bytes and inode without a sibling or leaked stage. tests/modify.sh, mise run check (72 passed, manual benchmark ignored), ShellCheck -x and git diff --check passed.

## Out of Scope
Weakening output checks or changing the default to replacement.
