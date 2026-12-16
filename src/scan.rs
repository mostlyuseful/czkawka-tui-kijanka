//! Core always traverses. Sampling uses its size candidates, never the full-hash pipeline.
mod filesystem;
mod inspection;
mod media;
mod modify;
use crate::model::{Evidence, Group, Member, Profile, Results, Stamp, Tool, bytes, clean, show};
use crate::sampling::Cache;
use anyhow::{Context, Result, bail, ensure};
use crossbeam_channel::{Sender, unbounded};
use czkawka_core::{
    common::{
        config_cache_path::{get_config_cache_path, set_config_cache_path},
        model::CheckingMethod,
        progress_data::{DuplicateStage, ProgressData, ToolStage},
        tool_data::{CommonData, DeleteMethod},
        traits::Search,
    },
    tools::duplicate::{
        DuplicateEntry, DuplicateFinder, DuplicateFinderParameters, core::get_duplicate_cache_file,
    },
};
pub(crate) use filesystem::{empty_tree, invalid_link};
pub use inspection::check_worker;
use rayon::prelude::*;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

// Core's path setter can only run once. Don't share or truncate another
// frontend's cache via a process-wide Czkawka override.
static CACHE: LazyLock<Result<(PathBuf, (u64, u64))>> = LazyLock::new(|| {
    let status = set_config_cache_path("kijanka", "kijanka");
    ensure!(status.warnings.is_empty(), "{}", status.warnings.join("; "));
    let dir = get_config_cache_path()
        .context("missing cache location")?
        .cache_folder;
    let m = dir
        .symlink_metadata()
        .context("cannot resolve cache directory")?;
    Ok((dir, (m.dev(), m.ino())))
});

fn under(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| path.starts_with(root))
}

fn normalize(paths: &mut Vec<PathBuf>, recursive: bool) {
    paths.sort();
    paths.dedup();
    if recursive {
        // Sorted path components keep every subtree contiguous.
        paths.dedup_by(|child, ancestor| child.starts_with(ancestor));
    }
}

fn roots(role: &str, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    paths
        .iter()
        .map(|path| {
            ensure!(!path.as_os_str().is_empty(), "Empty {role} directory");
            let resolved = path
                .canonicalize()
                .with_context(|| format!("Invalid {role} directory {}", show(path)))?;
            fs::read_dir(&resolved)
                .with_context(|| format!("Cannot open {role} directory {}", show(path)))?;
            Ok(resolved)
        })
        .collect()
}

pub(crate) fn check_cache_permissions(path: &Path, m: &fs::Metadata) -> Result<()> {
    ensure!(
        m.is_dir() && m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o777 == 0o700,
        "unsafe cache directory {}: expected current user ownership and mode 0700",
        show(path)
    );
    Ok(())
}

fn private_cache_dir(path: &Path, protected: &[PathBuf]) -> Result<fs::Metadata> {
    crate::actions::check_storage(path, protected)?;
    // Set the mode at mkdir, never chmod an existing (possibly shared) directory.
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    crate::actions::check_storage(path, protected)?;
    let m = path.symlink_metadata()?;
    check_cache_permissions(path, &m)?;
    Ok(m)
}

