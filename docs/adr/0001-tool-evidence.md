# Tool dispatch and scan evidence

Accepted · 2026-12-15

## Context

Kijanka runs in one foreground terminal. Core 12.0.2 (Krokiet reference
`f9be31f586f9473a91b9fe3785b7ba76ddaecf44`, see [compatibility](../compatibility.md))
offers distinct finders. Duplicate modes differ in their verification
and cache rules. A displayed grouping key is not proof of identity.

## Decision

Use an exhaustive Rust tool catalog shared by the CLI, profiles and workspace.
Treat full and sampled searches as separate entries of the duplicate tool.
Adapters configure fresh Core finders with deletion disabled. They share the
background search, stop signal, progress observer and diagnostics. Tool-specific
options live in the profile; directory roles and user preferences are shared.
Return immutable, typed evidence alongside native members and group keys.
Use operation capabilities for both UI and plan validation. Plans own their
evidence; they never read verification policy from the next editable setup.
A tool switch invalidates the current table and pending view jobs, and refuses
to discard marks.

Each adapter explicitly chooses which caches it can use. Full hashing,
sampling and media comparison share one profile preference, enabled by
default. Prehash caching has an additional switch. Sample digests never enter
Core's hash cache. Similar Videos and Video Optimizer still require safe
thumbnail storage even when result caching is disabled.

## Alternative and consequences

Separate workspaces per finder would duplicate terminal, selection and safety
logic and leave several stale filesystem snapshots live. The workspace displays
one active snapshot and requires a rescan after switching. Dropping pending
receivers prevents stale updates, but filter and selection workers can retain
an earlier snapshot until they finish.
New tools must specify selection semantics, controls, evidence, and applicable
actions before being exposed. Unsupported actions fail closed.
