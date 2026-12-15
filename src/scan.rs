//! Adapter for czkawka_core 12.0.2. Only Core traverses and hashes files.
use crate::model::{Group, Member, Profile, Results, Stamp, bytes, clean, show};
use anyhow::{Context, Result, bail, ensure};
use crossbeam_channel::{Sender, unbounded};
use czkawka_core::{
    common::{
        config_cache_path::{get_config_cache_path, set_config_cache_path},
        model::CheckingMethod,
        progress_data::{DuplicateStage, ProgressData, ToolStage},
        tool_data::CommonData,
        traits::Search,
    },
    tools::duplicate::{
        DuplicateEntry, DuplicateFinder, DuplicateFinderParameters, core::get_duplicate_cache_file,
    },
};
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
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
    for key in ["CZKAWKA_CACHE_PATH", "CZKAWKA_CONFIG_PATH"] {
        ensure!(
            std::env::var_os(key).is_none_or(|v| v.is_empty()),
            "unset {key} to use Kijanka's private cache"
        );
    }
    let status = set_config_cache_path("kijanka", "kijanka");
    ensure!(status.warnings.is_empty(), "{}", status.warnings.join("; "));
    let dir = get_config_cache_path()
        .context("missing cache location")?
        .cache_folder;
    let m = dir.metadata().context("cannot resolve cache directory")?;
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

fn cache_dir(profile: &Profile, protected: &[PathBuf]) -> Result<PathBuf> {
    // Core creates both directories at initialization and subsequently
    // opens its original (not canonicalized) cache path on each save.
    let home = std::env::var_os("HOME").map(PathBuf::from);
    for (variable, default) in [("XDG_CACHE_HOME", ".cache"), ("XDG_CONFIG_HOME", ".config")] {
        let base = std::env::var_os(variable)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.as_ref().map(|h| h.join(default)))
            .context("missing XDG base")?;
        crate::actions::check_storage(&base.join("kijanka"), protected)?;
    }
    let (dir, identity) = CACHE.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
    crate::actions::check_storage(dir, protected)?;
    let m = dir.metadata()?;
    ensure!(
        (m.dev(), m.ino()) == *identity,
        "cache directory was replaced"
    );
    // Core opens these with truncate and follows symlinks. Never let a
    // pre-existing link redirect writes into scanned or protected data.
    let mut names = vec!["cleaning_timestamps.json".to_string()];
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