fn cache_dir(profile: &Profile, protected: &[PathBuf]) -> Result<PathBuf> {
    for key in ["CZKAWKA_CACHE_PATH", "CZKAWKA_CONFIG_PATH"] {
        ensure!(
            std::env::var_os(key).is_none_or(|v| v.is_empty()),
            "unset {key} to use Kijanka's private cache"
        );
    }
    // Pre-create the private directory before Core can use create_dir_all.
    // Core opens the original (not canonicalized) path on each save.
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let location = |variable: &str, default: &str| -> Result<PathBuf> {
        let base = std::env::var_os(variable)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.as_ref().map(|h| h.join(default)))
            .context("missing XDG base")?;
        Ok(base.join("kijanka"))
    };
    crate::actions::check_storage(&location("XDG_CONFIG_HOME", ".config")?, protected)?;
    let expected = location("XDG_CACHE_HOME", ".cache")?;
    let m = private_cache_dir(&expected, protected)?;
    let (dir, identity) = CACHE.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
    ensure!(
        dir == &expected && (m.dev(), m.ino()) == *identity,
        "cache directory was replaced"
    );
    if matches!(profile.tool, Tool::SimilarVideos | Tool::VideoOptimizer) {
        check_thumbnail_storage(dir, protected)?;
    }
    if profile.tool == Tool::Sampled {
        return Ok(dir.clone());
    }
    // Core opens these with truncate and follows symlinks. Never let a
    // pre-existing link redirect writes into scanned or protected data.
    let mut names = vec!["cleaning_timestamps.json".to_string()];
    for name in media::cache_files(profile) {
        names.push(name.replace(".bin", ".json"));
        names.push(name);
    }
    for pre in [false, true] {
        let name = get_duplicate_cache_file(profile.algorithm.into(), pre);
        names.push(name.replace(".bin", ".json"));
        names.push(name);
    }
    for name in names {
        let file = dir.join(name);
        match fs::symlink_metadata(&file) {
            Ok(m) => {
                ensure!(
                    m.is_file() && m.nlink() == 1,
                    "unsafe cache file {}",
                    show(&file)
                );
                fs::File::open(&file).with_context(|| format!("cannot read {}", show(&file)))?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => bail!("{}: {e}", show(&file)),
        }
    }
    Ok(dir.clone())
}

// Core refreshes the mtime of existing thumbnail files even when new
// thumbnail generation is off. Do not let that write follow a link.
fn check_thumbnail_storage(dir: &Path, protected: &[PathBuf]) -> Result<()> {
    let path = dir.join(czkawka_core::common::video_utils::VIDEO_THUMBNAILS_SUBFOLDER);
    private_cache_dir(&path, protected)?;
    for entry in fs::read_dir(&path)? {
        let item = entry?;
        let metadata = fs::symlink_metadata(item.path())?;
        ensure!(
            metadata.is_file() && metadata.nlink() == 1,
            "unsafe thumbnail cache entry {}",
            show(&item.path())
        );
    }
    Ok(())
}

/// The review includes native identities, not just escaped display paths.
/// Rebuild it in the scan worker rather than trusting a stale path resolution.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Preflight {
    pub lines: Vec<String>,
    roots: Vec<(PathBuf, u64, u64)>,
}

pub fn preflight(profile: &Profile) -> Result<Preflight> {
    Ok(prepare(profile, &mut Results::default())?.review)
}

