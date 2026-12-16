//! Versioned, path-independent sample positions shared by scan and cleanup.
use crate::model::{Member, Sampling, Stamp, clean};
use anyhow::{Context, Result, ensure};
use rustix::fs::{self, Mode, OFlags, ResolveFlags};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    os::unix::fs::{FileExt, MetadataExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const VERSION: &[u8] = b"kijanka/sample/v1/blake3";
const SEED: u64 = 0x6b69_6a61_6e6b_6101;
type Digest = [u8; 32];

// The BLAKE3 XOF supplies a deterministic stream of random 64-bit words.
// Scale to the inclusive start-offset interval with a wide multiply. The
// fractional remainder of the interior is spread across strata, not dropped.
fn ranges(size: u64, sample: Sampling) -> Vec<(u64, u64)> {
    if size <= sample.budget() {
        return vec![(0, size)];
    }
    let n = u64::from(sample.blocks);
    let m = u64::from(sample.block_bytes);
    let mut random = blake3::Hasher::new()
        .update(&SEED.to_le_bytes())
        .update(&size.to_le_bytes())
        .finalize_xof();
    let boundary = |i: u64| m + ((u128::from(size - 2 * m) * u128::from(i)) / u128::from(n)) as u64;
    let mut out = Vec::with_capacity(n as usize + 2);
    out.push((0, m));
    for i in 0..n {
        let start = boundary(i);
        let choices = boundary(i + 1) - start - m + 1;
        let mut word = [0; 8];
        random.fill(&mut word);
        let offset = ((u128::from(u64::from_le_bytes(word)) * u128::from(choices)) >> 64) as u64;
        out.push((start + offset, m));
    }
    out.push((size - m, m));
    out
}

/// Positional reads leave the descriptor ready for a subsequent copy.
pub(crate) fn digest(
    file: &File,
    stamp: &Stamp,
    sample: Sampling,
    stop: &AtomicBool,
) -> Result<blake3::Hash> {
    sample.validate()?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && Stamp::from_meta(&metadata) == *stamp,
        "changed before sampling"
    );
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0; stamp.size.min(128 * 1024) as usize];
    for (mut offset, mut len) in ranges(stamp.size, sample) {
        while len > 0 {
            ensure!(!stop.load(Ordering::Relaxed), "cancelled");
            let count = len.min(buf.len() as u64) as usize;
            file.read_exact_at(&mut buf[..count], offset)?;
            hasher.update(&buf[..count]);
            len -= count as u64;
            offset += count as u64;
        }
    }
    ensure!(
        Stamp::from_meta(&file.metadata()?) == *stamp,
        "changed during sampling"
    );
    Ok(hasher.finalize())
}

fn key(member: &Member, sample: Sampling) -> Digest {
    let s = &member.stamp;
    let mut h = blake3::Hasher::new();
    h.update(VERSION)
        .update(&SEED.to_le_bytes())
        .update(&sample.blocks.to_le_bytes())
        .update(&sample.block_bytes.to_le_bytes());
    for field in [
        s.id.0,
        s.id.1,
        s.links,
        s.size,
        s.mtime.0 as u64,
        s.mtime.1 as u64,
        s.ctime.0 as u64,
        s.ctime.1 as u64,
    ] {
        h.update(&field.to_le_bytes());
    }
    h.update(member.path.as_os_str().as_encoded_bytes());
    *h.finalize().as_bytes()
}

// Fixed-size records: 32 bytes validity key, 32 bytes digest. The final
// checksum covers the whole body. No paths, raw blocks or untrusted lengths.
const NAME: &str = "sample-v1.blake3";
const LIMIT: usize = 1_000_000;
type Entries = HashMap<Digest, Digest>;
fn load(path: &Path, stop: &AtomicBool) -> Result<Entries> {
    let fd = match fs::openat2(
        fs::CWD,
        path,
        OFlags::RDONLY | OFlags::NONBLOCK,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(Entries::new()),
        Err(e) => return Err(e.into()),
    };
    let f = File::from(fd);
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.nlink() == 1 && m.len() % 64 == 32 && m.len() <= LIMIT as u64 * 64 + 32,
        "invalid sample cache"
    );
    let mut reader = BufReader::new(f);
    let mut entries = Entries::new();
    let mut checksum = blake3::Hasher::new();
    for _ in 0..m.len() / 64 {
        ensure!(!stop.load(Ordering::Relaxed), "cancelled");
        let mut key = [0; 32];
        let mut value = [0; 32];
        reader.read_exact(&mut key)?;
        reader.read_exact(&mut value)?;
        checksum.update(&key).update(&value);
        entries.insert(key, value);
    }
    let mut expected = [0; 32];
    reader.read_exact(&mut expected)?;
    ensure!(
        checksum.finalize().as_bytes() == &expected,
        "sample cache checksum mismatch"
    );
    Ok(entries)
}

