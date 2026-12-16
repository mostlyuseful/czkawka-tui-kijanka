//! Linux file operations. Plans own their evidence, not references into a mutable view.
mod filesystem;
mod modify;
mod recycle;
mod template;
use crate::model::{
    Algorithm, Evidence, Finding, Member, Operation, Results, Sampling, Stamp, bytes, clean,
};
use anyhow::{Context, Result, bail, ensure};
use crossbeam_channel::Sender;
use czkawka_core::tools::duplicate::{DuplicateEntry, hash_calculation};
use rustix::fs::{self as sys, AtFlags, Mode, OFlags, RenameFlags, ResolveFlags, StatxFlags};
use std::{
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            ffi::OsStringExt,
            fs::{MetadataExt, PermissionsExt, symlink},
        },
    },
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Debug)]
pub enum Action {
    CleanExif,
    Optimize,
    Rename,
    Trash,
    Delete,
    Hardlink,
    Symlink,
    Transfer {
        dest: PathBuf,
        copy: bool,
        preserve: bool,
        rename: bool,
    },
}

impl Action {
    pub fn operation(&self) -> Operation {
        match self {
            Self::Trash => Operation::Trash,
            Self::Rename => Operation::Rename,
            Self::CleanExif => Operation::CleanExif,
            Self::Optimize => Operation::Optimize,
            Self::Delete => Operation::Delete,
            Self::Hardlink => Operation::Hardlink,
            Self::Symlink => Operation::Symlink,
            Self::Transfer { .. } => Operation::Transfer,
        }
    }
}

type Id = (u64, u64);
type Stop = Arc<AtomicBool>;

#[derive(Debug)]
pub struct Plan {
    pub lines: Vec<String>,
    pub all_copies: bool,
    evidence: Evidence,
    sampling: Option<Sampling>,
    risk_accepted: bool,
    reference_consent_pending: bool,
    strict: bool,
    action: Action,
    algorithm: Algorithm,
    roots: Vec<Anchor>,
    groups: Vec<Batch>,
}

impl Plan {
    pub fn requires_reference_consent(&self) -> bool {
        self.reference_consent_pending
    }

    /// Only after a separate prompt for this frozen set of link targets.
    pub fn accept_reference_links(&mut self) {
        self.reference_consent_pending = false;
    }

    pub fn requires_media_consent(&self) -> bool {
        self.evidence.tool().media() && !self.risk_accepted
    }

    pub fn accept_media_risk(&mut self) {
        if self.evidence.tool().media() {
            self.risk_accepted = true;
        }
    }

    pub fn requires_sample_consent(&self) -> bool {
        self.sampling.is_some() && !self.risk_accepted
    }
    /// Only call after a separate risk prompt for this frozen plan.
    pub fn accept_sample_risk(&mut self) {
        if self.sampling.is_some() {
            self.risk_accepted = true;
        }
    }
}

#[derive(Debug)]
struct Batch {
    index: usize,
    hash: String,
    finding: Option<Finding>,
    retained: Vec<Member>, // reviewed keeper first
    items: Vec<Item>,
}

#[derive(Debug)]
struct Item {
    source: Member,
    mapping: String,
    target: Result<Option<Target>, String>,
}

#[derive(Debug)]
struct Target {
    path: PathBuf,
    anchor: Anchor,
}

// Pin the identity of the deepest existing directory in a proposed destination.
#[derive(Debug)]
struct Anchor {
    path: PathBuf,
    id: Id,
    mount: u64,
}

fn directory(path: &Path) -> io::Result<File> {
    Ok(sys::openat2(
        sys::CWD,
        path,
        OFlags::PATH | OFlags::DIRECTORY,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?
    .into())
}

fn mount(file: &File) -> Result<u64> {
    let stat = sys::statx(file, "", AtFlags::EMPTY_PATH, StatxFlags::MNT_ID)?;
    ensure!(
        stat.stx_mask & StatxFlags::MNT_ID.bits() != 0,
        "cannot verify mount identity"
    );
    Ok(stat.stx_mnt_id)
}

impl Anchor {
    fn read(path: &Path) -> Result<Self> {
        let dir = directory(path)?;
        let m = dir.metadata()?;
        Ok(Self {
            path: path.into(),
            id: (m.dev(), m.ino()),
            mount: mount(&dir)?,
        })
    }
    fn check(&self) -> Result<()> {
        let now = Self::read(&self.path)?;
        ensure!(
            self.id == now.id && self.mount == now.mount,
            "directory replaced: {:?}; review again",
            self.path
        );
        Ok(())
    }
}

// A bind mount can expose a subtree without exposing its reference root as an
// ancestor. Compare paths relative to the filesystem root, not just / paths.
fn mount_path(field: &[u8]) -> PathBuf {
    let mut bytes = Vec::new();
    let mut i = 0;
    while i < field.len() {
        if let [b'\\', a @ b'0'..=b'3', b @ b'0'..=b'7', c @ b'0'..=b'7', ..] = &field[i..] {
            bytes.push((a - b'0') * 64 + (b - b'0') * 8 + (c - b'0'));
            i += 4;
        } else {
            bytes.push(field[i]);
            i += 1;
        }
    }
    OsString::from_vec(bytes).into()
}

fn fs_path(anchor: &Anchor, mounts: &[u8]) -> Result<PathBuf> {
    let id = anchor.mount.to_string();
    for line in mounts.split(|b| *b == b'\n') {
        let mut fields = line.split(|b| *b == b' ');
        if fields.next() != Some(id.as_bytes()) {
            continue;
        }
        let root = mount_path(fields.nth(2).context("missing mount root")?);
        let point = mount_path(fields.next().context("missing mount point")?);
        return Ok(root.join(anchor.path.strip_prefix(point)?));
    }
    bail!("cannot identify mount")
}

// A second mount may expose the whole filesystem or a subtree mounted
// *below* a reference. The reference root's own st_dev cannot identify it.
fn check_alias(here: &Anchor, dir: &Path, root: &Anchor, mounts: &[u8]) -> Result<()> {
    let physical = fs_path(here, mounts)?.join(dir.strip_prefix(&here.path)?);
    if here.id.0 == root.id.0 {
        ensure!(
            !physical.starts_with(fs_path(root, mounts)?),
            "alias of protected reference tree"
        );
    }
    let device = format!("{}:{}", sys::major(here.id.0), sys::minor(here.id.0));
    for line in mounts.split(|b| *b == b'\n') {
        let mut fields = line.split(|b| *b == b' ');
        if fields.nth(2) != Some(device.as_bytes()) {
            continue;
        }
        let subtree = mount_path(fields.next().context("missing mount root")?);
        let point = mount_path(fields.next().context("missing mount point")?);
        ensure!(
            !(point.starts_with(&root.path) && physical.starts_with(subtree)),
            "alias of protected nested mount"
        );
    }
    Ok(())
}

/// Shared preflight for Core's cache and configuration writes.
pub fn check_storage(dir: &Path, protected: &[PathBuf]) -> Result<()> {
    let roots = protected
        .iter()
        .map(|p| Anchor::read(&p.canonicalize()?))
        .collect::<Result<Vec<_>>>()?;
    writable(dir, &roots).map(drop)
}

fn absolute(path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute() && !path.components().any(|c| c == Component::ParentDir),
        "use an absolute path without '..': {path:?}"
    );
    Ok(())
}