struct Prepared {
    review: Preflight,
    cache: bool,
    included: Vec<PathBuf>,
    excluded: Vec<PathBuf>,
    sample_cache: Option<PathBuf>,
}
fn prepare(p: &Profile, result: &mut Results) -> Result<Prepared> {
    p.sample.validate()?;
    p.filesystem.validate()?;
    p.image.validate()?;
    p.video.validate()?;
    p.music.validate()?;
    p.optimize.validate()?;
    let recursive = p.recursive || p.tool == Tool::EmptyFolders;
    ensure!(
        p.min >= 1 && p.min <= p.max,
        "Core requires 1 ≤ minimum size ≤ maximum size"
    );
    for ext in p.extensions.iter().chain(&p.exclude_extensions) {
        ensure!(
            !ext.trim().trim_start_matches('.').is_empty(),
            "Empty extension"
        );
    }
    ensure!(
        p.exclude_patterns.iter().all(|s| !s.trim().is_empty()),
        "Empty exclusion pattern"
    );
    let mut included = roots("included", &p.include)?;
    let mut excluded = roots("excluded", &p.exclude)?;
    let mut refs = roots("reference", &p.reference)?;
    let mut review = Preflight::default();
    review.lines.push(format!(
        "Tool: {} · {}",
        p.tool.label(),
        p.evidence().label()
    ));
    let mut notices = Vec::new();
    for (role, requested, resolved) in [
        ("Include", &p.include, &included),
        ("Reference", &p.reference, &refs),
        ("Exclude", &p.exclude, &excluded),
    ] {
        for (src, path) in requested.iter().zip(resolved) {
            let meta = path.metadata()?;
            review.roots.push((path.clone(), meta.dev(), meta.ino()));
            if src != path {
                notices.push(format!("Resolved {role} {} → {}", show(src), show(path)));
            }
        }
    }
    let mut compact = |paths: &mut Vec<PathBuf>, nested, role| {
        let before = paths.clone();
        normalize(paths, nested);
        let mut seen = std::collections::HashSet::new();
        for path in before {
            if paths.binary_search(&path).is_err() || !seen.insert(path.clone()) {
                notices.push(format!("Redundant {role} (covered): {}", show(&path)));
            }
        }
    };
    let collapse = recursive && !p.one_fs;
    compact(&mut excluded, true, "exclude");
    compact(&mut included, collapse, "include");
    compact(&mut refs, collapse, "reference");
    // Exclusions suppress traversal, not destination protection: even an
    // excluded reference must remain read-only during a later move/copy.
    let mut active_refs = refs.clone();
    active_refs.retain(|r| {
        if under(r, &excluded) {
            notices.push(format!("Excluded reference (still protected): {}", show(r)));
            false
        } else {
            true
        }
    });
    ensure!(
        !p.tool.grouped() || refs.is_empty() || !active_refs.is_empty(),
        "All references are excluded; adjust exclusions or remove reference mode"
    );
    if refs.len() != active_refs.len() {
        result
            .warnings
            .push("Excluded subtrees take precedence over overlapping references".into());
    }
    let before = included.len();
    included.retain(|r| {
        let reason = if under(r, &excluded) {
            "excluded"
        } else if under(r, &refs) {
            "reference"
        } else {
            return true;
        };
        notices.push(format!("Ignored include ({reason}): {}", show(r)));
        false
    });
    ensure!(
        !included.is_empty(),
        "Add an included directory outside exclusions and references"
    );
    if included.len() != before {
        result
            .warnings
            .push("Ignored included roots covered by exclusions or reference protection".into());
    }
    review
        .lines
        .push("Precedence: exclude > reference > include".into());
    for r in &included {
        review.lines.push(format!("Include   {}", show(r)));
    }
    for r in &active_refs {
        review.lines.push(format!("Reference {}", show(r)));
        if under(r, &included) {
            notices.push(format!("Read-only inside include: {}", show(r)));
        }
    }
    for r in &excluded {
        review.lines.push(format!("Exclude   {}", show(r)));
    }
    review.lines.extend(notices);
    if p.one_fs {
        review
            .lines
            .push("One filesystem: Core allows devices of ALL starting roots.".into());
    }
    if !recursive {
        review
            .lines
            .push("Not recursive: direct files of each starting root only.".into());
    }
    if !refs.is_empty() {
        review.lines.push(
            if p.tool.grouped() {
                "Only groups with a reference and an ordinary copy are shown."
            } else {
                "References are protected and excluded from this search."
            }
            .into(),
        );
    }
    if p.tool == Tool::Temporary {
        review.lines.push(clean(&format!(
            "Suffixes: {}",
            p.filesystem.suffixes.join(", ")
        )));
    }
    if p.tool == Tool::EmptyFolders {
        review
            .lines
            .push("Always recursive · scan roots themselves are never removed".into());
    }
    if let Evidence::Sampled(sample) = p.evidence() {
        review
            .lines
            .push(format!("{} · differences may be missed", sample.label()));
    }
    // Keep explicit nested traversal roots in nonrecursive/one-filesystem mode.
    // The latter uses Core's set of devices across all starting directories.
    if p.tool.grouped() {
        included.extend(active_refs);
    } else {
        excluded.extend(active_refs);
        normalize(&mut excluded, true);
    }
    normalize(&mut included, collapse);
    normalize(&mut refs, true);
    result.references = refs;
    let mut sample_cache = None;
    if let Some(replace) = p.evidence().replacement() {
        if p.tool == Tool::ExifRemoval {
            review.lines.push(if p.ignored_tags.is_empty() {
                "All eligible EXIF tags · removing Orientation can affect display".into()
            } else {
                clean(&format!(
                    "Keep EXIF names (case-sensitive): {}",
                    p.ignored_tags.join(", ")
                ))
            });
        } else {
            review.lines.push(
                "Video optimization requires host ffmpeg + ffprobe and a working encoder".into(),
            );
        }
        review.lines.push(if replace {
            "REPLACE originals after review and validation · keep backups".into()
        } else {
            "Write new files alongside originals · never overwrite conflicts".into()
        });
    }
    let video = matches!(p.tool, Tool::SimilarVideos | Tool::VideoOptimizer);
    let cache = (p.tool.media()
        || matches!(p.tool, Tool::Hash | Tool::Sampled | Tool::VideoOptimizer))
        && (p.cache || video)
        && match cache_dir(p, &result.references) {
            Ok(dir) => {
                ensure!(
                    !included.iter().any(|r| r.starts_with(&dir)),
                    "Disable cache to scan the cache directory"
                );
                if p.tool == Tool::Sampled {
                    sample_cache = Some(dir.clone());
                }
                if under(&dir, &included) && !under(&dir, &excluded) {
                    review
                        .lines
                        .push(format!("Exclude   {} (cache)", show(&dir)));
                }
                excluded.push(dir);
                !matches!(p.tool, Tool::Sampled | Tool::VideoOptimizer) && p.cache
            }
            Err(e) if video => {
                return Err(e).context("Core needs safe thumbnail storage for video scans");
            }
            Err(e) => {
                result.warnings.push(clean(&format!(
                    "Cache disabled; computing fresh hashes: {e:#}"
                )));
                false
            }
        };
    review.lines.extend(result.warnings.iter().cloned());
    Ok(Prepared {
        review,
        cache,
        included,
        excluded,
        sample_cache,
    })
}