#[derive(Default)]
pub(crate) struct Cache {
    dir: Option<PathBuf>,
    entries: Entries,
    dirty: bool,
    pub hits: usize,
    pub read: u64,
}
impl Cache {
    pub fn open(dir: Option<PathBuf>, warnings: &mut Vec<String>, stop: &AtomicBool) -> Self {
        let mut cache = Self {
            dir,
            ..Default::default()
        };
        if let Some(dir) = &cache.dir {
            match load(&dir.join(NAME), stop) {
                Ok(entries) => cache.entries = entries,
                Err(e) => warnings.push(clean(&format!(
                    "Ignoring sample cache; reading fresh samples: {e:#}"
                ))),
            }
        }
        cache
    }
    pub fn fingerprint(
        &mut self,
        member: &Member,
        sample: Sampling,
        minimum: u64,
        stop: &AtomicBool,
    ) -> Result<Digest> {
        let cacheable = self.dir.is_some() && member.stamp.size >= minimum;
        let key = key(member, sample);
        if cacheable && let Some(value) = self.entries.get(&key) {
            self.hits += 1;
            return Ok(*value);
        }
        let file = File::from(fs::openat2(
            fs::CWD,
            &member.path,
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )?);
        let value = *digest(&file, &member.stamp, sample, stop)?.as_bytes();
        ensure!(
            Stamp::read(&member.path)? == member.stamp,
            "path changed during sampling"
        );
        self.read = self
            .read
            .saturating_add(member.stamp.size.min(sample.budget()));
        if cacheable {
            if self.entries.len() >= LIMIT {
                self.entries.clear();
            }
            self.entries.insert(key, value);
            self.dirty = true;
        }
        Ok(value)
    }
    pub fn save(self, protected: &[PathBuf], stop: &AtomicBool) -> Result<()> {
        let Some(dir) = self.dir.filter(|_| self.dirty) else {
            return Ok(());
        };
        crate::actions::check_storage(&dir, protected)?;
        let fd = File::from(fs::openat2(
            fs::CWD,
            &dir,
            OFlags::PATH | OFlags::DIRECTORY,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )?);
        crate::scan::check_cache_permissions(&dir, &fd.metadata()?)?;
        use std::os::fd::AsRawFd;
        let pinned = PathBuf::from(format!("/proc/self/fd/{}", fd.as_raw_fd()));
        let mut temp = tempfile::NamedTempFile::new_in(&pinned)?;
        let mut checksum = blake3::Hasher::new();
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            for (key, value) in self.entries {
                ensure!(!stop.load(Ordering::Relaxed), "cancelled");
                writer.write_all(&key)?;
                writer.write_all(&value)?;
                checksum.update(&key).update(&value);
            }
            writer.write_all(checksum.finalize().as_bytes())?;
            writer.flush()?;
        }
        let target = pinned.join(NAME);
        match target.symlink_metadata() {
            Ok(m) => ensure!(m.is_file() && m.nlink() == 1, "unsafe sample cache target"),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
        ensure!(!stop.load(Ordering::Relaxed), "cancelled");
        temp.persist(target).context("publishing sample cache")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actions::{self, Action},
        model::Profile,
        scan,
    };
    use crossbeam_channel::unbounded;
    use std::{collections::HashSet, sync::Arc};

