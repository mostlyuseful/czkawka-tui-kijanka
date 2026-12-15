//! Core chooses candidates. Recheck their native types and attach evidence
//! that is independent of the displayed reason and of duplicate-group rules.
use super::*;
use crate::model::Finding;
use czkawka_core::{
    common::traits::ResultEntry,
    tools::{
        big_file::{BigFile, BigFileParameters, SearchMode},
        empty_files::{EmptyFiles, EmptyFilesParameters},
        empty_folder::EmptyFolder,
        invalid_symlinks::InvalidSymlinks,
        temporary::{Temporary, TemporaryParameters},
    },
};
use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};

/// Inspect every directory, including children collapsed by Core. A mount,
/// symlink, unreadable entry or non-directory invalidates the entire tree.
/// The manifest is parent-first, deterministic, and includes the root.
pub(crate) fn empty_tree(path: &Path, stop: &AtomicBool) -> Result<Vec<(PathBuf, Stamp)>> {
    let root = fs::File::from(openat2(
        CWD,
        path,
        OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?);
    let mut pending = vec![path.to_owned()];
    let mut tree = Vec::new();
    use std::os::fd::AsRawFd;
    while let Some(dir) = pending.pop() {
        ensure!(!stop.load(Ordering::Relaxed), "cancelled");
        let relative = dir.strip_prefix(path)?;
        let fd = fs::File::from(openat2(
            &root,
            if relative.as_os_str().is_empty() {
                Path::new(".")
            } else {
                relative
            },
            OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV | ResolveFlags::BENEATH,
        )?);
        let before = Stamp::from_meta(&fd.metadata()?);
        let start = pending.len();
        for entry in fs::read_dir(format!("/proc/self/fd/{}", fd.as_raw_fd()))? {
            ensure!(!stop.load(Ordering::Relaxed), "cancelled");
            let entry = entry?;
            ensure!(entry.file_type()?.is_dir(), "folder no longer empty");
            pending.push(dir.join(entry.file_name()));
        }
        pending[start..].sort_unstable();
        ensure!(
            Stamp::from_meta(&fd.metadata()?) == before,
            "folder changed during inspection"
        );
        tree.push((dir, before));
    }
    Ok(tree)
}

pub(crate) fn invalid_link(path: &Path) -> Result<(PathBuf, &'static str)> {
    let target = fs::read_link(path)?;
    let reason = match fs::metadata(path) {
        Ok(_) => bail!("link resolves now"),
        Err(e) if e.kind() == io::ErrorKind::NotFound => "missing target",
        Err(e) if e.kind() == io::ErrorKind::NotADirectory => "not a directory",
        Err(e) if e.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()) => {
            "loop or too many links"
        }
        Err(e) => return Err(e).context("cannot verify link destination"),
    };
    Ok((target, reason))
}

