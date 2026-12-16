# What makes two files duplicates?

Two videos can share a filename, length and opening sequence but have different endings. The tool you choose determines which differences Kijanka can see.

## Evidence from the whole file

Full hashing is the default for a fresh setup. A different length rules out equality; a preliminary hash can rule out more pairs cheaply. A full digest represents all the bytes, not just a header. A matching digest is strong evidence with a cryptographic hash, but a scan is a snapshot, not permission to change a file. [Caching](caching.md) can also make that snapshot stale. Cleanup requires fresh checks, including BLAKE3 agreement for CRC32 or XXH3 matches.

Name and size searches go in the opposite direction: they answer a question about metadata alone. They can group completely different files. Even a name **and** size match remains unverified. That's why a plan needs a survivor and why, after confirmation, the worker checks the whole group with BLAKE3 before its first change. One mismatch blocks that group. A preview may still read content during review.

## Why repeatable sampling has blind spots

For equal-sized candidates, sampled mode hashes the first and last blocks and one block in each of N equal interior regions, in file order. A BLAKE3 stream seeded by file size and a fixed constant picks the positions. Equal lengths and settings produce the same offsets regardless of filename. Independent random choices per file would compare different bytes even for identical copies.

With 16 interior blocks of 1 MiB, the budget is (16 + 2) × 1 MiB = **18 MiB per file**. A six-byte file is read once in full, as is any file up to the budget. A 1 GiB file leaves 1,006 MiB unchecked. Those figures describe computing the fingerprint, not previews, cache hits or transfers.

A change in a gap doesn't change the digest. Neither rescanning with identical parameters nor fresh, uncached action verification moves those gaps. The **R** warning still applies to small files because the plan uses sampled mode. When missing a difference matters, choose a new [full-hash scan](../how-to/clean-duplicates.md), not more repeats.

## Similarity and transfer integrity

[Media comparison](../how-to/compare-media.md) can deliberately group different encodings, images or performances. Unlike a candidate duplicate check, it doesn't require equal bytes before cleanup. The survivor and explicit **U** confirmation matter because a marked member can be unique.

Verifying a complete transfer answers “did the destination receive the selected source's bytes?” It cannot establish that the keeper contains the same bytes. This distinction applies even when copying a probable duplicate succeeds perfectly.

[Sampling parameters](../reference/cli.md) · [Safety model](safety-model.md) · [Home](../../README.md)
