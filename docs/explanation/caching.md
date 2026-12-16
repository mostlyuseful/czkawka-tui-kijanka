# Why a warm scan isn't a safety check

Kijanka can reuse previous work when a file looks unchanged. That saves reads on a large collection, especially over slow storage. The trade-off is that filesystem metadata is only an indication of what happened between scans.

## One preference, different records

*Use hash cache* and *Core media cache* expose the same profile preference. Switching tools doesn't reset it. Full hashes, preliminary hashes, sampled digests and media results aren't interchangeable. The [configuration reference](../reference/configuration.md) lists the cache directory, thresholds and separate prehash switch. A minimum for storing fingerprints isn't a minimum for finding files.

Core's full-hash cache uses whole-second timestamps. An edit that leaves the same size within that interval can evade a timestamp comparison. Kijanka therefore freshly verifies each involved inode at least once per full-hash group during cleanup. Unchanged checked stamps can be reused within the batch; strict verification trades extra reads for repeating the check for every item, including retained files.

`sample-v1.blake3` is separate from Core caches: each record contains a 32-byte validity key and a 32-byte BLAKE3 digest. The key covers native path, identity, size, link count, nanosecond mtime/ctime, algorithm, seed, version, N and M. No sample bytes are stored. The cache rolls over at one million entries and includes a 32-byte checksum.

Changing the sampling parameters invalidates a hit. It doesn't make a new fingerprint conclusive: even on a miss, the worker only sees [the chosen blocks](duplicate-detection.md). Action checks bypass that cache for selected and retained files.

## Why storage may still be needed

Turning off result caching and rescanning recomputes matches. It doesn't disable previews or remove Core's need for safe thumbnail storage in Similar Videos and Video Optimizer. A cache directory error can therefore persist with caching off. Media matches remain suggestions; checking identities before an action doesn't prove similarity or equality.

[Diagnose cache errors](../how-to/troubleshoot.md) · [Cleanup safeguards](safety-model.md) · [Home](../../README.md)
