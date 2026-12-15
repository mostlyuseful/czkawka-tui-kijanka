use anyhow::{Result, ensure};
use czkawka_core::common::model::HashType;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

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
    pub hash: String,
    pub files: Vec<Member>,
}
#[derive(Debug, Clone, Default)]
pub struct Results {
    pub groups: Vec<Group>,
    pub references: Vec<PathBuf>,
    pub algorithm: Algorithm,
    pub warnings: Vec<String>,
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
