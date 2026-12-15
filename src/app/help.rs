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