fn writable(dir: &Path, roots: &[Anchor]) -> Result<Anchor> {
    absolute(dir)?;
    let mut parent = dir;
    loop {
        match directory(parent) {
            Ok(_) => break,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                parent = parent.parent().context("no destination parent")?
            }
            Err(e) => {
                return Err(e).context("unsafe or inaccessible directory (symlinks not allowed)");
            }
        }
    }
    let here = Anchor::read(parent)?;
    if !roots.is_empty() {
        let mounts = fs::read("/proc/self/mountinfo")?;
        for root in roots {
            root.check()?;
            ensure!(!dir.starts_with(&root.path), "protected reference tree");
            check_alias(&here, dir, root, &mounts)?;
        }
    }
    Ok(here)
}

fn name(path: &Path) -> &OsStr {
    path.file_name().expect("validated file path")
}
fn parent(path: &Path) -> &Path {
    path.parent().expect("validated file path")
}
fn fdpath(file: &File) -> PathBuf {
    format!("/proc/self/fd/{}", file.as_raw_fd()).into()
}

fn numbered(path: &Path, number: usize) -> PathBuf {
    let mut next = path.file_stem().unwrap().to_os_string();
    next.push(format!("({number})"));
    if let Some(ext) = path.extension() {
        next.push(".");
        next.push(ext);
    }
    path.with_file_name(next)
}

fn available(path: &Path, reserved: &HashSet<PathBuf>) -> Result<bool> {
    if reserved.contains(path) {
        return Ok(false);
    }
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(e.into()),
    }
}

