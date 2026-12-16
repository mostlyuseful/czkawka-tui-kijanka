---
id: kijanka.docs-08-cli-config
title: Document CLI arguments and configuration fields
status: done
priority: p2
domain: documentation
slice: docs-08-cli-config
depends_on:
- kijanka.docs-04-cleanup
- kijanka.docs-05-remote
- kijanka.docs-06-media
- kijanka.docs-07-troubleshoot
tags:
- diataxis
- reference
context_files:
- README.md
- src/config.rs
- src/model.rs
- src/app/input.rs
- src/app/tests.rs
---

# Document CLI arguments and configuration fields

## Goal
Users can look up accepted arguments, precedence, types, defaults and persistence precisely.

## Acceptance Criteria
- [x] Requested: Mirror CLI help, all tool IDs, positional and repeated roots, override precedence, conflicts, sample parameter requirements, exact byte units and launch errors.
- [x] Requested: Map global, last and named-profile TOML fields, nested tool options, custom expressions, binding constraints, migrations, XDG paths and recovery behavior. Distinguish transient overrides from saved settings.
- [x] Necessary: Compare the tables with target/debug/kijanka --help, Config::open and model defaults. Verify example TOML and invalid combinations through isolated configuration tests.
- [x] Necessary: Check relative links, images and anchors from the README and affected pages. Preserve existing guidance until its replacement is available.\n
## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 8 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: docs/reference/cli.md and docs/reference/configuration.md.
- The CLI, settings model and TUI each impose constraints not visible in the others.

## Out of Scope
Application and packaging changes, a documentation generator, rewriting the canonical specification or changing accepted design decisions. No deployment, tag creation or push.

## Notes
- Product validation follow-up: kijanka.sample-cli-validation (parked; current behavior documented).
- Verified: All flags and 17 IDs compared with --help; checked model fields and defaults. Five config tests passed. 80×24 isolated TOML launched photos with both expected paths. Strict/sampled and 65M rejected. Without include the TUI opened setup, not Next scan: --tool sampled --sample-blocks 1 showed 16, documented Config::open behavior.
- Follow the Diátaxis workflow: audit the affected surface, propose the small page increment and obtain explicit approval before editing. Keep each page focused on one reader need. Use existing Markdown conventions.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
