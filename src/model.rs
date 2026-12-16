use anyhow::{Result, ensure};
use clap::ValueEnum;
use czkawka_core::common::model::HashType;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

/// The same catalog drives CLI parsing, the keyboard selector and the palette.
/// Full and sampled duplicate searches are distinct because their evidence and
/// consent requirements must never be inferred from mutable setup controls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    #[default]
    Hash,
    Sampled,
    Name,
    Size,
    EmptyFiles,
    EmptyFolders,
    BigFiles,
    Temporary,
    InvalidSymlinks,
    BrokenFiles,
    BadNames,
    BadExtensions,
    SimilarImages,
    SimilarVideos,
    SameMusic,
    ExifRemoval,
    VideoOptimizer,
}

impl Tool {
    pub fn all() -> &'static [Self] {
        Self::value_variants()
    }

    pub fn id(self) -> String {
        self.to_possible_value().unwrap().get_name().to_owned()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hash => "Hash",
            Self::Sampled => "SAMPLED",
            Self::Name => "Name match",
            Self::Size => "Size only",
            Self::EmptyFiles => "Empty files",
            Self::EmptyFolders => "Empty folders",
            Self::BigFiles => "Big files",
            Self::Temporary => "Temporary",
            Self::InvalidSymlinks => "Invalid symlinks",
            Self::BrokenFiles => "Broken files",
            Self::BadNames => "Bad names",
            Self::BadExtensions => "Bad extensions",
            Self::SimilarImages => "Similar images",
            Self::SimilarVideos => "Similar videos",
            Self::SameMusic => "Same music",
            Self::ExifRemoval => "EXIF removal",
            Self::VideoOptimizer => "Video optimizer",
        }
    }

    pub fn grouped(self) -> bool {
        self.media() || matches!(self, Self::Hash | Self::Sampled | Self::Name | Self::Size)
    }

    pub fn media(self) -> bool {
        matches!(
            self,
            Self::SimilarImages | Self::SimilarVideos | Self::SameMusic
        )
    }

    pub fn metadata_match(self) -> bool {
        matches!(self, Self::Name | Self::Size)
    }

    pub fn extensions(self) -> bool {
        !matches!(self, Self::EmptyFolders | Self::Temporary)
    }

    pub fn operations(self) -> &'static [Operation] {
        use Operation::*;
        match self {
            Self::Hash | Self::Sampled => &[Trash, Transfer, Hardlink, Symlink, Delete],
            Self::Name | Self::Size | Self::EmptyFiles | Self::BigFiles | Self::Temporary => {
                &[Trash, Transfer, Delete]
            }
            Self::EmptyFolders | Self::InvalidSymlinks => &[Trash, Delete],
            Self::BrokenFiles | Self::SimilarImages | Self::SimilarVideos | Self::SameMusic => {
                &[Trash, Transfer, Delete]
            }
            Self::ExifRemoval => &[CleanExif, Trash, Transfer, Delete],
            Self::VideoOptimizer => &[Optimize, Trash, Transfer, Delete],
            Self::BadNames | Self::BadExtensions => &[Rename, Trash, Transfer, Delete],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Trash,
    Transfer,
    Hardlink,
    Symlink,
    Delete,
    Rename,
    CleanExif,
    Optimize,
}

impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trash => "Trash",
            Self::Transfer => "Move / copy…",
            Self::Hardlink => "Replace with hardlinks",
            Self::Symlink => "Replace with symlinks",
            Self::Delete => "PERMANENT DELETE",
            Self::Rename => "Apply suggested names",
            Self::CleanExif => "Remove reviewed EXIF tags",
            Self::Optimize => "Optimize selected videos",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Algorithm {
    #[default]
    Blake3,
    Xxh3,
    Crc32,
}
impl From<Algorithm> for HashType {
    fn from(a: Algorithm) -> Self {
        match a {
            Algorithm::Blake3 => Self::Blake3,
            Algorithm::Xxh3 => Self::Xxh3,
            Algorithm::Crc32 => Self::Crc32,
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Sampling {
    pub blocks: u32,
    pub block_bytes: u32,
}
impl Default for Sampling {
    fn default() -> Self {
        Self {
            blocks: 16,
            block_bytes: 1024 * 1024,
        }
    }
}
impl Sampling {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=4096).contains(&self.blocks),
            "Sample count N must be 1..=4096"
        );
        ensure!(
            (1..=64 * 1024 * 1024).contains(&self.block_bytes),
            "Sample bytes M must be 1..=67108864"
        );
        Ok(())
    }
    pub fn budget(&self) -> u64 {
        (u64::from(self.blocks) + 2) * u64::from(self.block_bytes)
    }
    pub fn label(&self) -> String {
        format!(
            "SAMPLED · ({}+2) × {} B · BLAKE3",
            self.blocks, self.block_bytes
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub include: Vec<PathBuf>,
    pub reference: Vec<PathBuf>,
    pub exclude: Vec<PathBuf>,
    pub recursive: bool,
    pub one_fs: bool,
    pub min: u64,
    pub max: u64,
    pub algorithm: Algorithm,
    pub tool: Tool,
    pub filesystem: Filesystem,
    pub inspection: Inspection,
    pub image: ImageOptions,
    pub video: VideoOptions,
    pub music: MusicOptions,
    pub ignored_tags: Vec<String>,
    pub excluded_codecs: Vec<String>,
    pub optimize: OptimizeOptions,
    pub exif: ExifOptions,
    pub case_sensitive_names: bool,
    pub match_size_with_name: bool,
    pub sample: Sampling,
    pub extensions: Vec<String>,
    pub exclude_extensions: Vec<String>,
    pub exclude_patterns: Vec<String>,
    pub aliases: bool,
    pub cache: bool,
    pub prehash: bool,
    pub cache_min: u64,
    pub prehash_min: u64,
    pub preferred: Option<PathBuf>,
    pub custom: Criteria,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            include: vec![],
            reference: vec![],
            exclude: vec![],
            recursive: true,
            one_fs: false,
            min: 1,
            max: u64::MAX >> 1,
            algorithm: Algorithm::Blake3,
            tool: Tool::Hash,
            filesystem: Filesystem::default(),
            inspection: Inspection::default(),
            image: ImageOptions::default(),
            video: VideoOptions::default(),
            music: MusicOptions::default(),
            ignored_tags: vec![],
            excluded_codecs: ["hevc", "h265", "av1", "vp9"].map(String::from).into(),
            optimize: OptimizeOptions::default(),
            exif: ExifOptions::default(),
            case_sensitive_names: false,
            match_size_with_name: false,
            sample: Sampling::default(),
            extensions: vec![],
            exclude_extensions: vec![],
            exclude_patterns: vec![],
            aliases: false,
            cache: true,
            prehash: true,
            cache_min: 256 * 1024,
            prehash_min: 256 * 1024,
            preferred: None,
            custom: Criteria::default(),
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct OptimizeOptions {
    pub mode: usize,
    pub crop_auto: bool,
    pub preset: usize,
    pub codec: usize,
    pub encoder: usize,
    pub quality: u32,
    pub smaller: bool,
    pub resize: bool,
    pub width: u32,
    pub height: u32,
    pub denoise: bool,
    pub strength: u32,
    pub threshold: u32,
    pub coverage: u32,
    pub samples: u32,
    pub minimum: u32,
    pub replace: bool,
}
impl Default for OptimizeOptions {
    fn default() -> Self {
        Self {
            mode: 0,
            crop_auto: false,
            preset: 0,
            codec: 0,
            encoder: 0,
            quality: 23,
            smaller: true,
            resize: false,
            width: 1920,
            height: 1080,
            denoise: false,
            strength: 4,
            threshold: 20,
            coverage: 90,
            samples: 60,
            minimum: 20,
            replace: false,
        }
    }
}
impl OptimizeOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.mode < 3, "Invalid Mode");
        ensure!(self.codec < 4, "Invalid Output codec");
        ensure!(self.encoder < 6, "Invalid Encoder");
        ensure!(self.preset < Self::PRESETS.len(), "Invalid video preset");
        ensure!((0..=63).contains(&self.quality), "Quality must be 0..=63");
        ensure!(
            (2..=16384).contains(&self.width),
            "Max width must be 2..=16384"
        );
        ensure!(
            (2..=16384).contains(&self.height),
            "Max height must be 2..=16384"
        );
        ensure!(
            (1..=10).contains(&self.strength),
            "Denoise strength must be 1..=10"
        );
        ensure!(
            (0..=128).contains(&self.threshold),
            "Crop threshold must be 0..=128"
        );
        ensure!(
            (50..=100).contains(&self.coverage),
            "Border coverage % must be 50..=100"
        );
        ensure!(
            (5..=1000).contains(&self.samples),
            "Crop samples must be 5..=1000"
        );
        ensure!(
            (1..=1000).contains(&self.minimum),
            "Minimum crop (px) must be 1..=1000"
        );
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ExifOptions {
    pub replace: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ImageOptions {
    pub algorithm: usize,
    pub filter: usize,
    pub size: usize,
    pub difference: u32,
    pub geometry: usize,
    pub exclude_size: bool,
    pub exclude_resolution: bool,
}
impl Default for ImageOptions {
    fn default() -> Self {
        Self {
            algorithm: 0,
            filter: 0,
            size: 0,
            difference: 5,
            geometry: 0,
            exclude_size: false,
            exclude_resolution: false,
        }
    }
}
impl ImageOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(self.algorithm < 6, "Invalid Image hash");
        ensure!(self.filter < 5, "Invalid Resize filter");
        ensure!(self.size < 4, "Invalid Hash size");
        ensure!(
            (0..=40).contains(&self.difference),
            "Maximum distance must be 0..=40"
        );
        ensure!(self.geometry < 3, "Invalid Geometry");
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct VideoOptions {
    pub audio: bool,
    pub tolerance: u32,
    pub skip: u32,
    pub seconds: u32,
    pub windows: u32,
    pub crop: bool,
    pub duration_pct: u32,
    pub window_pct: u32,
    pub subclip_pct: u32,
    pub exclude_size: bool,
    pub exclude_resolution: bool,
    pub coverage: u32,
    pub ratio: u32,
    pub minimum: u32,
    pub difference: u32,
    pub tiles: u32,
    pub percent: u32,
}
impl Default for VideoOptions {
    fn default() -> Self {
        Self {
            audio: false,
            tolerance: 5,
            skip: 15,
            seconds: 10,
            windows: 5,
            crop: true,
            duration_pct: 20,
            window_pct: 60,
            subclip_pct: 50,
            exclude_size: false,
            exclude_resolution: false,
            coverage: 80,
            ratio: 10,
            minimum: 10,
            difference: 300,
            tiles: 4,
            percent: 10,
        }
    }
}
impl VideoOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (0..=20).contains(&self.tolerance),
            "Visual tolerance must be 0..=20"
        );
        ensure!(
            (0..=300).contains(&self.skip),
            "Skip opening (s) must be 0..=300"
        );
        ensure!(
            (2..=60).contains(&self.seconds),
            "Window seconds must be 2..=60"
        );
        ensure!(
            (1..=20).contains(&self.windows),
            "Window count must be 1..=20"
        );
        ensure!(
            (0..=100).contains(&self.duration_pct),
            "Duration tolerance % must be 0..=100"
        );
        ensure!(
            (0..=100).contains(&self.window_pct),
            "Matching windows % must be 0..=100"
        );
        ensure!(
            (0..=100).contains(&self.subclip_pct),
            "Subclip coverage % must be 0..=100"
        );
        ensure!(
            (0..=100).contains(&self.coverage),
            "Audio coverage % must be 0..=100"
        );
        ensure!(
            (0..=100).contains(&self.ratio),
            "Audio length ratio % must be 0..=100"
        );
        ensure!(
            (1..=86400).contains(&self.minimum),
            "Minimum audio (s) must be 1..=86400"
        );
        ensure!(
            (1..=100000).contains(&self.difference),
            "Audio score × 100 must be 1..=100000"
        );
        ensure!(
            (1..=4).contains(&self.tiles),
            "Contact sheet frames must be 1..=4"
        );
        ensure!(
            (0..=100).contains(&self.percent),
            "Single-frame offset % must be 0..=100"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct MusicOptions {
    pub audio: bool,
    pub title: bool,
    pub artist: bool,
    pub year: bool,
    pub length: bool,
    pub genre: bool,
    pub bitrate: bool,
    pub approximate: bool,
    pub similar_titles: bool,
    pub segment: u32,
    pub difference: u32,
}
impl Default for MusicOptions {
    fn default() -> Self {
        Self {
            audio: false,
            title: true,
            artist: true,
            year: false,
            length: false,
            genre: false,
            bitrate: false,
            approximate: false,
            similar_titles: false,
            segment: 1000,
            difference: 300,
        }
    }
}
impl MusicOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (0..=8640000).contains(&self.segment),
            "Min segment × 100 must be 0..=8640000"
        );
        ensure!(
            (1..=100000).contains(&self.difference),
            "Max score × 100 must be 1..=100000"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Inspection {
    pub pdf: bool,
    pub audio: bool,
    pub image: bool,
    pub archive: bool,
    pub video_probe: bool,
    pub video_decode: bool,
    pub font: bool,
    pub markup: bool,
    pub no_extension: bool,
    pub lower_extension: bool,
    pub emoji: bool,
    pub trim: bool,
    pub ascii: bool,
    pub restrict: bool,
    pub allowed: String,
    pub repeated: bool,
}

impl Default for Inspection {
    fn default() -> Self {
        Self {
            pdf: true,
            audio: true,
            image: true,
            archive: true,
            video_probe: false,
            video_decode: false,
            font: true,
            markup: true,
            no_extension: false,
            lower_extension: true,
            emoji: true,
            trim: true,
            ascii: true,
            restrict: true,
            allowed: "_- .".into(),
            repeated: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Filesystem {
    pub limit: usize,
    pub smallest: bool,
    pub suffixes: Vec<String>,
    pub nulls: bool,
    pub non_graphic: bool,
}

impl Default for Filesystem {
    fn default() -> Self {
        Self {
            limit: 50,
            smallest: false,
            suffixes: czkawka_core::tools::temporary::TemporaryParameters::default().extensions,
            nulls: false,
            non_graphic: false,
        }
    }
}

impl Filesystem {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.limit > 0 && self.limit <= i64::MAX as usize,
            "Expected a positive result limit"
        );
        ensure!(
            !self.suffixes.is_empty()
                && self
                    .suffixes
                    .iter()
                    .all(|s| !s.trim().is_empty() && *s == s.to_ascii_lowercase()),
            "Enter nonempty lowercase temporary suffixes"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Criteria {
    // Order: full path, name, directory, KB, date. See enabled flags.
    pub values: [String; 5],
    pub enabled: [bool; 5],
    pub regex: bool,
    pub sensitive: bool,
    pub remember: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub id: (u64, u64),
    pub size: u64,
    pub links: u64,
    pub mtime: (i64, i64),
    pub ctime: (i64, i64),
}
impl Stamp {
    pub fn read(path: &Path) -> Result<Self> {
        let m = fs::symlink_metadata(path)?;
        ensure!(m.is_file(), "Not a regular file");
        Ok(Self::from_meta(&m))
    }
    pub fn from_meta(m: &fs::Metadata) -> Self {
        Self {
            id: (m.dev(), m.ino()),
            size: m.len(),
            links: m.nlink(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub reference: bool,
}
#[derive(Debug, Clone)]
pub struct Group {
    /// A grouping key, not proof of content equality without the scan evidence.
    pub key: String,
    pub files: Vec<Member>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    Hash(Algorithm),
    Sampled(Sampling),
    Name {
        case_sensitive: bool,
        with_size: bool,
    },
    Size,
    EmptyFiles {
        nulls: bool,
        non_graphic: bool,
    },
    BigFiles {
        smallest: bool,
        limit: usize,
    },
    Temporary,
    EmptyFolders,
    InvalidSymlinks,
    BrokenFiles,
    BadNames,
    BadExtensions,
    Images(ImageOptions),
    Videos(VideoOptions),
    Music(MusicOptions),
    Exif(ExifOptions),
    Optimize(OptimizeOptions),
}

impl Default for Evidence {
    fn default() -> Self {
        Self::Hash(Algorithm::default())
    }
}

impl Profile {
    pub fn evidence(&self) -> Evidence {
        match self.tool {
            Tool::Hash => Evidence::Hash(self.algorithm),
            Tool::Sampled => Evidence::Sampled(self.sample),
            Tool::Name => Evidence::Name {
                case_sensitive: self.case_sensitive_names,
                with_size: self.match_size_with_name,
            },
            Tool::Size => Evidence::Size,
            Tool::EmptyFiles => Evidence::EmptyFiles {
                nulls: self.filesystem.nulls,
                non_graphic: self.filesystem.non_graphic,
            },
            Tool::BigFiles => Evidence::BigFiles {
                smallest: self.filesystem.smallest,
                limit: self.filesystem.limit,
            },
            Tool::EmptyFolders => Evidence::EmptyFolders,
            Tool::Temporary => Evidence::Temporary,
            Tool::InvalidSymlinks => Evidence::InvalidSymlinks,
            Tool::BadNames => Evidence::BadNames,
            Tool::BadExtensions => Evidence::BadExtensions,
            Tool::BrokenFiles => Evidence::BrokenFiles,
            Tool::SimilarImages => Evidence::Images(self.image),
            Tool::SimilarVideos => Evidence::Videos(self.video),
            Tool::SameMusic => Evidence::Music(self.music),
            Tool::ExifRemoval => Evidence::Exif(self.exif),
            Tool::VideoOptimizer => Evidence::Optimize(self.optimize),
        }
    }
}

impl Evidence {
    /// Some only for media transforms. Keep the publication policy in
    /// the frozen evidence, including when a later setup changes.
    pub fn replacement(self) -> Option<bool> {
        match self {
            Self::Exif(s) => Some(s.replace),
            Self::Optimize(s) => Some(s.replace),
            _ => None,
        }
    }

    pub fn tool(self) -> Tool {
        match self {
            Self::Hash(_) => Tool::Hash,
            Self::Sampled(_) => Tool::Sampled,
            Self::Name { .. } => Tool::Name,
            Self::Size => Tool::Size,
            Self::EmptyFiles { .. } => Tool::EmptyFiles,
            Self::BigFiles { .. } => Tool::BigFiles,
            Self::EmptyFolders => Tool::EmptyFolders,
            Self::Temporary => Tool::Temporary,
            Self::InvalidSymlinks => Tool::InvalidSymlinks,
            Self::BadNames => Tool::BadNames,
            Self::BadExtensions => Tool::BadExtensions,
            Self::BrokenFiles => Tool::BrokenFiles,
            Self::Images(_) => Tool::SimilarImages,
            Self::Videos(_) => Tool::SimilarVideos,
            Self::Music(_) => Tool::SameMusic,
            Self::Exif(_) => Tool::ExifRemoval,
            Self::Optimize(_) => Tool::VideoOptimizer,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Hash(algorithm) => format!("{algorithm:?}"),
            Self::Sampled(sample) => sample.label(),
            Self::Name {
                case_sensitive,
                with_size,
            } => format!(
                "Name{} · {} · UNVERIFIED",
                if with_size { " + size" } else { "" },
                if case_sensitive {
                    "case sensitive"
                } else {
                    "ignore case"
                }
            ),
            Self::Size => "Size only · UNVERIFIED".into(),
            Self::Images(_) | Self::Videos(_) | Self::Music(_) => {
                format!("{} · SIMILAR ≠ identical", self.tool().label())
            }
            Self::BigFiles { smallest, limit } => format!(
                "{limit} {} files",
                if smallest { "smallest" } else { "largest" }
            ),
            Self::EmptyFiles {
                non_graphic: true, ..
            } => "Empty + non-graphic bytes (may be text!)".into(),
            Self::EmptyFiles { nulls: true, .. } => "Empty + NUL-filled files".into(),
            _ => self.tool().label().into(),
        }
    }
}

/// Extra native evidence for entries that aren't ordinary regular files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    EmptyTree(Vec<(PathBuf, Stamp)>),
    InvalidLink(PathBuf),
    Rename(PathBuf),
    Exif {
        tags: Vec<(u16, String)>,
        replace: bool,
    },
    Video {
        options: OptimizeOptions,
        crop: Option<(u32, u32, u32, u32)>,
        dimensions: (u32, u32),
    },
}

#[derive(Debug, Clone, Default)]
pub struct Results {
    pub groups: Vec<Group>,
    pub references: Vec<PathBuf>,
    pub evidence: Evidence,
    pub findings: std::collections::HashMap<PathBuf, Finding>,
    pub details: std::collections::HashMap<PathBuf, String>,
    pub warnings: Vec<String>,
    pub timings: Vec<String>,
}

pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}
pub fn show(p: &Path) -> String {
    p.to_str()
        .map(clean)
        .unwrap_or_else(|| clean(&format!("{p:?}")))
}
pub fn bytes(n: u64) -> String {
    let mut x = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if x < 1024.0 {
            return format!("{x:.1} {unit}");
        }
        x /= 1024.0;
    }
    format!("{x:.1} PiB")
}