fn target(
    action: &Action,
    source: &Member,
    keeper: Option<&Member>,
    finding: Option<&Finding>,
    roots: &[Anchor],
    reserved: &mut HashSet<PathBuf>,
    mapping: &mut String,
) -> Result<Option<Target>> {
    let path = &source.path;
    absolute(path)?;
    ensure!(path.file_name().is_some(), "invalid source");
    ensure!(!source.reference, "protected reference");
    let source_dir = writable(parent(path), roots)?;
    if let Some(k) = keeper {
        absolute(&k.path)?;
        ensure!(k.path.file_name().is_some(), "invalid keeper");
        if source.stamp.id == k.stamp.id && name(path) == name(&k.path) {
            ensure!(
                source_dir.id != Anchor::read(parent(&k.path))?.id,
                "same directory entry as keeper"
            );
        }
    }
    match action {
        Action::CleanExif | Action::Optimize => {
            let (dest, replace) =
                modify::destination(source, finding.context("missing modification details")?)?;
            if replace {
                mapping.insert_str(0, "REPLACE original: ");
            } else {
                mapping.push_str(&format!(" → {dest:?}"));
            }
            if !replace {
                ensure!(available(&dest, reserved)?, "destination conflict");
            }
            ensure!(reserved.insert(dest.clone()), "destination reserved");
            Ok(Some(Target {
                path: dest,
                anchor: source_dir,
            }))
        }
        Action::Rename => {
            let Some(Finding::Rename(dest)) = finding else {
                bail!("no safe correction")
            };
            ensure!(
                dest.parent() == path.parent() && dest.file_name().is_some() && path != dest,
                "invalid correction"
            );
            mapping.push_str(&format!(" → {dest:?}"));
            ensure!(available(dest, reserved)?, "destination conflict");
            reserved.insert(dest.clone());
            Ok(Some(Target {
                path: dest.clone(),
                anchor: source_dir,
            }))
        }
        Action::Transfer {
            dest,
            preserve,
            rename,
            ..
        } => {
            let base = if *preserve {
                dest.join(path.strip_prefix("/")?)
            } else {
                dest.join(name(path))
            };
            mapping.push_str(&format!(" → {base:?}"));
            let anchor = writable(parent(&base), roots)?;
            let mut out = base.clone();
            let mut n = 0;
            while !available(&out, reserved)? {
                ensure!(*rename, "destination conflict");
                n += 1;
                out = numbered(&base, n);
            }
            if n > 0 {
                mapping.push_str(&format!(" (conflict; rename → {out:?})"));
            }
            reserved.insert(out.clone());
            Ok(Some(Target { path: out, anchor }))
        }
        Action::Symlink | Action::Hardlink => {
            let k = keeper.context("no surviving keeper")?;
            mapping.push_str(&format!(" → {:?}", k.path));
            ensure!(k.path != *path, "self link");
            if matches!(action, Action::Hardlink) {
                ensure!(
                    k.stamp.id.0 == source.stamp.id.0,
                    "hardlink across filesystems"
                );
                ensure!(k.stamp.id != source.stamp.id, "already hardlinked");
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

pub fn plan(
    results: &Results,
    marked: &HashSet<PathBuf>,
    keepers: &HashMap<usize, PathBuf>,
    action: Action,
    strict: bool,
) -> Result<Plan> {
    ensure!(!marked.is_empty(), "Mark files first");
    let tool = results.evidence.tool();
    ensure!(
        tool.operations().contains(&action.operation()),
        "Unsupported operation for {}",
        tool.label()
    );
    let transform = matches!(action, Action::CleanExif | Action::Optimize);
    let publication = if transform {
        results.evidence.replacement()
    } else {
        None
    };
    let (algorithm, sampling) = match results.evidence {
        Evidence::Hash(algorithm) => (algorithm, None),
        Evidence::Sampled(sample) => {
            sample.validate()?;
            ensure!(!strict, "Strict verification requires a full-hash scan");
            (Algorithm::Blake3, Some(sample))
        }
        _ => (Algorithm::Blake3, None),
    };
    let roots = results
        .references
        .iter()
        .map(|p| {
            absolute(p)?;
            Anchor::read(p)
        })
        .collect::<Result<Vec<_>>>()?;
    let title = match &action {
        Action::Trash => "Trash (no immediate savings)",
        Action::CleanExif => "Remove reviewed EXIF metadata · inspect all tags",
        Action::Optimize => "Lossy video conversion · review output and verify before use",
        Action::Rename => "Rename in place · skip conflicts · no overwrite",
        Action::Delete => "PERMANENT DELETE — irreversible",
        Action::Hardlink => "Hardlink — shared inode, metadata and future writes",
        Action::Symlink => "Symlink — moving or deleting a keeper breaks its links",
        Action::Transfer { dest, copy, .. } => {
            absolute(dest)?;
            if *copy {
                "Copy — retain sources"
            } else {
                "Move — no immediate savings on same filesystem"
            }
        }
    };
    let mut lines = vec![
        title.to_string(),
        format!(
            "{} mark{} (including hidden); {} {:?} checks",
            marked.len(),
            if marked.len() == 1 { "" } else { "s" },
            if sampling.is_some() {
                "fresh sampled"
            } else if strict {
                "strict: repeat"
            } else {
                "fresh"
            },
            algorithm
        ),
    ];
    if tool.metadata_match() {
        lines.insert(
            1,
            format!("{} · NOT proof of equal content", results.evidence.label()),
        );
        lines.insert(
            2,
            "All members must match by fresh full BLAKE3 or the group is skipped.".into(),
        );
    }
    if tool.media() {
        lines[1] = format!(
            "{} · {} marks including hidden",
            results.evidence.label(),
            marked.len()
        );
        lines.push("Individual media may be UNIQUE. No content equality claimed.".into());
    }
    if !tool.grouped() {
        lines[1] = format!(
            "{} · {} marked (including hidden) · recheck identity",
            results.evidence.label(),
            marked.len()
        );
        lines.push(
            match publication {
                Some(true) => "REPLACE originals permanently · no backup · verify your own copies",
                Some(false) => "New files beside originals · skip conflicts · no overwrite",
                None => "Individual items · no duplicate or retained copy guaranteed",
            }
            .into(),
        );
    }
    if let Some(sample) = sampling {
        lines.push(format!(
            "{} · differences outside samples are NOT detected",
            sample.label()
        ));
    }
    let mut reference_consent_pending = false;
    let mut groups = Vec::new();
    let mut seen = HashSet::new();
    let mut reserved = HashSet::new();
    let mut all_copies = false;
    let mut logical = 0u64;
    let mut eligible = HashSet::new();
    let mut savings = 0u64;
    for (index, group) in results.groups.iter().enumerate() {
        let (selected, mut retained): (Vec<_>, Vec<_>) =
            group.files.iter().partition(|f| marked.contains(&f.path));
        if selected.is_empty() {
            continue;
        }
        ensure!(!group.key.is_empty(), "Missing scan evidence; rescan");
        ensure!(
            tool.grouped() || group.files.len() == 1,
            "Ambiguous finding"
        );
        if let Some(k) = keepers.get(&index) {
            let at = retained
                .iter()
                .position(|f| f.path == *k)
                .context("Keeper missing or selected; review again")?;
            retained.swap(0, at);
        } else {
            ensure!(
                !matches!(action, Action::Hardlink | Action::Symlink),
                "Choose an unmarked keeper for group {}",
                index + 1
            );
            retained.sort_by_key(|f| (!f.reference, &f.path));
        }
        if tool.media() || tool.metadata_match() {
            ensure!(
                !retained.is_empty(),
                "Keep at least one original for unverified matches"
            );
            lines.push(format!("Match: {}", group.key));
            for f in &group.files {
                lines.push(format!(
                    "{} {} bytes {:?}",
                    if marked.contains(&f.path) {
                        "Marked"
                    } else {
                        "Retain"
                    },
                    f.stamp.size,
                    f.path
                ));
            }
        }
        if tool.grouped() {
            lines.push(format!(
                "Group {} · {}",
                index + 1,
                retained.first().map_or_else(
                    || "ALL COPIES MARKED".into(),
                    |k| format!("keep {:?}", k.path)
                )
            ));
            all_copies |=
                retained.is_empty() && !matches!(action, Action::Transfer { copy: true, .. });
        } else if transform || results.evidence.replacement().is_none() {
            lines.push(group.key.clone());
        }
        let finding = results.findings.get(&selected[0].path).cloned();
        match (&action, results.evidence) {
            (Action::CleanExif, Evidence::Exif(s)) => ensure!(
                matches!(&finding, Some(Finding::Exif { replace, .. }) if *replace == s.replace),
                "EXIF policy changed; rescan"
            ),
            (Action::Optimize, Evidence::Optimize(s)) => {
                s.validate()?;
                ensure!(
                    matches!(&finding, Some(Finding::Video { options, crop, .. })
                        if *options == s && crop.is_some() == (s.mode != 0)),
                    "video policy changed; rescan"
                );
                lines.push(modify::summary(s));
            }
            _ => {}
        }
        if let Some(Finding::EmptyTree(tree)) = &finding {
            lines.extend(
                tree.iter()
                    .skip(1)
                    .map(|(path, _)| format!("  child {path:?}")),
            );
        }
        if matches!(action, Action::Hardlink | Action::Symlink) {
            let keeper = retained.first().context("missing link keeper")?;
            // Revealing an ordinary hardlink alias must not bypass the prompt.
            if group
                .files
                .iter()
                .any(|f| f.reference && f.stamp.id == keeper.stamp.id)
                || roots.iter().any(|r| keeper.path.starts_with(&r.path))
            {
                reference_consent_pending = true;
                lines.push(format!("REFERENCE keeper: {:?}", keeper.path));
            } else if !roots.is_empty() {
                // Refuse ambiguous bind-mount aliases of protected directories.
                writable(parent(&keeper.path), &roots)?;
            }
        }
        let mut items = Vec::new();
        for source in selected {
            ensure!(seen.insert(&source.path), "Ambiguous duplicate result path");
            logical = logical.saturating_add(source.stamp.size);
            let mut mapping = format!("{:?}", source.path);
            let target = target(
                &action,
                source,
                retained.first().copied(),
                finding.as_ref(),
                &roots,
                &mut reserved,
                &mut mapping,
            )
            .map_err(|e| clean(&format!("{e:#}")));
            match &target {
                Err(e) => lines.push(format!("SKIP {mapping}: {e}")),
                Ok(_) => {
                    eligible.insert(source.path.clone());
                    lines.push(mapping.clone());
                }
            }
            items.push(Item {
                source: source.clone(),
                mapping,
                target,
            });
        }
        if matches!(action, Action::Delete | Action::Hardlink | Action::Symlink) {
            savings = savings.saturating_add(crate::review::savings(group, &eligible));
        }
        groups.push(Batch {
            index,
            hash: group.key.clone(),
            finding,
            retained: retained.into_iter().cloned().collect(),
            items,
        });
    }
    ensure!(
        seen.len() == marked.len(),
        "Selection not in results; rescan"
    );
    lines.insert(
        1,
        format!(
            "{} {}{} · {} selected · {}",
            groups.len(),
            if tool.grouped() { "group" } else { "item" },
            if groups.len() == 1 { "" } else { "s" },
            bytes(logical),
            if publication.is_some() {
                "final size unknown".into()
            } else {
                format!("estimated immediate savings {}", bytes(savings))
            }
        ),
    );
    if reference_consent_pending {
        lines.insert(
            1,
            "REFERENCE LINKS: writes through these links can change originals.".into(),
        );
    }
    Ok(Plan {
        reference_consent_pending,
        lines: lines.into_iter().map(|line| clean(&line)).collect(),
        all_copies,
        evidence: results.evidence,
        sampling,
        risk_accepted: false,
        strict,
        action,
        algorithm,
        roots,
        groups,
    })
}

fn running(stop: &Stop) -> Result<()> {
    ensure!(!stop.load(Ordering::Relaxed), "cancelled");
    Ok(())
}

// Core opens by path. /proc/self/fd pins its input to the regular file we
// opened with O_NOFOLLOW, without a second path traversal or cache lookup.
fn digest(file: &File, algorithm: Algorithm, stop: &Stop) -> Result<String> {
    running(stop)?;
    let entry = DuplicateEntry {
        path: fdpath(file),
        size: file.metadata()?.len(),
        ..Default::default()
    };
    hash_calculation(
        &mut vec![0; 128 * 1024],
        &entry,
        algorithm.into(),
        &Arc::default(),
        stop,
    )
    .map_err(anyhow::Error::msg)?
    .context("cancelled")
}

struct Checked<'a> {
    path: &'a Path,
    file: File,
    dir: File,
    stamp: Stamp,
}
impl Checked<'_> {
    fn check(&self) -> Result<()> {
        let current = directory(parent(self.path))?.metadata()?;
        let pinned = self.dir.metadata()?;
        ensure!(
            (current.dev(), current.ino()) == (pinned.dev(), pinned.ino())
                && Stamp::from_meta(&self.file.metadata()?) == self.stamp
                && Stamp::from_meta(&self.path.symlink_metadata()?) == self.stamp,
            "unstable or replaced: {:?}",
            self.path
        );
        Ok(())
    }
    fn remove(&self) -> Result<()> {
        self.check()?;
        sys::unlinkat(&self.dir, name(self.path), AtFlags::empty())?;
        Ok(())
    }
}

struct Worker {
    progress: Sender<String>,
    report: String,
    evidence: Evidence,
    action: Action,
    sampling: Option<Sampling>,
    roots: Vec<Anchor>,
    algorithm: Algorithm,
    stop: Stop,
    strict: bool,
    verified: HashMap<Id, (Stamp, String)>,
    // Successful prior actions in this batch can legitimately change nlink.
    links: HashMap<Id, u64>,
}
impl Worker {
    fn validate<'a>(&mut self, member: &'a Member, hash: &str) -> Result<Checked<'a>> {
        let path = &member.path;
        absolute(path)?;
        ensure!(path.file_name().is_some(), "invalid member");
        let dir = directory(parent(path))?;
        let file: File = sys::openat(
            &dir,
            name(path),
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY,
            Mode::empty(),
        )?
        .into();
        let m = file.metadata()?;
        let stamp = Stamp::from_meta(&m);
        let expected = &member.stamp;
        ensure!(
            m.is_file()
                && stamp.id == expected.id
                && stamp.size == expected.size
                && stamp.links == *self.links.get(&stamp.id).unwrap_or(&expected.links),
            "identity, type, size or link count changed; review again"
        );
        if self.evidence.tool().media() || !self.evidence.tool().grouped() {
            ensure!(stamp == *expected, "item changed; review again");
            let checked = Checked {
                path,
                file,
                dir,
                stamp,
            };
            if self.strict && self.evidence.tool().media() {
                // Strict review reads each individual in full, but never
                // compares hashes between merely similar items.
                let _ = digest(&checked.file, Algorithm::Blake3, &self.stop)?;
            }
            self.check_regular(&checked)?;
            checked.check()?;
            return Ok(checked);
        }
        let metadata_match = self.evidence.tool().metadata_match();
        if metadata_match {
            ensure!(
                stamp.mtime == expected.mtime
                    && (stamp.ctime == expected.ctime || self.links.contains_key(&stamp.id)),
                "metadata match changed; review again"
            );
        }
        // Core only pairs cached hashes with whole-second mtimes. A stamp
        // becomes trustworthy after the first fresh read within THIS group.
        // Strict mode also re-reads unchanged keepers for each target.
        if self.strict
            || self.sampling.is_some()
            || self
                .verified
                .get(&stamp.id)
                .is_none_or(|(s, _)| s != &stamp)
        {
            let actual = match self.sampling {
                Some(sample) => crate::sampling::digest(&file, &stamp, sample, &self.stop)?
                    .to_hex()
                    .to_string(),
                None => digest(&file, self.algorithm, &self.stop)?,
            };
            ensure!(
                metadata_match || actual == hash,
                "content hash mismatch; rescan without cache"
            );
            let strong = if self.algorithm == Algorithm::Blake3 {
                actual
            } else {
                digest(&file, Algorithm::Blake3, &self.stop)?
            };
            if let Some((_, other)) = self.verified.values().next() {
                ensure!(
                    &strong == other,
                    "Blake3 mismatch: different contents or weak hash collision"
                );
            }
            ensure!(
                Stamp::from_meta(&file.metadata()?) == stamp,
                "changed during validation"
            );
            self.verified.insert(stamp.id, (stamp.clone(), strong));
        }
        let checked = Checked {
            path,
            file,
            dir,
            stamp,
        };
        checked.check()?;
        Ok(checked)
    }

    fn run(&mut self, batch: &Batch, item: &Item, target: Option<&Target>) -> Result<()> {
        if matches!(
            self.evidence,
            Evidence::EmptyFolders | Evidence::InvalidSymlinks
        ) {
            return self.special(batch, &item.source);
        }
        let mut source = self.validate(&item.source, &batch.hash)?;
        let mut keeper = None;
        for member in &batch.retained {
            let checked = self
                .validate(member, &batch.hash)
                .with_context(|| format!("retained original {:?}", member.path))?;
            if keeper.is_none() {
                keeper = Some(checked);
            }
        }
        let keeper = keeper.as_ref();
        writable(parent(source.path), &self.roots)?;
        if let Some(k) = keeper {
            k.check()?;
            if k.stamp.id == source.stamp.id && name(k.path) == name(source.path) {
                let a = k.dir.metadata()?;
                let b = source.dir.metadata()?;
                ensure!(
                    (a.dev(), a.ino()) != (b.dev(), b.ino()),
                    "same directory entry as keeper"
                );
            }
        }
        source.check()?;
        running(&self.stop)?;
        let mut removed = false;
        match self.action {
            Action::CleanExif | Action::Optimize => {
                self.report = modify::publish(
                    &source,
                    target.context("missing destination")?,
                    batch.finding.as_ref().context("missing evidence")?,
                    self,
                )?;
            }
            Action::Rename => {
                let out = target.context("missing correction")?;
                out.anchor.check()?;
                ensure!(out.path.parent() == source.path.parent(), "wrong directory");
                source.check()?;
                running(&self.stop)?;
                sys::renameat_with(
                    &source.dir,
                    name(source.path),
                    &source.dir,
                    name(&out.path),
                    RenameFlags::NOREPLACE,
                )?;
                ensure!(
                    Stamp::read(&out.path)?.id == source.stamp.id,
                    "cannot verify renamed path; inspect destination"
                );
            }
            Action::Delete => {
                source.remove()?;
                removed = true;
            }
            Action::Trash => recycle::put(&source, keeper, &self.roots, &self.stop, || Ok(()))
                .context("unsafe or unavailable trash; no permanent fallback")?,
            Action::Hardlink | Action::Symlink => {
                let k = keeper.context("no keeper")?;
                let hard = matches!(self.action, Action::Hardlink);
                replace(&source, k, hard, &self.stop)?;
                removed = true;
                if hard {
                    self.links.insert(k.stamp.id, k.stamp.links + 1);
                }
            }
            Action::Transfer { copy, .. } => {
                let out = target.context("missing destination")?;
                let strong = self
                    .verified
                    .get(&source.stamp.id)
                    .map_or("", |v| v.1.as_str());
                removed = self.transfer(&mut source, keeper, out, strong, copy)?;
            }
        }
        if removed {
            self.links.insert(source.stamp.id, source.stamp.links - 1);
        }
        Ok(())
    }

    fn transfer(
        &self,
        source: &mut Checked<'_>,
        keeper: Option<&Checked<'_>>,
        target: &Target,
        hash: &str,
        copy: bool,
    ) -> Result<bool> {
        let dest = &target.path;
        let dir = parent(dest);
        target.anchor.check()?;
        writable(dir, &self.roots)?;
        let mut fd = directory(&target.anchor.path)?;
        // Never traverse a late mount hiding an originally missing component.
        ensure!(
            mount(&fd)? == target.anchor.mount,
            "destination mount changed"
        );
        for component in dir.strip_prefix(&target.anchor.path)?.iter() {
            running(&self.stop)?;
            match sys::mkdirat(&fd, component, Mode::from_raw_mode(0o755)) {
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
        let anchor = writable(dir, &self.roots)?;
        let m = fd.metadata()?;
        ensure!(anchor.id == (m.dev(), m.ino()), "destination changed");
        let recheck = |source: &Checked<'_>| -> Result<()> {
            anchor.check()?;
            writable(dir, &self.roots)?;
            if let Some(k) = keeper {
                k.check()?;
            }
            source.check()?;
            running(&self.stop)
        };
        recheck(source)?;
        if !copy && mount(&source.file)? == anchor.mount {
            sys::renameat_with(
                &source.dir,
                name(source.path),
                &fd,
                name(dest),
                RenameFlags::NOREPLACE,
            )?;
            return Ok(false);
        }
        let mut staged = tempfile::Builder::new()
            .prefix(".kijanka-copy-")
            .tempfile_in(fdpath(&fd))?;
        // A sample cannot verify a copy. Hash the bytes already passing through
        // this loop, without a second full read of the source or its keeper.
        let mut copied = (self.sampling.is_some()
            || self.evidence.tool().media()
            || !self.evidence.tool().grouped())
        .then(blake3::Hasher::new);
        let mut buf = vec![0; 128 * 1024];
        loop {
            running(&self.stop)?;
            let n = source.file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            #[cfg(test)]
            if INJECT_FULL.get() {
                return Err(
                    io::Error::from_raw_os_error(rustix::io::Errno::NOSPC.raw_os_error()).into(),
                );
            }
            if let Some(h) = &mut copied {
                h.update(&buf[..n]);
            }
            staged.write_all(&buf[..n])?;
        }
        let full = copied.map(|h| h.finalize().to_hex());
        let hash = full.as_ref().map_or(hash, |h| h.as_str());
        staged
            .as_file()
            .set_permissions(fs::Permissions::from_mode(
                source.file.metadata()?.mode() & 0o777,
            ))?;
        staged.as_file().sync_all()?;
        let expected = Stamp::from_meta(&staged.as_file().metadata()?);
        ensure!(
            expected.size == source.stamp.size
                && digest(staged.as_file(), Algorithm::Blake3, &self.stop)? == hash
                && Stamp::read(staged.path())? == expected,
            "copy verification failed"
        );
        recheck(source)?;
        sys::renameat_with(
            &fd,
            name(staged.path()),
            &fd,
            name(dest),
            RenameFlags::NOREPLACE,
        )?;
        staged.disable_cleanup(true);
        if copy {
            return Ok(false);
        }
        let finish = || -> Result<()> {
            let out = Stamp::read(dest)?;
            ensure!(
                out.id == expected.id
                    && out.size == expected.size
                    && out.links == 1
                    && out.mtime == expected.mtime,
                "published destination changed"
            );
            ensure!(
                digest(staged.as_file(), Algorithm::Blake3, &self.stop)? == hash
                    && Stamp::read(dest)? == out,
                "destination hash mismatch"
            );
            File::open(fdpath(&fd))?.sync_all()?;
            recheck(source)?;
            ensure!(
                Stamp::read(dest)? == out,
                "destination changed before source removal"
            );
            source.remove()
        };
        finish().context(
            "destination published; source removal not confirmed, possible remaining duplicate",
        )?;
        Ok(true)
    }
}

fn replace(source: &Checked<'_>, keeper: &Checked<'_>, hard: bool, stop: &Stop) -> Result<()> {
    let mut staged =
        tempfile::Builder::new()
            .prefix(".kijanka-link-")
            .make_in(fdpath(&source.dir), |path| {
                if hard {
                    sys::linkat(
                        &keeper.dir,
                        name(keeper.path),
                        &source.dir,
                        name(path),
                        AtFlags::empty(),
                    )
                    .map_err(io::Error::from)
                } else {
                    symlink(keeper.path, path)
                }
            })?;
    // Creating a hardlink changes the keeper's ctime and link count.
    let check_keeper = || -> Result<()> {
        if hard {
            let now = Stamp::read(keeper.path)?;
            ensure!(
                now.id == keeper.stamp.id
                    && now.links == keeper.stamp.links + 1
                    && now.size == keeper.stamp.size
                    && now.mtime == keeper.stamp.mtime
                    && Stamp::read(staged.path())? == now,
                "keeper changed while linking"
            );
        } else {
            keeper.check()?;
            ensure!(
                fs::read_link(staged.path())? == keeper.path,
                "staged link changed"
            );
        }
        Ok(())
    };
    check_keeper()?;
    source.check()?;
    running(stop)?;
    #[cfg(test)]
    inject_link_failure(LinkFailure::Staged)?;
    // After exchange the temporary name holds the original. Never let a
    // destructor remove it if the syscall outcome or a post-check is uncertain.
    staged.disable_cleanup(true);
    let temp = name(staged.path());
    let recovery = parent(source.path).join(temp);
    let result = || -> Result<()> {
        // Simulate the staged link disappearing at the syscall boundary;
        // the real exchange must then fail without touching the original.
        #[cfg(test)]
        if LINK_FAILURE.get() == Some(LinkFailure::Exchange) {
            LINK_FAILURE.set(None);
            sys::unlinkat(&source.dir, temp, AtFlags::empty())?;
        }
        sys::renameat_with(
            &source.dir,
            temp,
            &source.dir,
            name(source.path),
            RenameFlags::EXCHANGE,
        )?;
        #[cfg(test)]
        inject_link_failure(LinkFailure::Exchanged)?;
        let old = Stamp::read(staged.path())?;
        ensure!(
            old.id == source.stamp.id
                && old.size == source.stamp.size
                && old.mtime == source.stamp.mtime
                && old.links == source.stamp.links,
            "unexpected displaced original"
        );
        ensure!(
            Stamp::from_meta(&fs::metadata(source.path)?).id == keeper.stamp.id
                && Stamp::read(keeper.path)?.id == keeper.stamp.id,
            "link no longer resolves to keeper"
        );
        sys::unlinkat(&source.dir, temp, AtFlags::empty())?;
        Ok(())
    };
    result().with_context(|| {
        format!("replacement incomplete; inspect source and recovery path {recovery:?}")
    })
}

/// Keyed by the frozen scan's group IDs, not by report text or view order.
/// Absent = untouched, None = uncertain, Some = surviving scan paths.
#[derive(Default)]
pub struct Execution {
    pub lines: Vec<String>,
    pub completed: HashSet<PathBuf>,
    pub updates: HashMap<usize, Option<Vec<Member>>>,
}

impl Worker {
    fn survivors(&self, batch: &Batch, completed: &HashSet<PathBuf>) -> Result<Vec<Member>> {
        let mut files = Vec::new();
        for f in batch
            .retained
            .iter()
            .chain(batch.items.iter().map(|i| &i.source))
        {
            let mut expected = &f.stamp;
            if completed.contains(&f.path) {
                match self.action {
                    Action::CleanExif | Action::Optimize
                        if self.evidence.replacement() == Some(false) => {}
                    Action::Transfer { copy: true, .. } => (),
                    Action::Hardlink => expected = &batch.retained[0].stamp,
                    _ => continue, // no longer a regular duplicate at this path
                }
            }
            // Never bless an unexpected replacement with a new scan stamp.
            let stamp = crate::scan::checked_stamp(&f.path)?;
            ensure!(
                stamp.id == expected.id
                    && stamp.size == expected.size
                    && stamp.mtime == expected.mtime
                    && stamp.links == *self.links.get(&stamp.id).unwrap_or(&expected.links)
                    && (stamp.ctime == expected.ctime || self.links.contains_key(&stamp.id)),
                "unexpected change to {:?}",
                f.path
            );
            files.push(Member {
                path: f.path.clone(),
                stamp,
                reference: f.reference,
            });
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }
}

pub fn execute(plan: Plan, stop: Stop, progress: Sender<String>) -> Vec<String> {
    execute_with_updates(plan, stop, progress).lines
}

pub fn execute_with_updates(plan: Plan, stop: Stop, progress: Sender<String>) -> Execution {
    let mut result = Execution::default();
    let report = &mut result.lines;
    if plan.requires_reference_consent() {
        report.push("Cancelled: linking to protected references was not approved".into());
        return result;
    }
    if plan.requires_media_consent() {
        report.push("Cancelled: unique-media risk was not accepted".into());
        return result;
    }
    if plan.requires_sample_consent() {
        report.push("Cancelled: sampled match risk was not accepted".into());
        return result;
    }
    let mut worker = Worker {
        progress: progress.clone(),
        report: String::new(),
        sampling: plan.sampling,
        evidence: plan.evidence,
        action: plan.action,
        algorithm: plan.algorithm,
        strict: plan.strict,
        verified: HashMap::new(),
        roots: plan.roots,
        stop,
        links: HashMap::new(),
    };
    let total: usize = plan.groups.iter().map(|g| g.items.len()).sum();
    let mut started = 0;
    for batch in &plan.groups {
        worker.verified.clear();
        // No scan digest for name/size groups: establish full equivalence of
        // every member before touching even the first path in that group.
        if plan.evidence.tool().grouped()
            && (batch.retained.is_empty() || plan.evidence.tool().metadata_match())
            && !worker.stop.load(Ordering::Relaxed)
            && let Err(e) = batch
                .items
                .iter()
                .map(|i| &i.source)
                .chain(&batch.retained)
                .try_for_each(|f| worker.validate(f, &batch.hash).map(drop))
        {
            for i in &batch.items {
                report.push(clean(&format!(
                    "SKIP {}: group validation failed: {e:#}",
                    i.mapping
                )));
            }
            started += batch.items.len();
            result.updates.insert(batch.index, None);
            continue;
        }
        let mut uncertain = false;
        let mut changed = false;
        for item in &batch.items {
            if worker.stop.load(Ordering::Relaxed) {
                break;
            }
            started += 1;
            let _ = progress.try_send(clean(&format!("{started}/{total} {}", item.mapping)));
            let line = match &item.target {
                Err(reason) => format!("SKIP {}: {reason}", item.mapping),
                Ok(target) => match worker.run(batch, item, target.as_ref()) {
                    Ok(()) => {
                        result.completed.insert(item.source.path.clone());
                        changed = true;
                        format!("OK {}{}", std::mem::take(&mut worker.report), item.mapping)
                    }
                    Err(e) => {
                        uncertain = true;
                        if worker.stop.load(Ordering::Relaxed) {
                            format!("Cancelled · FAILED {}: {e:#}", item.mapping)
                        } else {
                            format!("FAILED {}: {e:#}", item.mapping)
                        }
                    }
                },
            };
            report.push(clean(&line));
        }
        if uncertain {
            result.updates.insert(batch.index, None);
        } else if changed {
            let update = worker.survivors(batch, &result.completed).map_err(|e| {
                report.push(clean(&format!("Group {}: {e:#}", batch.index + 1)));
            });
            result.updates.insert(batch.index, update.ok());
        }
        if worker.stop.load(Ordering::Relaxed) {
            break;
        }
    }
    if started < total {
        report.push(format!("Cancelled; {} not started", total - started));
    }
    result
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq)]
enum LinkFailure {
    Staged,
    Exchange,
    Exchanged,
}

#[cfg(test)]
thread_local! {
    static INJECT_FULL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LINK_FAILURE: std::cell::Cell<Option<LinkFailure>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn inject_link_failure(at: LinkFailure) -> Result<()> {
    if LINK_FAILURE.get() == Some(at) {
        LINK_FAILURE.set(None);
        bail!("injected link failure");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Group;
    use tempfile::{TempDir, tempdir};

    struct Fixture {
        dir: TempDir,
        results: Results,
        paths: Vec<PathBuf>,
    }
    impl Fixture {
        fn new() -> Self {
            let dir = tempdir().unwrap();
            let paths: Vec<_> = ["a/pic.jpg", "b/pic.jpg", "ref/keep"]
                .iter()
                .map(|n| dir.path().join(n))
                .collect();
            for path in &paths {
                fs::create_dir(parent(path)).unwrap();
                fs::write(path, b"fixture").unwrap();
            }
            let files = paths
                .iter()
                .map(|path| Member {
                    path: path.clone(),
                    stamp: Stamp::read(path).unwrap(),
                    reference: path == &paths[2],
                })
                .collect();
            let hash = digest(
                &File::open(&paths[0]).unwrap(),
                Algorithm::Blake3,
                &Arc::default(),
            )
            .unwrap();
            let results = Results {
                groups: vec![Group { key: hash, files }],
                references: vec![parent(&paths[2]).into()],
                ..Default::default()
            };
            Self {
                dir,
                results,
                paths,
            }
        }
        fn plan(&self, action: Action, n: usize) -> Plan {
            plan(
                &self.results,
                &self.paths[..n].iter().cloned().collect(),
                &HashMap::from([(0, self.paths[2].clone())]),
                action,
                false,
            )
            .unwrap()
        }
        fn out(&self) -> PathBuf {
            self.dir.path().join("out")
        }
    }
    fn transfer(dest: PathBuf, copy: bool, preserve: bool) -> Action {
        Action::Transfer {
            dest,
            copy,
            preserve,
            rename: true,
        }
    }
    fn run(plan: Plan) -> Vec<String> {
        execute(plan, Arc::default(), crossbeam_channel::bounded(0).0)
    }
    fn success(plan: Plan) {
        let report = run(plan);
        assert!(
            !report.is_empty() && report.iter().all(|s| s.starts_with("OK")),
            "{report:?}"
        );
    }
    #[test]
    fn nested_reference_mount_alias() {
        let mounts=b"1 0 8:0 / / rw - ext4 root rw\n2 1 8:1 /photos /ref/archive rw - ext4 archive rw\n3 1 8:1 / /elsewhere rw - ext4 archive rw\n";
        let here = Anchor {
            path: "/elsewhere".into(),
            id: (sys::makedev(8, 1), 2),
            mount: 3,
        };
        let root = Anchor {
            path: "/ref".into(),
            id: (sys::makedev(8, 0), 3),
            mount: 1,
        };
        assert!(check_alias(&here, Path::new("/elsewhere/photos/work"), &root, mounts).is_err());
        check_alias(&here, Path::new("/elsewhere/pictures"), &root, mounts).unwrap();
    }
    #[test]
    fn links_and_keeper_choice() {
        for action in [Action::Symlink, Action::Hardlink] {
            let f = Fixture::new();
            let original = Stamp::read(&f.paths[2]).unwrap();
            let blocked = f.plan(action.clone(), 2);
            assert!(blocked.requires_reference_consent());
            assert!(run(blocked)[0].contains("not approved"));
            for member in &f.results.groups[0].files {
                assert_eq!(Stamp::read(&member.path).unwrap(), member.stamp);
            }
            let mut allowed = f.plan(action.clone(), 2);
            allowed.accept_reference_links();
            success(allowed);
            for path in &f.paths[..2] {
                if matches!(action, Action::Hardlink) {
                    assert_eq!(Stamp::read(path).unwrap().id, original.id);
                } else {
                    assert_eq!(fs::read_link(path).unwrap(), f.paths[2]);
                }
            }
            assert_eq!(fs::read(&f.paths[2]).unwrap(), b"fixture");
        }
        let f = Fixture::new();
        let p = plan(
            &f.results,
            &HashSet::from([f.paths[0].clone()]),
            &HashMap::from([(0, f.paths[1].clone())]),
            Action::Symlink,
            true,
        )
        .unwrap();
        success(p);
        assert_eq!(fs::read_link(&f.paths[0]).unwrap(), f.paths[1]);
    }
    #[test]
    fn reference_alias_requires_independent_consent() {
        let mut f = Fixture::new();
        fs::remove_file(&f.paths[1]).unwrap();
        fs::hard_link(&f.paths[2], &f.paths[1]).unwrap();
        for m in &mut f.results.groups[0].files {
            m.stamp = Stamp::read(&m.path).unwrap();
        }
        f.results.evidence = Evidence::Sampled(Sampling::default());
        let mut p = plan(
            &f.results,
            &HashSet::from([f.paths[0].clone()]),
            &HashMap::from([(0, f.paths[1].clone())]),
            Action::Symlink,
            false,
        )
        .unwrap();
        assert!(p.requires_sample_consent() && p.requires_reference_consent());
        p.accept_sample_risk();
        assert!(run(p)[0].contains("not approved"));
        assert!(!f.paths[0].is_symlink());
    }

    #[test]
    fn aliases_count_once_and_unlink_only_selected() {
        let mut f = Fixture::new();
        fs::remove_file(&f.paths[1]).unwrap();
        fs::hard_link(&f.paths[0], &f.paths[1]).unwrap();
        for m in &mut f.results.groups[0].files {
            m.stamp = Stamp::read(&m.path).unwrap();
        }
        let one = f.plan(Action::Delete, 1);
        assert!(one.lines[1].contains("savings 0.0 B"));
        let both = f.plan(Action::Delete, 2);
        assert!(both.lines[1].contains("savings 7.0 B"));
        success(both);
        assert!(f.paths[2].is_file());
        assert!(!f.paths[0].exists() && !f.paths[1].exists());
    }
    #[test]
    fn stale_cache_and_substitutions() {
        for idx in [0, 2] {
            let mut f = Fixture::new();
            fs::write(&f.paths[idx], b"changed").unwrap();
            // Exactly matching evidence, but an obsolete Core cache entry.
            f.results.groups[0].files[idx].stamp = Stamp::read(&f.paths[idx]).unwrap();
            assert!(run(f.plan(Action::Delete, 1))[0].contains("hash mismatch"));
            assert!(f.paths[0].exists());
            let f = Fixture::new();
            let p = f.plan(Action::Delete, 1);
            let old = f.dir.path().join("old");
            fs::rename(&f.paths[idx], &old).unwrap();
            fs::copy(&old, &f.paths[idx]).unwrap();
            assert!(run(p)[0].contains("identity"));
            assert!(f.paths[0].exists());
            let f = Fixture::new();
            let mut p = f.plan(Action::Hardlink, 1);
            p.accept_reference_links();
            fs::remove_file(&f.paths[idx]).unwrap();
            symlink(&f.paths[1], &f.paths[idx]).unwrap();
            assert!(run(p)[0].starts_with("FAILED"));
            assert!(f.paths[idx].is_symlink());
        }
    }
    #[test]
    fn disk_full_keeps_source_and_does_not_publish_partial_file() {
        let f = Fixture::new();
        let plan = f.plan(transfer(f.out(), true, false), 1);
        INJECT_FULL.set(true);
        let report = run(plan);
        INJECT_FULL.set(false);
        assert!(
            report[0].starts_with("FAILED") && report[0].contains("os error 28"),
            "{report:?}"
        );
        assert_eq!(fs::read_dir(f.out()).unwrap().count(), 0);
        assert_eq!(fs::read(&f.paths[0]).unwrap(), b"fixture");
    }
    #[test]
    fn crc_collision_cannot_authorize_deletion() {
        let mut f = Fixture::new();
        f.results.evidence = Evidence::Hash(Algorithm::Crc32);
        let group = &mut f.results.groups[0];
        for (i, m) in group.files.iter_mut().enumerate() {
            fs::write(&m.path, if i == 0 { b"plumless" } else { b"buckeroo" }).unwrap();
            m.stamp = Stamp::read(&m.path).unwrap();
            let crc = digest(
                &File::open(&m.path).unwrap(),
                Algorithm::Crc32,
                &Arc::default(),
            )
            .unwrap();
            if i == 0 {
                group.key = crc;
            } else {
                assert_eq!(crc, group.key);
            }
        }
        assert!(run(f.plan(Action::Delete, 1))[0].contains("Blake3 mismatch"));
        assert_eq!(fs::read(&f.paths[0]).unwrap(), b"plumless");
    }
    #[test]
    fn copy_conflicts_and_no_clobber() {
        let f = Fixture::new();
        fs::create_dir(f.out()).unwrap();
        symlink("missing", f.out().join("pic.jpg")).unwrap();
        let p = f.plan(transfer(f.out(), true, false), 2);
        let late = f.out().join("pic(1).jpg");
        fs::write(&late, b"unrelated").unwrap();
        let report = run(p);
        assert!(
            report[0].starts_with("FAILED") && report[1].starts_with("OK"),
            "{report:?}"
        );
        assert_eq!(fs::read(late).unwrap(), b"unrelated");
        assert_eq!(fs::read(f.out().join("pic(2).jpg")).unwrap(), b"fixture");
        assert!(f.paths.iter().all(|p| p.is_file()));
        let p = f.plan(
            Action::Transfer {
                dest: f.out(),
                copy: false,
                preserve: false,
                rename: false,
            },
            1,
        );
        assert!(run(p)[0].contains("conflict"));
        assert!(f.out().join("pic.jpg").is_symlink());
    }
    #[test]
    fn move_preserving_directories_and_cross_device() {
        let f = Fixture::new();
        let original = Stamp::read(&f.paths[0]).unwrap();
        success(f.plan(transfer(f.out(), false, true), 1));
        assert!(!f.paths[0].exists());
        assert_eq!(
            Stamp::read(&f.out().join(f.paths[0].strip_prefix("/").unwrap()))
                .unwrap()
                .id,
            original.id
        );
        let f = Fixture::new();
        let Ok(dest) = tempfile::tempdir_in("/dev/shm") else {
            return;
        };
        if fs::metadata(dest.path()).unwrap().dev() == fs::metadata(&f.paths[0]).unwrap().dev() {
            return;
        }
        success(f.plan(transfer(dest.path().into(), false, false), 1));
        assert!(!f.paths[0].exists());
        assert_eq!(fs::read(dest.path().join("pic.jpg")).unwrap(), b"fixture");
    }
    #[test]
    fn references_and_late_directory_alias() {
        let f = Fixture::new();
        let protected = parent(&f.paths[2]);
        assert!(run(f.plan(transfer(protected.into(), false, false), 1))[0].contains("protected"));
        let p = f.plan(transfer(f.out(), true, false), 1);
        symlink(protected, f.out()).unwrap();
        assert!(run(p)[0].starts_with("FAILED"));
        assert!(run(f.plan(transfer(f.out(), false, false), 1))[0].starts_with("SKIP"));
        assert!(!protected.join("pic.jpg").exists());
        assert!(f.paths[0].is_file());
    }
    #[test]
    fn all_copy_warning_and_cancel() {
        let mut f = Fixture::new();
        f.results.references.clear();
        f.results.groups[0].files[2].reference = false;
        let marked = f.paths.iter().cloned().collect();
        assert!(plan(&f.results, &marked, &HashMap::new(), Action::Symlink, false).is_err());
        let p = plan(&f.results, &marked, &HashMap::new(), Action::Delete, true).unwrap();
        assert!(p.all_copies);
        let report = execute(
            p,
            Arc::new(AtomicBool::new(true)),
            crossbeam_channel::unbounded().0,
        );
        assert!(report[0].contains("Cancelled"));
        assert!(f.paths.iter().all(|p| p.is_file()));
    }
    #[test]
    fn strict_same_mtime_and_partial_batch() {
        let f = Fixture::new();
        let p = plan(
            &f.results,
            &f.paths[..2].iter().cloned().collect(),
            &HashMap::from([(0, f.paths[2].clone())]),
            Action::Delete,
            true,
        )
        .unwrap();
        let file = File::options().write(true).open(&f.paths[0]).unwrap();
        let time = file.metadata().unwrap().modified().unwrap();
        fs::write(&f.paths[0], b"changed").unwrap();
        file.set_modified(time).unwrap();
        let report = run(p);
        assert!(report[0].contains("hash mismatch") && report[1].starts_with("OK"));
        assert_eq!(fs::read(&f.paths[0]).unwrap(), b"changed");
        assert!(!f.paths[1].exists());
    }

    #[test]
    fn link_failure_preserves_displaced_file_and_invalidates_group() {
        for action in [Action::Symlink, Action::Hardlink] {
            for at in [
                LinkFailure::Staged,
                LinkFailure::Exchange,
                LinkFailure::Exchanged,
            ] {
                let f = Fixture::new();
                let original = Stamp::read(&f.paths[0]).unwrap().id;
                let keeper = Stamp::read(&f.paths[2]).unwrap().id;
                LINK_FAILURE.set(Some(at));
                let mut approved = f.plan(action.clone(), 1);
                approved.accept_reference_links();
                let outcome = execute_with_updates(
                    approved,
                    Arc::default(),
                    crossbeam_channel::unbounded().0,
                );
                if at == LinkFailure::Exchange {
                    assert!(outcome.lines[0].contains("replacement incomplete"));
                    assert!(outcome.lines[0].contains("os error 2"));
                } else {
                    assert!(outcome.lines[0].contains("injected link failure"));
                }
                assert!(outcome.updates[&0].is_none());
                let mut entries = fs::read_dir(parent(&f.paths[0]))
                    .unwrap()
                    .map(|r| r.unwrap().path())
                    .filter(|p| p != &f.paths[0]);
                let recovery = if at == LinkFailure::Exchanged {
                    let path = entries.next().unwrap();
                    assert!(name(&path).to_str().unwrap().starts_with(".kijanka-link-"));
                    assert!(outcome.lines[0].contains(path.to_str().unwrap()));
                    assert_eq!(fs::metadata(&f.paths[0]).unwrap().ino(), keeper.1);
                    path
                } else {
                    f.paths[0].clone()
                };
                assert!(entries.next().is_none());
                assert_eq!(Stamp::read(&recovery).unwrap().id, original);
                assert_eq!(fs::read(&recovery).unwrap(), b"fixture");
                assert_eq!(fs::read(&f.paths[2]).unwrap(), b"fixture");
            }
        }
    }

    #[test]
    fn denied_staging_preserves_original() {
        let f = Fixture::new();
        let dir = parent(&f.paths[0]);
        let mut plan = f.plan(Action::Symlink, 1);
        plan.accept_reference_links();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o500)).unwrap();
        let denied = rustix::fs::access(dir, rustix::fs::Access::WRITE_OK).is_err();
        if denied {
            let report = run(plan);
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
            assert!(report[0].starts_with("FAILED"));
            assert_eq!(
                Stamp::read(&f.paths[0]).unwrap(),
                f.results.groups[0].files[0].stamp
            );
        } else {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }

    #[test]
    fn isolated_trash() {
        // Isolate process-global XDG settings from parallel tests.
        if std::env::var_os("KIJANKA_TEST_TRASH").is_none() {
            let root = tempdir().unwrap();
            for fail in [false, true] {
                let data = root.path().join(if fail { "file" } else { "data" });
                if fail {
                    fs::write(&data, b"not a directory").unwrap();
                }
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "actions::tests::isolated_trash"])
                    .env("KIJANKA_TEST_TRASH", if fail { "fail" } else { "success" })
                    .env("XDG_DATA_HOME", data)
                    .env("HOME", root.path())
                    .env("TMPDIR", root.path())
                    .status()
                    .unwrap();
                assert!(status.success());
            }
            return;
        }
        let f = Fixture::new();
        if std::env::var("KIJANKA_TEST_TRASH").unwrap() == "fail" {
            assert!(run(f.plan(Action::Trash, 1))[0].contains("unavailable"));
            assert!(f.paths[0].exists());
        } else {
            success(f.plan(Action::Trash, 1));
            assert!(!f.paths[0].exists());
            let data = PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap());
            assert_eq!(
                fs::read(data.join("Trash/files/pic.jpg")).unwrap(),
                b"fixture"
            );
            assert!(data.join("Trash/info/pic.jpg.trashinfo").is_file());
        }
    }
}