impl Scan<'_> {
    pub(super) fn filesystem(&self, out: &mut Results) -> Result<()> {
        let options = &self.profile.filesystem;
        match self.profile.tool {
            Tool::EmptyFiles => {
                let core = self.find(
                    EmptyFiles::new(EmptyFilesParameters {
                        search_zero_byte_content_files: options.nulls,
                        search_non_printable_content_files: options.non_graphic,
                    }),
                    out,
                )?;
                for e in core.get_empty_files() {
                    let why = if e.size == 0 {
                        "zero bytes"
                    } else if options.non_graphic {
                        "NO GRAPHIC ASCII (may be non-ASCII text!)"
                    } else {
                        "NUL bytes only (nonempty)"
                    };
                    self.single(out, e, why.into())?;
                }
            }
            Tool::BigFiles => {
                let mode = if options.smallest {
                    SearchMode::SmallestFiles
                } else {
                    SearchMode::BiggestFiles
                };
                let core = self.find(
                    BigFile::new(BigFileParameters::new(options.limit, mode)),
                    out,
                )?;
                for e in core.get_big_files() {
                    self.single(out, e, format!("{} bytes", e.size))?;
                }
            }
            Tool::Temporary => {
                let core = self.find(
                    Temporary::new(TemporaryParameters {
                        extensions: options.suffixes.clone(),
                    }),
                    out,
                )?;
                for e in core.get_temporary_files() {
                    let name = e
                        .path
                        .file_name()
                        .context("missing basename")?
                        .to_ascii_lowercase();
                    let suffix = options
                        .suffixes
                        .iter()
                        .find(|s| name.to_string_lossy().ends_with(s.as_str()))
                        .context("unrecognized temporary suffix")?;
                    self.single(out, e, clean(&format!("suffix {suffix}")))?;
                }
            }
            Tool::EmptyFolders => {
                let core = self.find(EmptyFolder::new(), out)?;
                for e in core.get_empty_folder_list().values() {
                    if self.included.contains(&e.path) {
                        // Core collapses wholly empty roots, but scan roots are
                        // configuration, not candidates. Offer their children.
                        match fs::read_dir(&e.path) {
                            Ok(entries) => {
                                for child in entries {
                                    match child {
                                        Ok(entry) => self.special(out, &entry.path())?,
                                        Err(err) => out.warnings.push(clean(&err.to_string())),
                                    }
                                }
                            }
                            Err(err) => out.warnings.push(format!("{}: {err}", show(&e.path))),
                        }
                    } else {
                        self.special(out, &e.path)?;
                    }
                }
            }
            Tool::InvalidSymlinks => {
                let core = self.find(InvalidSymlinks::new(), out)?;
                for e in core.get_invalid_symlinks() {
                    self.special(out, &e.path)?;
                }
            }
            _ => bail!("Unsupported filesystem tool"),
        }
        Ok(())
    }

    pub(super) fn single(
        &self,
        out: &mut Results,
        e: &impl ResultEntry,
        why: String,
    ) -> Result<()> {
        self.check()?;
        let path = e.get_path();
        if self.allowed(path) {
            match checked_stamp(path) {
                Ok(stamp)
                    if stamp.size == e.get_size()
                        && stamp.mtime.0.max(0) as u64 == e.get_modified_date() =>
                {
                    out.groups.push(singleton(path, stamp, why));
                }
                Ok(_) => out
                    .warnings
                    .push(format!("{} changed during scan", show(path))),
                Err(err) => out
                    .warnings
                    .push(clean(&format!("{}: {err:#}", show(path)))),
            }
        }
        Ok(())
    }

    fn special(&self, out: &mut Results, path: &Path) -> Result<()> {
        self.check()?;
        if !self.allowed(path)
            || self
                .included
                .iter()
                .chain(self.excluded)
                .any(|p| p.starts_with(path))
        {
            return Ok(());
        }
        let inspect = || -> Result<_> {
            let fd = fs::File::from(openat2(
                CWD,
                path,
                OFlags::PATH | OFlags::NOFOLLOW,
                Mode::empty(),
                ResolveFlags::NO_SYMLINKS,
            )?);
            let meta = fd.metadata()?;
            let stamp = Stamp::from_meta(&meta);
            let (finding, reason) = if self.profile.tool == Tool::EmptyFolders {
                ensure!(meta.is_dir(), "expected directory");
                let tree = empty_tree(path, self.stop)?;
                ensure!(tree[0].1 == stamp, "tree changed");
                let reason = format!("empty tree · {} directories", tree.len());
                (Finding::EmptyTree(tree), reason)
            } else {
                ensure!(meta.is_symlink(), "expected link");
                let (dest, why) = invalid_link(path)?;
                let reason = format!("{why} → {}", show(&dest));
                (Finding::InvalidLink(dest), reason)
            };
            Ok((singleton(path, stamp, reason), finding))
        };
        match inspect() {
            Ok((group, finding)) => {
                out.findings.insert(path.to_owned(), finding);
                out.groups.push(group);
            }
            Err(err) => out
                .warnings
                .push(clean(&format!("{}: {err:#}", show(path)))),
        }
        Ok(())
    }
}

fn singleton(path: &Path, stamp: Stamp, key: String) -> Group {
    Group {
        key,
        files: vec![Member {
            path: path.into(),
            stamp,
            reference: false,
        }],
    }
}
