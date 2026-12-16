---
id: kijanka.docs-09-controls
title: Index keyboard controls and tool capabilities
status: done
priority: p2
domain: documentation
slice: docs-09-controls
depends_on:
- kijanka.docs-08-cli-config
tags:
- diataxis
- reference
context_files:
- README.md
- src/config.rs
- src/model.rs
- src/app.rs
- src/app/input.rs
- src/ui.rs
---

# Index keyboard controls and tool capabilities

## Goal
Users can look up exact panel keys and supported operations for each mode.

## Acceptance Criteria
- [x] Requested: List workspace and panel defaults, palette commands, remappable names, fixed keys, navigation, cancellation and risk confirmations by context.
- [x] Requested: Map all 17 CLI modes to the 14 categories, settings, evidence, reference behavior, actions, prerequisites, preview limits and verification restrictions. Link configuration and compatibility tables.
- [x] Necessary: Compare with COMMANDS, PANEL_KEYS, Tool::operations, App::options, the CLI and representative 80×24 help screens. Check unsupported operations are not advertised.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 9 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/reference/keyboard-shortcuts.md and docs/reference/tools.md.
- A single shortcut or operation can mean different things in different panels or modes.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Verified: Compared 36 binding names and all 17 CLI IDs; checked Tool::operations and App::options. Actual 80×24 tmux help from workspace and setup displayed Commands, s/x/c/r and navigation.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
