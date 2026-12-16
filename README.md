# Kijanka

<img src="docs/kijanka.png" width="816" alt="Smiling ASCII tadpole beside the Kijanka — Czkawka TUI wordmark">

A Linux terminal frontend for [Czkawka Core](https://github.com/qarmin/czkawka). Scan for duplicates, inspect files, compare media and review cleanup or conversion over an ordinary SSH session. Full-content hashing remains the default. See [the product specification](docs/spec.md).

**[Install or upgrade](docs/how-to/install.md)** · **[Try a first scan without deleting anything](docs/tutorials/first-duplicate-scan.md)**

Run Kijanka as the user who owns the files, on the host where they live. Start with `kijanka --tool hash`. Press **c** to check directories and filters, **s** to review the scan and **Enter** to start. Press **?** for shortcuts. A scan never starts cleanup.

Before confirming an operation, check **all marked paths**, including hidden ones. **Esc** backs out of review. A batch can succeed only in part. Read [what Kijanka checks](docs/explanation/safety-model.md) or [recover after an interruption](docs/how-to/recover-interrupted-operations.md).

## Work with your files

- [Choose keepers and clean duplicates](docs/how-to/clean-duplicates.md) or [review filesystem findings and correct names](docs/how-to/review-filesystem-findings.md).
- [Compare images, videos and music](docs/how-to/compare-media.md). Similar files can be unique.
- [Manage profiles](docs/how-to/manage-profiles.md), [use Kijanka over SSH](docs/how-to/use-over-ssh.md) or [troubleshoot a scan or preview](docs/how-to/troubleshoot.md).

### Media modification

[Remove EXIF tags or optimize video](docs/how-to/modify-media.md). Start with a separate output. Check the [format and verification limits](docs/reference/tools.md#media-modification) before considering replacement.

## Look up a setting or command

[CLI options](docs/reference/cli.md) · [Configuration and defaults](docs/reference/configuration.md) · [Keyboard shortcuts](docs/reference/keyboard-shortcuts.md) · [Tools and operations](docs/reference/tools.md) · [Terminal compatibility](docs/compatibility.md)

## Understand the results

- [What makes two files duplicates?](docs/explanation/duplicate-detection.md) Why sampled checks can miss differences even when repeated.
- [Why a warm scan isn't a safety check](docs/explanation/caching.md) What a cache hit saves and what cleanup verifies again.

## Develop and package Kijanka

[Build and run your first test](docs/tutorials/first-contribution.md) · [Verify changes and build release packages](docs/how-to/build-and-release.md) · [MIT license](LICENSE)

Design decisions: [Tool evidence](docs/adr/0001-tool-evidence.md) · [Media publication](docs/adr/0002-media-publication.md)