/// Core search can also perform deletion. Never let a scanner own mutations.
fn configure(
    core: &mut impl CommonData,
    p: &Profile,
    included: &[PathBuf],
    excluded: &[PathBuf],
    cache: bool,
) -> Result<()> {
    core.set_delete_method(DeleteMethod::None);
    core.set_use_cache(cache);
    core.set_hide_hard_links(false);
    core.set_recursive_search(p.recursive || p.tool == Tool::EmptyFolders);
    core.set_exclude_other_filesystems(p.one_fs);
    core.set_minimal_file_size(p.min);
    core.set_maximal_file_size(p.max);
    core.set_included_paths(included.to_vec());
    core.set_excluded_paths(excluded.to_vec());
    if p.tool.extensions() {
        core.set_allowed_extensions(p.extensions.clone());
        core.set_excluded_extensions(p.exclude_extensions.clone());
    }
    core.set_excluded_items(p.exclude_patterns.clone());
    // Core silently ignores invalid patterns/extensions after warning. Don't
    // continue with a broader scan than requested.
    let messages = core.get_text_messages();
    ensure!(
        messages.warnings.is_empty(),
        "{}",
        clean(&messages.warnings.join("; "))
    );
    ensure!(
        messages.errors.is_empty(),
        "{}",
        clean(&messages.errors.join("; "))
    );
    Ok(())
}

