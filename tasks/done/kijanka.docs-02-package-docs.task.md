---
id: kijanka.docs-02-package-docs
title: Ship working documentation and rebuildable source packages
status: done
priority: p1
domain: packaging
slice: docs-02-package-docs
depends_on:
- kijanka.docs-01-first-scan
tags:
- diataxis
- packaging
context_files:
- README.md
- scripts/package.sh
- packaging/Dockerfile
- packaging/arch/PKGBUILD
- packaging/debian/build.sh
- tests/packages.sh
---

# Ship working documentation and rebuildable source packages

## Goal
Operators can follow installed links offline and maintainers can reproduce the documented package workflow.

## Acceptance Criteria
- [x] Requested: Ship the README with its local links, anchors, banner and supporting documents reachable in both installed layouts. Include later documentation additions without hand-maintaining a page list.
- [x] Requested: Include the documented verification and build inputs in the source archive, including tests and the release workflow, without copying private files. Resolve the standalone PKGBUILD dependency on generated THIRD-PARTY.txt with a tested preparation path; preserve notices and locked builds.
- [x] Necessary: After checking available space, build both packages with mise run package. Extend and run bash tests/packages.sh to inspect extracted trees, local targets, source inputs and checksums. Exercise the documented standalone Arch path in isolation and verify installed --version and --help.

## Context
- Source: repository Diátaxis audit and subsequent user interview. Required roadmap slice 2 of 12; first-user journey first, packaging separate, then safety before operational guides, reference, remaining explanations and contributor documentation.
- Targets: packaging/Dockerfile, packaging/arch/PKGBUILD, packaging/debian/build.sh, scripts/package.sh and tests/packages.sh.
- The inspected 0.1.0 packages lacked docs/; the archive omitted tests/ and .github/. The checkout lacked THIRD-PARTY.txt. Packaging files were uncommitted at audit time; verify they are available before starting. This task can proceed alongside safety writing.

## Out of Scope
Application behavior, new distribution channels, changing license terms or publishing releases. No deployment, tag creation or push.

## Notes
- Verified: Preserved prior outputs in .tmp/pre-docs.DMpKdhUe. First Docker run timed out during redundant Arch recompilation; switched Docker to makepkg --repackage after native build. mise run package and tests/packages.sh passed (.tmp/docs-package.Kpr5sE). Separate isolated Arch build with normal makepkg, check(), install, version/help and removal passed (.tmp/standalone.8lbSXw). Final navigation recheck under 12.
- Use existing package scripts and disposable containers; do not install on the host or prune shared Docker state.
- Verify against the current checkout, not historical claims alone. Record checks, failures and unverified claims here. Task creation authorizes no implementation.
