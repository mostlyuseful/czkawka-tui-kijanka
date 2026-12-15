//! Freedesktop Trash 1.0, pinned entries only. Unlike a general-purpose
//! trash API this must not fall back to copy+unlink across filesystems.
use super::*;
use std::os::unix::ffi::OsStrExt;

fn volume_root(mnt: u64) -> Result<PathBuf> {
    let mounts = fs::read("/proc/self/mountinfo")?;
    let id = mnt.to_string();
    for line in mounts.split(|b| *b == b'\n') {
        let mut fields = line.split(|b| *b == b' ');
        if fields.next() == Some(id.as_bytes()) {
            return Ok(mount_path(fields.nth(3).context("no mount point")?));
        }
    }
    bail!("cannot determine volume root")
}
fn local(top: &Path, uid: u32) -> PathBuf {
    let shared = top.join(".Trash");
    if let Ok(m) = shared.symlink_metadata()
        && m.is_dir()
        && m.mode() & 0o1000 != 0
    {
        shared.join(uid.to_string())
    } else {
        top.join(format!(".Trash-{uid}"))
    }
}
fn ensure_private(path: &Path, roots: &[Anchor], mnt: u64, uid: u32) -> Result<File> {
    let anchor = writable(path, roots)?;
    ensure!(anchor.mount == mnt, "trash must be on the source mount");
    let mut fd = directory(&anchor.path)?;
    for component in path.strip_prefix(&anchor.path)?.iter() {
        match sys::mkdirat(&fd, component, Mode::from_raw_mode(0o700)) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => (),
            Err(e) => return Err(e.into()),
        }
        fd = sys::openat2(
            &fd,
            component,
            OFlags::PATH | OFlags::DIRECTORY,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
        )?
        .into();
    }
    let m = fd.metadata()?;
    ensure!(
        m.uid() == uid && m.mode() & 0o022 == 0 && mount(&fd)? == mnt,
        "unsafe trash ownership or permissions"
    );
    Ok(fd)
}
fn encoded(path: &Path) -> String {
    path.as_os_str()
        .as_bytes()
        .split(|b| *b == b'/')
        .map(|s| urlencoding::encode_binary(s))
        .collect::<Vec<_>>()
        .join("/")
}

pub(super) fn put(
    source: &Checked<'_>,
    keeper: Option<&Checked<'_>>,
    roots: &[Anchor],
    stop: &Stop,
    verify: impl Fn() -> Result<()>,
) -> Result<()> {
    let home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .context("no home trash configured")?
        .join("Trash");
    let mnt = mount(&source.file)?;
    let uid = rustix::process::getuid().as_raw();
    let (trash, original) = if writable(&home, &[])?.mount == mnt {
        (home, source.path)
    } else {
        let top = volume_root(mnt)?;
        (local(&top, uid), source.path.strip_prefix(top)?)
    };
    ensure!(
        !source.path.starts_with(&trash) && !trash.starts_with(source.path),
        "overlap with trash"
    );
    let _root = ensure_private(&trash, roots, mnt, uid)?;
    let files = ensure_private(&trash.join("files"), roots, mnt, uid)?;
    let info = ensure_private(&trash.join("info"), roots, mnt, uid)?;
    let details = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        encoded(original),
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S")
    );
    for i in 0..10000 {
        running(stop)?;
        let mut dest = name(source.path).to_owned();
        if dest.len() > 230 {
            dest = OsString::from("kijanka-file");
        }
        if i != 0 {
            dest.push(format!(".{i}"));
        }
        let mut record = dest.clone();
        record.push(".trashinfo");
        let meta: File = match sys::openat(
            &info,
            &record,
            OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::NOFOLLOW,
            Mode::from_raw_mode(0o600),
        ) {
            Ok(fd) => fd.into(),
            Err(rustix::io::Errno::EXIST) => continue,
            Err(e) => return Err(e.into()),
        };
        let prep = || -> Result<()> {
            (&meta).write_all(details.as_bytes())?;
            meta.sync_all()?;
            File::open(fdpath(&info))?.sync_all()?;
            for (p, fd) in [("files", &files), ("info", &info)] {
                let current = writable(&trash.join(p), roots)?;
                let m = fd.metadata()?;
                ensure!(
                    current.id == (m.dev(), m.ino()) && current.mount == mnt,
                    "trash directory changed"
                );
            }
            if let Some(k) = keeper {
                k.check()?;
            }
            verify()?;
            source.check()?;
            running(stop)
        };
        if let Err(e) = prep() {
            sys::unlinkat(&info, &record, AtFlags::empty())?;
            return Err(e);
        }
        match sys::renameat_with(
            &source.dir,
            name(source.path),
            &files,
            &dest,
            RenameFlags::NOREPLACE,
        ) {
            Ok(()) => return Ok(()),
            Err(rustix::io::Errno::EXIST) => sys::unlinkat(&info, &record, AtFlags::empty())?,
            Err(e) => {
                return Err(e).with_context(|| {
                    format!(
                        "trash rename failed; inspect {:?} and {:?}",
                        trash.join("info").join(record),
                        trash.join("files").join(dest)
                    )
                });
            }
        }
    }
    bail!("too many trash name conflicts")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volume_paths_and_escaping() -> Result<()> {
        let d = tempfile::tempdir()?;
        let a = Anchor::read(d.path())?;
        assert!(d.path().starts_with(volume_root(a.mount)?));
        assert_eq!(encoded(Path::new("/a b/c#d")), "/a%20b/c%23d");
        assert_eq!(local(d.path(), 1000), d.path().join(".Trash-1000"));
        let shared = d.path().join(".Trash");
        fs::create_dir(&shared)?;
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777))?;
        assert_eq!(local(d.path(), 1000), shared.join("1000"));
        Ok(())
    }
}