fn status(data: ProgressData) -> String {
    use DuplicateStage::*;
    let name = match data.stage {
        ToolStage::CollectingFiles(_) => "Scanning",
        ToolStage::Duplicate(HidingHardLinks) => "Grouping sizes",
        ToolStage::Duplicate(PreHashing) => "Prehash",
        ToolStage::Duplicate(FullHashing) => "Full hash",
        _ => return format!("[...] {}", clean(&data.label())),
    };
    if data.entries_to_check == 0 {
        return format!("[...] {name}: {}", data.entries_checked);
    }
    let percent = data.item_progress() as usize;
    let bar = format!(
        "[{}{}]",
        "#".repeat(percent / 10),
        "-".repeat(10 - percent / 10)
    );
    let mut line = format!(
        "{bar} {name} {}/{}",
        data.entries_checked, data.entries_to_check
    );
    if data.bytes_to_check > 0 {
        line.push_str(&format!(
            " {}/{}",
            bytes(data.bytes_checked),
            bytes(data.bytes_to_check)
        ));
    }
    line
}

pub(crate) fn checked_stamp(path: &Path) -> Result<Stamp> {
    // Resolve every component once, in the kernel. O_PATH never reads content.
    // NO_SYMLINKS alone would still allow /root/../x.
    use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};
    ensure!(
        path.is_absolute()
            && !path
                .components()
                .any(|c| c == std::path::Component::ParentDir),
        "unexpected candidate path"
    );
    let file = fs::File::from(openat2(
        CWD,
        path,
        OFlags::PATH,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?);
    let meta = file.metadata()?;
    ensure!(meta.is_file(), "not a regular file");
    Ok(Stamp::from_meta(&meta))
}

fn member(entry: &DuplicateEntry, refs: &[PathBuf]) -> Result<Member> {
    let stamp = checked_stamp(&entry.path)?;
    ensure!(
        stamp.size == entry.size && stamp.mtime.0.max(0) as u64 == entry.modified_date,
        "changed during scan"
    );
    Ok(Member {
        path: entry.path.clone(),
        stamp,
        reference: under(&entry.path, refs),
    })
}

pub fn eligible(files: &[Member], refs: &[PathBuf]) -> bool {
    files.len() >= 2
        && files.iter().any(|f| f.stamp.id != files[0].stamp.id)
        && (refs.is_empty()
            || (files.iter().any(|f| f.reference) && files.iter().any(|f| !f.reference)))
}

pub fn run(profile: &Profile, stop: Arc<AtomicBool>, progress: Sender<String>) -> Result<Results> {
    run_reviewed(profile, stop, progress, None)
}

/// Keep progress, cancellation and diagnostics the same for every adapter.
fn search(
    core: &mut (impl CommonData + Search),
    stop: &Arc<AtomicBool>,
    progress: &Sender<String>,
    result: &mut Results,
    started: Instant,
) -> Result<()> {
    let cancelled = || stop.load(Ordering::Relaxed);
    let core_start = Instant::now();
    result
        .timings
        .push(format!("Setup: {:.2?}", core_start - started));
    // Keep draining Core messages until the search worker has stopped. Stage
    // boundaries are estimates from notifications; total wall time is exact.
    let stages = thread::scope(|scope| {
        let (tx, rx) = unbounded::<ProgressData>();
        let ui = progress;
        let observer = scope.spawn(move || {
            let mut timings = vec![];
            let mut phase = None;
            let mut since = core_start;
            for data in rx {
                let name = match data.stage {
                    ToolStage::CollectingFiles(_) => "Traversal",
                    ToolStage::Duplicate(DuplicateStage::HidingHardLinks) => "Size grouping",
                    ToolStage::Duplicate(DuplicateStage::PreHashing) => "Prehash",
                    ToolStage::Duplicate(DuplicateStage::FullHashing) => "Full hash",
                    _ => "Other / cache",
                };
                if phase != Some(name)
                    && let Some(old) = phase.replace(name)
                {
                    timings.push(format!("  {old} ~{:.2?}", since.elapsed()));
                    since = Instant::now();
                }
                let _ = ui.try_send(status(data));
            }
            if let Some(old) = phase {
                timings.push(format!("  {old} ~{:.2?}", since.elapsed()));
            }
            timings
        });
        core.search(stop, Some(&tx));
        drop(tx);
        observer.join().unwrap()
    });
    result
        .timings
        .push(format!("Core scan: {:.2?}", core_start.elapsed()));
    result.timings.extend(stages);
    ensure!(!cancelled(), "Scan cancelled");
    let messages = core.get_text_messages();
    if let Some(reason) = &messages.critical {
        bail!("{}", clean(reason));
    }
    ensure!(
        messages.errors.is_empty(),
        "{}",
        clean(&messages.errors.join("; "))
    );
    result
        .warnings
        .extend(messages.warnings.iter().map(|m| clean(m)));
    ensure!(!core.get_stopped_search(), "Core stopped the scan");
    for message in &messages.messages {
        let _ = progress.try_send(clean(message));
    }
    Ok(())
}