    #[test]
    fn disjoint_strata_and_small_files() {
        let sample = Sampling {
            blocks: 5,
            block_bytes: 3,
        };
        for size in [0, 1, 2, 3, 6, 20, 21] {
            assert_eq!(ranges(size, sample), [(0, size)]);
        }
        for size in [22, 23, 29, 1000, 1 << 46, u64::MAX] {
            let points = ranges(size, sample);
            assert_eq!(points, ranges(size, sample));
            assert_eq!(points.len(), 7);
            assert_eq!(points[0], (0, 3));
            assert_eq!(points[6], (size - 3, 3));
            let bound = |i: u128| 3 + ((u128::from(size) - 6) * i / 5) as u64;
            for (i, &(pos, len)) in points[1..6].iter().enumerate() {
                assert_eq!(len, 3);
                assert!(pos >= bound(i as u128) && pos + len <= bound(i as u128 + 1));
            }
        }
        let defaults = Sampling::default();
        assert_eq!(defaults.budget(), 18 << 20);
        assert!(
            Sampling {
                blocks: 0,
                ..defaults
            }
            .validate()
            .is_err()
        );
        assert!(
            Sampling {
                block_bytes: 0,
                ..defaults
            }
            .validate()
            .is_err()
        );
    }
    #[test]
    fn sample_reads_exact_bytes_and_cancels() {
        let sample = Sampling {
            blocks: 3,
            block_bytes: 4,
        };
        let file = tempfile::tempfile().unwrap();
        let data: Vec<u8> = (0..180).collect();
        file.write_all_at(&data, 0).unwrap();
        let original = Stamp::from_meta(&file.metadata().unwrap());
        let points = ranges(original.size, sample);
        let expected: Vec<_> = points
            .iter()
            .flat_map(|&(s, n)| data[s as usize..(s + n) as usize].iter().copied())
            .collect();
        let read = || {
            digest(
                &file,
                &Stamp::from_meta(&file.metadata().unwrap()),
                sample,
                &AtomicBool::new(false),
            )
            .unwrap()
        };
        assert_eq!(read(), blake3::hash(&expected));
        assert!(digest(&file, &original, sample, &AtomicBool::new(true)).is_err());
        for (start, n) in points {
            for i in [start, start + n - 1] {
                file.write_all_at(&[255], i).unwrap();
                assert_ne!(read(), blake3::hash(&expected));
                file.write_all_at(&[data[i as usize]], i).unwrap();
            }
        }
        file.set_len(11).unwrap();
        assert!(digest(&file, &original, sample, &AtomicBool::new(false)).is_err());
        assert_eq!(read(), blake3::hash(&data[..11]));
    }
    #[test]
    fn unsampled_difference_survives_verification_and_copy_is_complete() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        let src = root.join("one");
        let other = root.join("two");
        let sample = Sampling {
            blocks: 3,
            block_bytes: 4,
        };
        let gap = ranges(128, sample)
            .windows(2)
            .find_map(|pair| {
                let end = pair[0].0 + pair[0].1;
                (end < pair[1].0).then_some(end)
            })
            .unwrap();
        let mut contents = [0; 128];
        std::fs::write(&other, contents).unwrap();
        contents[gap as usize] = 42;
        std::fs::write(&src, contents).unwrap();
        let mut p = Profile {
            include: vec![root.clone()],
            sample,
            cache: false,
            ..Default::default()
        };
        let run = |p: &Profile| scan::run(p, Arc::default(), unbounded().0).unwrap();
        assert!(run(&p).groups.is_empty());
        p.tool = crate::model::Tool::Sampled;
        let r = run(&p);
        assert_eq!(r.groups.len(), 1);
        let dest = root.join("out");
        let marked = HashSet::from([src.clone()]);
        let apply = |action| {
            let mut plan = actions::plan(&r, &marked, &HashMap::new(), action, false).unwrap();
            assert!(plan.requires_sample_consent());
            plan.accept_sample_risk();
            let report = actions::execute(plan, Arc::default(), unbounded().0);
            assert!(report[0].starts_with("OK"), "{report:?}");
        };
        apply(Action::Transfer {
            dest: dest.clone(),
            copy: true,
            rename: false,
            preserve: false,
        });
        assert_eq!(std::fs::read(dest.join("one")).unwrap(), contents);
        apply(Action::Delete);
        assert!(!src.exists() && other.exists());
    }
}