fn prepare(
    p: &Profile,
    result: &mut Results,
) -> Result<(DuplicateFinder, Vec<PathBuf>, Vec<PathBuf>)> {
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
    normalize(&mut excluded, true);
    // Exclusions suppress traversal, not destination protection: even an
    // excluded reference must remain read-only during a later move/copy.
    let mut active_refs = refs.clone();
    active_refs.retain(|r| !under(r, &excluded));
    ensure!(
        refs.is_empty() || !active_refs.is_empty(),
        "All references are excluded; adjust exclusions or remove reference mode"
    );
    if refs.len() != active_refs.len() {
        result
            .warnings
            .push("Excluded subtrees take precedence over overlapping references".into());
    }
    let before = included.len();
    included.retain(|r| !under(r, &excluded) && !under(r, &refs));
    ensure!(
        !included.is_empty(),
        "Add an included directory outside exclusions and references"
    );
    if included.len() != before {
        result
            .warnings
            .push("Ignored included roots covered by exclusions or reference protection".into());
    }
    // Keep explicit nested traversal roots in nonrecursive/one-filesystem mode.
    // The latter uses Core's set of devices across all starting directories.
    included.extend(active_refs);
    normalize(&mut included, p.recursive && !p.one_fs);
    normalize(&mut refs, true);
    result.references = refs;
    let cache = p.cache
        && match cache_dir(p, &result.references) {
            Ok(dir) => {
                ensure!(
                    !included.iter().any(|r| r.starts_with(&dir)),
                    "Disable cache to scan the cache directory"
                );
                excluded.push(dir);
                true
            }
            Err(e) => {
                result.warnings.push(clean(&format!(
                    "Cache disabled; computing fresh hashes: {e:#}"
                )));
                false
            }
        };
    let mut core = DuplicateFinder::new(DuplicateFinderParameters::new(
        CheckingMethod::Hash,
        p.algorithm.into(),
        cache && p.prehash,
        p.cache_min,
        p.prehash_min,
        false,
    ));
    core.set_use_cache(cache);
    core.set_hide_hard_links(false);
    core.set_recursive_search(p.recursive);
    core.set_exclude_other_filesystems(p.one_fs);
    core.set_minimal_file_size(p.min);
    core.set_maximal_file_size(p.max);
    core.set_included_paths(included.clone());
    core.set_excluded_paths(excluded.clone());
    core.set_allowed_extensions(p.extensions.clone());
    core.set_excluded_extensions(p.exclude_extensions.clone());
    core.set_excluded_items(p.exclude_patterns.clone());
    // Core silently ignores invalid patterns/extensions after warning. Don't
    // continue with a broader scan than requested.
    let messages = core.get_text_messages();
    ensure!(
        messages.warnings.is_empty(),
        "{}",
        clean(&messages.warnings.join("; "))
    );
    Ok((core, included, excluded))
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

fn member(entry: &DuplicateEntry, refs: &[PathBuf]) -> Result<Member> {
    let stamp = Stamp::read(&entry.path)?;
    ensure!(
        entry.path.canonicalize()? == entry.path,
        "path redirected during scan"
    );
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

pub fn run(profile: &Profile, stop: Arc<AtomicBool>, progress: Sender<String>) -> Result<Results> {
    let cancelled = || stop.load(Ordering::Relaxed);
    ensure!(!cancelled(), "Scan cancelled");
    let mut result = Results {
        algorithm: profile.algorithm,
        ..Results::default()
    };
    let _ = progress.try_send("[...] Checking directories".into());
    let (mut core, included, excluded) = prepare(profile, &mut result)?;
    ensure!(!cancelled(), "Scan cancelled");
    // Core expects a live receiver until all stage threads have joined.
    // A slow or disconnected UI must not stall hashing or cancellation.
    thread::scope(|scope| {
        let (tx, rx) = unbounded();
        let ui = &progress;
        scope.spawn(move || {
            for data in rx {
                let _ = ui.try_send(status(data));
            }
        });
        core.search(&stop, Some(&tx));
    });
    ensure!(!cancelled() && !core.get_stopped_search(), "Scan cancelled");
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
    for message in &messages.messages {
        let _ = progress.try_send(clean(message));
    }
    // Core's hash_reference_folders partitions by path, drops groups without
    // both roles, then discards *all but one* reference. Apply that predicate
    // to the unprojected Core groups instead, retaining every protected alias.
    let _ = progress.try_send("[...] Checking scan evidence".into());
    for entries in core.get_files_sorted_by_hash().values().flatten() {
        let mut files = Vec::with_capacity(entries.len());
        for entry in entries {
            ensure!(!cancelled(), "Scan cancelled");
            ensure!(
                under(&entry.path, &included) && !under(&entry.path, &excluded),
                "Unexpected Core path: {}",
                show(&entry.path)
            );
            match member(entry, &result.references) {
                Ok(file) => files.push(file),
                Err(e) => result
                    .warnings
                    .push(format!("Skipped {}: {e}", show(&entry.path))),
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|a, b| a.path == b.path);
        if files.len() >= 2
            && files.iter().any(|f| f.stamp.id != files[0].stamp.id)
            && (result.references.is_empty()
                || (files.iter().any(|f| f.reference) && files.iter().any(|f| !f.reference)))
        {
            result.groups.push(Group {
                hash: entries[0].hash.clone(),
                files,
            });
        }
    }
    ensure!(!cancelled(), "Scan cancelled");
    Ok(result)
}
