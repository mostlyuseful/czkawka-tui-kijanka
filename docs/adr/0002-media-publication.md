# Verified media publication

Accepted · 2026-12-16

## Context

The [scan evidence decision](0001-tool-evidence.md) separates findings from
actions. Core 12.0.2 can rewrite a pathname directly, and its custom video
command can choose a program and output arguments. Neither permits Kijanka
to enforce a frozen destination, no-clobber publication and output checks.

## Decision

Use Core for discovery and EXIF editing. Apply the editor only to a private,
BLAKE3-verified copy. Parse video templates into typed options and run the
host's FFmpeg in a pinned private directory with fixed relative filenames.
Never dispatch command text. Check the transformed content and recheck
source, directory, reference protections and staged identity before publishing.
Use NOREPLACE for new outputs, EXCHANGE for reviewed replacement. After an
exchange suppress automatic cleanup until both identities are verified.
If uncertain, leave the displaced file and report the recovery path.

## Alternatives and consequences

Direct writes or unrestricted commands would bypass review. Keeping every
original forever would change the selected operation. Staging instead needs
additional local space and I/O. Validation deliberately refuses unverifiable
formats, stream loss and shared-inode replacement. Success is per file, not
an atomic batch, a visual quality guarantee or protection against all concurrent
writers. New output paths require a rescan.
