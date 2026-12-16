use super::*;
impl App {
    pub fn setting_help(&self) -> (&'static str, String) {
        let pos = self.pos();
        let count = self.roots().count();
        if pos < 3 + count {
            let r = if pos < 3 { pos } else { self.root().unwrap().0 };
            return (
                ROLES[r],
                format!(
                    "{} Enter edits the path; {} browses.",
                    [
                        "Search this directory.",
                        if self.config.current.tool.grouped() {
                            "Protect originals. Only show copies matching a reference file."
                        } else {
                            "Exclude and protect this entire subtree."
                        },
                        "Skip this entire subtree, even inside a reference directory.",
                    ][r],
                    self.config.settings.key("setup_browse")
                ),
            );
        }
        let i = self.options()[pos - 3 - count];
        if i == 9 && self.config.current.tool.media() {
            return ("Core media cache","Reuse media fingerprints or tags in Kijanka's cache. Disable to compute fresh matches.".into());
        }
        let texts = [
            "Search subdirectories too. Default: On.",
            "Skip other filesystems such as mounted archives. Default: Off.",
            "Skip smaller files. Default: 1 byte. Example: 10K = 10240 bytes.",
            "Skip larger files. Example: 1.5G = 1536 MiB.",
            "Full content digest. Default: BLAKE3. Sampling always uses BLAKE3.",
            "Only include listed types, e.g. jpg,png. Empty allows all.",
            "Skip listed types, e.g. tmp,log. Default: none.",
            "Skip matching paths. Example: */build/*",
            "",
            "Reuse unchanged hashes across scans. Default: On.",
            "Cache preliminary hashes for full scans. Default: On.",
            "Cache hashes for files at least this large. Default: 256K.",
            "Cache preliminary hashes for files at least this large. Default: 256K.",
            "Prefer keeping files here with the preferred directory selection rule.",
            "Rehash retained originals for every operation. Requires full scans. Default: Off.",
            "Compare sampled blocks only. Differences elsewhere can be missed. Default: Off.",
            "Random interior blocks plus both ends. Default: 16.",
            "Bytes per sample, from 1B to 64M. Default: 1M.",
            "Choose terminal graphics. Default: auto. Use text to disable graphics.",
            "Find matches without modifying files.",
            "Number of nonempty files to return. Default: 50.",
            "Select the smallest nonempty files instead of the largest.",
            "Comma-separated suffixes, matched literally at the end of the name. ASCII case is ignored. Example: .tmp,~,thumbs.db",
            "Include nonempty files made entirely of NUL bytes. These are not zero-byte files.",
            "Include nonempty files without printable ASCII other than spaces. Warning: this can include real non-ASCII text!",
            "Match the full filename including extension. Default: ignore case. Name matches do not establish equal content.",
            "Group by both filename and byte length. Default: name alone. All members must pass full BLAKE3 verification before cleanup.",
            "Read PDF structure, skipping encrypted documents.",
            "Check supported media with Core's audio reader.",
            "Decode images and report format or decoder failures.",
            "Check supported archive formats. Large archives can reach the worker limit.",
            "Check TrueType, OpenType and font collections.",
            "Parse JSON, XML, SVG, TOML and YAML files.",
            "Fast video check. Requires ffprobe and ffmpeg on the host.",
            "Slow full video check with FFmpeg. Each batch is limited to 120 seconds.",
            "Include files without a suffix in format detection.",
            "Suggest lowercase file extensions.",
            "Remove emoji from the base name.",
            "Remove leading and trailing spaces.",
            "Remove non-ASCII and non-printing characters. Review international names carefully.",
            "Keep letters, digits and only the extra characters specified below.",
            "Enter allowed extra characters literally, including spaces, not a comma-separated list.",
            "Collapse runs of the same punctuation or space.",
            "Perceptual hash algorithm; not a file digest.",
            "Filter for downscaling before hashing.",
            "Hash width and height in bits. Larger sizes cost more.",
            "Maximum Hamming distance (0 to 40). Zero is not proof of equal bytes.",
            "Consider mirrored, flipped and optionally rotated versions.",
            "Keep one representative per byte length within each match group.",
            "Keep one image per resolution within each match group.",
            "Use audio fingerprints instead of visual windows. Requires a decodable audio track.",
            "0 to 20. Higher accepts more visual differences.",
            "0 to 300 seconds to skip at the start.",
            "Each comparison window covers 2 to 60 seconds.",
            "Compare 1 to 20 portions per video.",
            "Ignore borders during visual comparison.",
            "Allowed duration difference for full video matches.",
            "Minimum percentage of matching visual windows.",
            "Minimum match fraction for shorter clips.",
            "Ignore videos of the same byte length within a group.",
            "Ignore videos of the same dimensions within a group.",
            "Matched segments must cover this percentage of the shorter track.",
            "Minimum shorter/longer duration ratio as a percentage.",
            "Ignore tracks shorter than this many seconds.",
            "Maximum fingerprint difference in hundredths. 300 means 3.00.",
            "Decode 2–4 evenly spaced frames on demand, or 1 for a single frame.",
            "Percentage of the video to seek to for single-frame previews.",
            "Compare audio fingerprints instead of metadata tags.",
            "Require equal nonempty title tags in tag mode.",
            "Require equal nonempty artist tags in tag mode.",
            "Require equal recording year tags.",
            "Require equal duration in whole seconds.",
            "Require equal genre tags.",
            "Require equal nonzero audio bitrates.",
            "Simplify track titles and artists for comparison.",
            "Only compare fingerprints when titles are similar and present.",
            "Content: matching segment must exceed this duration in hundredths of seconds.",
            "Content: maximum segment difference in hundredths. Smaller is stricter.",
            "Transcode the full frame, or detect borders to crop before encoding.",
            "Choose a codec supported by the host FFmpeg.",
            "Hardware requires matching drivers and codec support. No silent fallback.",
            "CRF or device quality. H264 and H265: 0–51. Smaller software CRF preserves more detail.",
            "Skip publication if output isn't smaller. Recommended.",
            "Downscale within the maximum width and height while preserving aspect ratio.",
            "Width limit in pixels. No upscaling.",
            "Height limit in pixels. No upscaling.",
            "Reduce video noise. May also remove detail.",
            "1–10. Larger values apply stronger smoothing.",
            "0–128. Maximum black level or static-content difference.",
            "50–100. Percentage of each line that must qualify.",
            "Maximum frames to inspect for borders; more samples cost more time.",
            "Minimum border size for a crop suggestion.",
            "Off writes a new MP4. On replaces only single-link MP4 originals after verifying the output.",
            "Off writes a sibling file. On replaces the original only after checking pixels and metadata.",
            "Comma-separated, case-sensitive EXIF names to keep (e.g. Orientation,Make). All other eligible tags are proposed for removal.",
            "Skip source codecs in transcode mode. Comma-separated ffprobe names, e.g. hevc,av1. Empty allows all.",
            "Use FFmpeg's default MP4 encoder and quality. Cropping still re-encodes and can lose detail.",
            "Enter edits a generated software template. Use -c:v, -crf, optional -preset and generated scale/HQDN3D filters. Fixed {PATH} input, audio copy, no output arguments or shell.",
        ];
        let title = match i {
            18 => "Preview",
            19 => "Start scan",
            _ => OPTIONS[i],
        };
        (
            title,
            if i == 8 {
                format!(
                    "Show all hardlink paths. They share storage and are not independent copies. Default: Off. Results shortcut: {}",
                    self.config.settings.key("aliases")
                )
            } else if matches!(i, 2 | 3 | 11 | 12 | 17) {
                format!(
                    "{}\nBinary units: B, K, M, G, T, P (K = KB = KiB).",
                    texts[i]
                )
            } else {
                texts[i].into()
            },
        )
    }
}
