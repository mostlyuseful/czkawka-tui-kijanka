# Restrict host video inputs at process launch

Accepted · 2026-12-16

## Context

[Media publication](0002-media-publication.md) and preview construct local commands, but Core 12.0.2 and similario_core 0.2.1 launch `ffprobe` and `ffmpeg` by name. A local file with a video extension can be a playlist or concat script. Checking only the extension or only the first probe leaves subsequent opens unrestricted.

## Decision

Share a file-only protocol and direct video demuxer list in `src/video_policy.rs`. At single-threaded startup give Core a private, sole PATH containing links to the resolved Kijanka executable under both tool names. The helper accepts version checks or the audited metadata, frame extraction and broken-file command shapes, removes `FFREPORT` and execs the trusted host tool with restrictions before the input. The inspection worker sets up its own directory. Preview and publication call the same restricted command builder directly, retaining their pinned inputs and private stages. Only terminal helpers `tmux` and `tput` are also exposed by name.

## Alternatives and consequences

Prepending shims to the original PATH could silently fall back to unrestricted tools. A Core fork or a separate scan process would change the integration contract. Instead this depends on Linux `/proc`, private temporary storage, a trusted installation and absolute host PATH entries. Review program lookups and command shapes when updating dependencies. Unsupported invocations fail rather than retry. Input restrictions do not isolate decoders or restrict all local filesystem access.