struct Scan<'a> {
    profile: &'a Profile,
    included: &'a [PathBuf],
    excluded: &'a [PathBuf],
    stop: &'a Arc<AtomicBool>,
    progress: &'a Sender<String>,
    started: Instant,
}

impl Scan<'_> {
    fn find<T: CommonData + Search>(&self, mut core: T, out: &mut Results) -> Result<T> {
        configure(&mut core, self.profile, self.included, self.excluded, false)?;
        search(&mut core, self.stop, self.progress, out, self.started)?;
        Ok(core)
    }

    fn check(&self) -> Result<()> {
        ensure!(!self.stop.load(Ordering::Relaxed), "Scan cancelled");
        Ok(())
    }

    fn allowed(&self, path: &Path) -> bool {
        under(path, self.included) && !under(path, self.excluded)
    }
}

pub fn run_reviewed(
    profile: &Profile,
    stop: Arc<AtomicBool>,
    progress: Sender<String>,
    expected: Option<&Preflight>,
) -> Result<Results> {
    let started = Instant::now();
    let cancelled = || stop.load(Ordering::Relaxed);
    ensure!(!cancelled(), "Scan cancelled");
    let mut result = Results {
        evidence: profile.evidence(),
        ..Results::default()
    };
    let _ = progress.try_send("[...] Checking directories".into());
    let Prepared {
        review,
        cache,
        included,
        excluded,
        sample_cache,
    } = prepare(profile, &mut result)?;
    ensure!(
        expected.is_none_or(|e| *e == review),
        "Directories or exclusions changed since preflight; review again"
    );
    ensure!(!cancelled(), "Scan cancelled");
    let job = Scan {
        profile,
        included: &included,
        excluded: &excluded,
        stop: &stop,
        progress: &progress,
        started,
    };
    if profile.tool.media() {
        job.compare(&mut result, cache)?;
        job.check()?;
        result
            .timings
            .push(format!("Scan total: {:.2?}", started.elapsed()));
        return Ok(result);
    }
    if !profile.tool.grouped() {
        match profile.tool {
            Tool::BadNames | Tool::BadExtensions | Tool::BrokenFiles => job.inspect(&mut result)?,
            Tool::ExifRemoval | Tool::VideoOptimizer => job.modify(&mut result)?,
            _ => job.filesystem(&mut result)?,
        }
        ensure!(!cancelled(), "Scan cancelled");
        result
            .timings
            .push(format!("Scan total: {:.2?}", started.elapsed()));
        return Ok(result);
    }
    let mut core = DuplicateFinder::new(DuplicateFinderParameters::new(
        match profile.tool {
            Tool::Size | Tool::Sampled => CheckingMethod::Size,
            Tool::Name if profile.match_size_with_name => CheckingMethod::SizeName,
            Tool::Name => CheckingMethod::Name,
            Tool::Hash => CheckingMethod::Hash,
            _ => bail!("Not a duplicate search"),
        },
        profile.algorithm.into(),
        cache && profile.prehash,
        profile.cache_min,
        profile.prehash_min,
        profile.case_sensitive_names,
    ));
    configure(&mut core, profile, &included, &excluded, cache)?;
    search(&mut core, &stop, &progress, &mut result, started)?;
    // Core's hash_reference_folders partitions by path, drops groups without
    // both roles, then discards *all but one* reference. Apply that predicate
    // to the unprojected Core groups instead, retaining every protected alias.
    let candidates: Vec<_> = match result.evidence {
        Evidence::Size | Evidence::Sampled(_) => core.get_files_sorted_by_size().values().collect(),
        Evidence::Name {
            with_size: true, ..
        } => core.get_files_sorted_by_size_name().values().collect(),
        Evidence::Name { .. } => core.get_files_sorted_by_names().values().collect(),
        Evidence::Hash(_) => core.get_files_sorted_by_hash().values().flatten().collect(),
        _ => bail!("Unexpected duplicate evidence"),
    };
    let total: usize = candidates.iter().map(|g| g.len()).sum();
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4)
        .min(total.max(1));
    let _ = progress.try_send(format!("Metadata 0/{total} · {workers} workers · ETA …"));
    let checks = Instant::now();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let mut checked = 0;
    let mut update = Instant::now();
    let mut groups = Vec::new();
    let mut files = Vec::new();
    // Bound temporary memory even for a single huge size bucket. Indexed
    // collection preserves Core order across groups, workers and chunks.
    let mut stream = candidates.into_iter().flat_map(|group| {
        group
            .iter()
            .enumerate()
            .map(move |(i, f)| (f, i + 1 == group.len()))
    });
    let mut batch = Vec::with_capacity(512);
    while checked < total {
        ensure!(!cancelled(), "Scan cancelled");
        batch.clear();
        batch.extend(stream.by_ref().take(512));
        let outcomes = pool.install(|| {
            batch
                .par_iter()
                .map(|&(entry, _)| {
                    ensure!(!cancelled(), "Scan cancelled");
                    ensure!(
                        under(&entry.path, &included) && !under(&entry.path, &excluded),
                        "Unexpected Core path: {}",
                        show(&entry.path)
                    );
                    if profile.tool == Tool::Name
                        && entry.path.file_name().and_then(|n| n.to_str()).is_none()
                    {
                        return Ok(Err(anyhow::anyhow!(
                            "ambiguous non-UTF-8 name; Core uses lossy comparison"
                        )));
                    }
                    Ok(member(entry, &result.references))
                })
                .collect::<Result<Vec<_>>>()
        })?;
        for (&(entry, end), outcome) in batch.iter().zip(outcomes) {
            match outcome {
                Ok(f) => files.push(f),
                Err(e) => result
                    .warnings
                    .push(clean(&format!("Skipped {}: {e}", show(&entry.path)))),
            }
            if end {
                if eligible(&files, &result.references) {
                    groups.push((entry.hash.clone(), std::mem::take(&mut files)));
                } else {
                    files.clear();
                }
            }
        }
        checked += batch.len();
        if checked == total || update.elapsed() >= Duration::from_millis(100) {
            let eta = (checks.elapsed().as_secs_f64() * (total - checked) as f64 / checked as f64)
                .ceil() as u64;
            let _ = progress.try_send(format!(
                "Metadata {checked}/{total} · {workers} workers · ETA {eta}s"
            ));
            update = Instant::now();
        }
    }
    drop(pool);
    result.timings.push(format!(
        "Metadata: {:.2?} · {checked} paths · {workers} workers",
        checks.elapsed()
    ));
    let sorting = Instant::now();
    let _ = progress.try_send(format!("Sorting {} candidate groups", groups.len()));
    for (_, files) in &mut groups {
        ensure!(!cancelled(), "Scan cancelled");
        // Compare native bytes, not repeatedly parsed path components.
        files.sort_unstable_by(|a, b| a.path.as_os_str().cmp(b.path.as_os_str()));
        files.dedup_by(|a, b| a.path == b.path);
    }
    groups.retain(|(_, files)| eligible(files, &result.references));
    result
        .timings
        .push(format!("Group ordering: {:.2?}", sorting.elapsed()));
    let sampling = Instant::now();
    if profile.tool == Tool::Sampled {
        let _ = progress.try_send("Loading sample cache".into());
    }
    let mut cache = Cache::open(sample_cache, &mut result.warnings, &stop);
    let mut processed = 0;
    let mut last_update = Instant::now();
    let total: usize = groups.iter().map(|(_, files)| files.len()).sum();
    for (hash, files) in groups {
        ensure!(!cancelled(), "Scan cancelled");
        if let Evidence::Sampled(sample) = result.evidence {
            let mut buckets = BTreeMap::<[u8; 32], Vec<Member>>::new();
            for f in files {
                ensure!(!cancelled(), "Scan cancelled");
                processed += 1;
                if processed == 1 || last_update.elapsed() >= Duration::from_millis(100) {
                    let _ = progress.try_send(format!(
                        "Sampling {processed}/{total} · {} read · {} cached",
                        bytes(cache.read),
                        cache.hits
                    ));
                    last_update = Instant::now();
                }
                match cache.fingerprint(&f, sample, profile.cache_min, &stop) {
                    Ok(hash) => buckets.entry(hash).or_default().push(f),
                    Err(e) => result
                        .warnings
                        .push(clean(&format!("Skipped {}: {e:#}", show(&f.path)))),
                }
            }
            for (hash, files) in buckets {
                if eligible(&files, &result.references) {
                    result.groups.push(Group {
                        key: blake3::Hash::from_bytes(hash).to_hex().to_string(),
                        files,
                    });
                }
            }
        } else {
            let key = match result.evidence {
                Evidence::Name { .. } => show(files[0].path.file_name().unwrap().as_ref()),
                Evidence::Size => format!("{} bytes", files[0].stamp.size),
                _ => hash,
            };
            result.groups.push(Group { key, files });
        }
    }
    if profile.tool == Tool::Sampled {
        ensure!(!cancelled(), "Scan cancelled");
        let _ = progress.try_send(format!(
            "Sampled {processed} · {} read · {} cached",
            bytes(cache.read),
            cache.hits
        ));
        result.timings.push(format!(
            "Sampling incl. cache load: {:.2?} · {} cached",
            sampling.elapsed(),
            cache.hits
        ));
        let save = Instant::now();
        let _ = progress.try_send("Saving sample cache".into());
        if let Err(e) = cache.save(&result.references, &stop) {
            result
                .warnings
                .push(clean(&format!("Cannot save sample cache: {e:#}")));
        }
        result
            .timings
            .push(format!("Sample cache save: {:.2?}", save.elapsed()));
    }
    ensure!(!cancelled(), "Scan cancelled");
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_rejects_redirects_and_parent_components() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        fs::create_dir(base.join("real")).unwrap();
        let path = base.join("real/file");
        fs::write(&path, b"hello").unwrap();
        let mut entry = DuplicateEntry {
            modified_date: fs::metadata(&path).unwrap().mtime() as u64,
            path: path.clone(),
            size: 5,
            ..Default::default()
        };
        assert_eq!(
            member(&entry, &[]).unwrap().stamp,
            Stamp::read(&path).unwrap()
        );
        std::os::unix::fs::symlink("real", base.join("link")).unwrap();
        std::os::unix::fs::symlink("real/file", base.join("leaf")).unwrap();
        for unsafe_path in ["link/file", "leaf", "real/../real/file"] {
            entry.path = base.join(unsafe_path);
            assert!(member(&entry, &[]).is_err());
        }
    }
}
