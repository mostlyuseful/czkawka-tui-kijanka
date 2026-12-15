use super::*;
use crate::scan::{empty_tree, invalid_link};
use std::os::unix::fs::FileExt;

impl Worker {
    pub(super) fn check_regular(&self, source: &Checked<'_>) -> Result<()> {
        if let Evidence::EmptyFiles { nulls, non_graphic } = self.evidence
            && source.stamp.size != 0
        {
            ensure!(nulls || non_graphic, "no longer empty");
            let mut offset = 0;
            let mut buf = vec![0; 128 * 1024];
            while offset < source.stamp.size {
                running(&self.stop)?;
                let n = source.file.read_at(&mut buf, offset)?;
                ensure!(
                    n > 0
                        && buf[..n].iter().all(|b| if non_graphic {
                            !b.is_ascii_graphic()
                        } else {
                            *b == 0
                        }),
                    "empty-content criterion changed"
                );
                offset += n as u64;
            }
        }
        Ok(())
    }

    pub(super) fn special(&self, batch: &Batch, member: &Member) -> Result<()> {
        let path = &member.path;
        absolute(path)?;
        ensure!(
            path.file_name().is_some() && !member.reference,
            "protected entry"
        );
        writable(parent(path), &self.roots)?;
        let dir = directory(parent(path))?;
        let file = File::from(sys::openat(
            &dir,
            name(path),
            OFlags::PATH | OFlags::NOFOLLOW,
            Mode::empty(),
        )?);
        ensure!(
            mount(&file)? == mount(&dir)?,
            "refusing to move a mount point"
        );
        let source = Checked {
            path,
            file,
            dir,
            stamp: member.stamp.clone(),
        };
        let verify = || -> Result<()> {
            running(&self.stop)?;
            source.check()?;
            match (&batch.finding, self.evidence) {
                (Some(Finding::InvalidLink(target)), Evidence::InvalidSymlinks) => {
                    ensure!(invalid_link(path)?.0 == *target, "link changed");
                }
                (Some(Finding::EmptyTree(expected)), Evidence::EmptyFolders) => {
                    ensure!(
                        !self.roots.iter().any(|r| r.path.starts_with(path)),
                        "contains protected root"
                    );
                    writable(path, &self.roots)?;
                    ensure!(
                        empty_tree(path, &self.stop)? == *expected,
                        "empty tree changed"
                    );
                }
                _ => bail!("missing or inconsistent evidence"),
            }
            source.check()
        };
        match self.action {
            Action::Trash => recycle::put(&source, None, &self.roots, &self.stop, verify)
                .context("unsafe or unavailable trash; no permanent fallback"),
            Action::Delete => {
                verify()?;
                if let Some(Finding::EmptyTree(tree)) = &batch.finding {
                    // Child removal changes its parent's ctime and link count.
                    // Check IDs again and let rmdir enforce emptiness atomically.
                    for (n, (dir, stamp)) in tree.iter().rev().enumerate() {
                        remove_empty(dir, stamp, &self.roots, &self.stop).with_context(|| {
                            format!(
                                "removed {n}/{} directories before stopping at {dir:?}",
                                tree.len()
                            )
                        })?;
                    }
                    Ok(())
                } else {
                    running(&self.stop)?;
                    source.remove()
                }
            }
            _ => bail!("cannot transfer a directory tree or invalid link"),
        }
    }
}

fn remove_empty(path: &Path, stamp: &Stamp, roots: &[Anchor], stop: &Stop) -> Result<()> {
    let dir = directory(parent(path))?;
    writable(path, roots)?;
    let fd = File::from(sys::openat2(
        &dir,
        name(path),
        OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?);
    let meta = fd.metadata()?;
    ensure!((meta.dev(), meta.ino()) == stamp.id, "folder was replaced");
    running(stop)?;
    sys::unlinkat(&dir, name(path), AtFlags::REMOVEDIR)?;
    Ok(())
}
