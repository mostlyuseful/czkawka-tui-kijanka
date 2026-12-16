---
id: kijanka.docs-05-remote
title: Manage profiles and operate Kijanka over SSH
status: done
priority: p2
domain: documentation
slice: docs-05-remote
depends_on:
- kijanka.docs-03-safety
tags:
- diataxis
- how-to
context_files:
- README.md
- src/config.rs
- src/main.rs
- tests/profile-writes.sh
- tests/ssh.sh
- docs/compatibility.md
---

# Manage profiles and operate Kijanka over SSH

## Goal
Operators can reuse scan settings on a host and reconnect to a persistent terminal session.

## Acceptance Criteria
- [x] Requested: Show creating, loading, renaming and deleting a profile, checking effective roots, retaining CLI overrides deliberately and handling a failed background save.
- [x] Requested: Show SSH PTY launch, host-side tmux persistence, preview fallback and avoiding unwanted preview reads. Link the compatibility evidence and distinguish reconnecting from restoring a result set.
- [x] Necessary: Check with isolated configuration and the flows in tests/profile-writes.sh and tests/ssh.sh. Verify examples use the remote host's paths and existing profile names.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 5 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/how-to/manage-profiles.md and docs/how-to/use-over-ssh.md.
- Saved filters and roots can carry over, and text previews can still read files.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Reviewed against sources and ran real TUI fixtures in tests/: profile-writes.sh and mise run test-ssh: save conflict, quit, profiles, resize, hangup. All passed; 59 local links checked.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
