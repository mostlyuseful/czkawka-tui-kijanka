---
id: kijanka.docs-01-first-scan
title: Install Kijanka and review a first duplicate group safely
status: done
priority: p1
domain: documentation
slice: docs-01-first-scan
depends_on: []
tags:
- diataxis
- tutorial
- how-to
context_files:
- README.md
- src/config.rs
- src/app/input.rs
- tests/terminal.sh
- tests/packages.sh
---

# Install Kijanka and review a first duplicate group safely

## Goal
Users can install or build Kijanka and see one predictable result without touching personal files.

## Acceptance Criteria
- [x] Requested: Separate Arch x86_64 and Debian 13 amd64 installation, checksum verification, optional FFmpeg, upgrade and removal from the tutorial. Provide a checkout fallback without implying a published release exists.
- [x] Requested: Use disposable roots, isolated XDG settings and two identical files plus a distinct control. Walk through full hashing, reviewing one matching group, cancelling a plan and quitting without executing it. Link both pages prominently; preserve all other README coverage until migrated.
- [x] Necessary: Follow the commands with the real TUI at 80×24 and verify the expected group and unchanged files. Check installer filenames and checksums against local package outputs when available.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 1 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: README.md (entry point), docs/how-to/install.md and docs/tutorials/first-duplicate-scan.md.
- README combines first use with destructive operations and inherits omitted profile roles. Coordinate packaged navigation with kijanka.docs-02-package-docs.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Real target/debug/kijanka at 80×24 in tmux, isolated XDG, three 6-byte files: one group, two copies, review two.txt, Esc then quit, all three SHA-256 checks passed. Local dist checksums passed; reviewed manifests and checked 20 relative links. No remote release assumed.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
